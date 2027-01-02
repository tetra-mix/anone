//! Something that the own mascot has come by, which its person is to know of. It comes up beside the mascot and stays there until the
//! person has answered, as nobody knows whether they are at the PC. It never takes the keyboard away from what they do.
//!
//! That there is a newer version of the app is said in the same place, after that. See update.rs.

use anone_mind::Listener;
use anone_voice::{Say, Scene, set_phrase};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{App, diary, log, manner, stage, update, windows};

#[derive(Clone, Serialize)]
pub struct Gift {
    /// As the wardrobe calls it.
    id: &'static str,
    /// What the mascot says of it.
    says: String,
}

/// The one that the person has not been told of for the longest time.
pub fn waiting(handle: &AppHandle) -> Option<Gift> {
    let found = diary::with(handle, |store| {
        let Some((thing, event)) = store.thing_to_tell()? else { return Ok(None) };
        let atom = match event {
            Some(event) => store.atoms(Listener::Owner, &[event])?.pop(),
            None => None,
        };
        Ok(Some((thing, atom)))
    });
    let (thing, atom) = found.ok()???;
    let scene = Scene { to: "", is_owner: true, manner: manner::now(handle), last: &[], seed: 0 };
    // The person may have taken the story out of the diary. The thing is still there.
    let says = atom.map_or_else(|| format!("{}が増えた", thing.name), |atom| set_phrase(&Say::Tell(&atom), &scene));
    Some(Gift { id: thing.id, says })
}

/// Shows it, or that there is a newer version, once there is one and the mascot is there to show it. Call it now and then.
pub fn update(handle: &AppHandle) {
    let gift = waiting(handle);
    let _ = handle.emit("gift", &gift);
    let shown =
        if gift.is_some() || update::tells(handle) { windows::open_gift(handle) } else { windows::close_gift(handle) };
    if let Err(error) = shown {
        log::note(&format!("what is new was not shown: {error}"));
    }
}

/// The person has answered. `tries`: they would like to see it on the mascot, and the window of the home is for that.
pub fn answer(handle: &AppHandle, id: &str, tries: bool) -> Result<(), anone_mind::Error> {
    diary::with(handle, |store| store.told_of_thing(id))?;
    if tries {
        *handle.state::<App>().tries.lock().unwrap() = Some(id.into());
        let _ = windows::open_home(handle);
        let _ = handle.emit_to("home", "tries", ());
    }
    update(handle);
    Ok(())
}

/// Whether the mascot is on the desktop, the person may be disturbed, and nothing else is beside it just now.
pub fn has_room(handle: &AppHandle) -> bool {
    let is_free = |label| handle.get_webview_window(label).is_none();
    stage::is_seen(handle) && !stage::is_quiet(handle) && ["bubble", "menu"].into_iter().all(is_free)
}
