//! How much the own mascot talks by itself, and until when its person wants it to be quiet. That is kept on this PC only.

use anone_head::Chattiness;
use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, PoisonError};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{App, log, menu, stage};

/// It is for the mascot of whoever has signed in. The next one in this profile starts out as they all do.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    mascot: Uuid,
    chattiness: Chattiness,
    quiet: Option<Quiet>,
    /// In Unix milliseconds.
    quiet_until: i64,
}

/// For how long its person wants it to be quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quiet {
    Hour,
    Today,
}

impl Quiet {
    fn until(self, now: DateTime<Local>) -> DateTime<Local> {
        /// Whoever is up late is still in the day before.
        const MORNING: NaiveTime = NaiveTime::from_hms_opt(5, 0, 0).expect("it is a time");
        if self == Self::Hour {
            return now + Duration::hours(1);
        }
        let today = now.date_naive();
        let day = if now.time() < MORNING { Some(today) } else { today.succ_opt() };
        let morning = day.and_then(|day| Local.from_local_datetime(&day.and_time(MORNING)).earliest());
        morning.unwrap_or(now + Duration::hours(8))
    }
}

/// What was last read or written. Someone asks for it all the time.
#[derive(Default)]
pub struct Chatter(Mutex<Option<Saved>>);

const FILE: &str = "chatter";

fn now(handle: &AppHandle) -> Option<Saved> {
    let mascot = handle.state::<App>().any_mascot()?;
    let chatter = handle.state::<Chatter>();
    let mut known = chatter.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(saved) = known.filter(|saved| saved.mascot == mascot) {
        return Some(saved);
    }
    let read = || serde_json::from_slice(&std::fs::read(stage::config_file(handle, FILE)?).ok()?).ok();
    let saved = read().filter(|saved: &Saved| saved.mascot == mascot).unwrap_or(Saved { mascot, ..Saved::default() });
    *known = Some(saved);
    Some(saved)
}

fn change(handle: &AppHandle, change: impl FnOnce(&mut Saved)) -> bool {
    let (Some(mut saved), Some(file)) = (now(handle), stage::config_file(handle, FILE)) else { return false };
    change(&mut saved);
    // It counts from now on, even if it could not be written down.
    *handle.state::<Chatter>().0.lock().unwrap_or_else(PoisonError::into_inner) = Some(saved);
    let written = stage::write_config(&file, &saved);
    written.inspect_err(|error| log::note(&format!("how much it talks was not saved: {error}"))).is_ok()
}

pub fn chattiness(handle: &AppHandle) -> Chattiness {
    now(handle).map(|saved| saved.chattiness).unwrap_or_default()
}

/// False: nobody lives here, or it could not be written down.
pub fn choose(handle: &AppHandle, chattiness: Chattiness) -> bool {
    change(handle, |saved| saved.chattiness = chattiness)
}

/// For how long it was asked to be quiet, and until when that is, in Unix milliseconds. None: it may talk.
pub fn quiet(handle: &AppHandle) -> Option<(Quiet, i64)> {
    let saved = now(handle)?;
    Some((saved.quiet?, saved.quiet_until)).filter(|(_, until)| Local::now().timestamp_millis() < *until)
}

/// It is quiet from now on, or with None may talk again.
pub fn hush(handle: &AppHandle, quiet: Option<Quiet>) {
    let until = quiet.map_or(0, |quiet| quiet.until(Local::now()).timestamp_millis());
    change(handle, |saved| (saved.quiet, saved.quiet_until) = (quiet, until));
    if quiet.is_some() {
        handle.state::<App>().with_head(|head, _| head.hushed());
    }
    stage::refresh(handle);
    menu::check_quiet(handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_ends_in_the_morning() {
        let at = |day, hour| Local.with_ymd_and_hms(2027, 1, day, hour, 30, 0).unwrap();
        let morning = |day| Local.with_ymd_and_hms(2027, 1, day, 5, 0, 0).unwrap();
        assert_eq!(Quiet::Today.until(at(1, 9)), morning(2));
        assert_eq!(Quiet::Today.until(at(1, 23)), morning(2));
        assert_eq!(Quiet::Today.until(at(2, 1)), morning(2));
        assert_eq!(Quiet::Hour.until(at(1, 23)), at(2, 0));
    }
}
