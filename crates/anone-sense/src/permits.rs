//! Which apps the person allows. It begins with none, and switched off.

use crate::{
    apps::can_be_allowed,
    eyes::{App, Refusal, WindowRef},
};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

#[derive(Default)]
struct Inner {
    is_on: bool,
    /// By their ids.
    apps: BTreeSet<String>,
    epoch: u64,
}

/// All clones are the same one, so that what the person takes back counts at once, on every thread.
#[derive(Clone, Default)]
pub struct Permits(Arc<Mutex<Inner>>);

/// A window that it may look at, as long as nothing is taken back.
#[derive(Clone)]
pub struct Target {
    pub(crate) window: WindowRef,
    epoch: u64,
}

impl Target {
    pub fn window(&self) -> &WindowRef {
        &self.window
    }
}

impl Permits {
    /// As they were kept from last time.
    pub fn new(is_on: bool, apps: impl IntoIterator<Item = String>) -> Self {
        Self(Arc::new(Mutex::new(Inner { is_on, apps: apps.into_iter().collect(), epoch: 0 })))
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_on(&self) -> bool {
        self.inner().is_on
    }

    /// Off stops whatever is going on.
    pub fn set_on(&self, on: bool) {
        let mut inner = self.inner();
        inner.is_on = on;
        inner.epoch += 1;
    }

    pub fn apps(&self) -> Vec<String> {
        self.inner().apps.iter().cloned().collect()
    }

    pub fn allow(&self, app: &App) -> Result<(), Refusal> {
        if !can_be_allowed(app) {
            return Err(Refusal::Never);
        }
        self.inner().apps.insert(app.id.clone());
        Ok(())
    }

    pub fn take_back(&self, app_id: &str) {
        let mut inner = self.inner();
        inner.apps.remove(app_id);
        inner.epoch += 1;
    }

    pub fn target(&self, window: &WindowRef) -> Result<Target, Refusal> {
        // Also for one that was allowed by an older version.
        if !can_be_allowed(&window.app) {
            return Err(Refusal::Never);
        }
        let inner = self.inner();
        if !inner.is_on || !inner.apps.contains(&window.app.id) {
            return Err(Refusal::NotAllowed);
        }
        Ok(Target { window: window.clone(), epoch: inner.epoch })
    }

    /// Whether nothing was taken back since. To allow the same app again does not bring an old target back.
    pub(crate) fn still_allow(&self, target: &Target) -> bool {
        self.inner().epoch == target.epoch
    }
}
