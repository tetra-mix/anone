//! The mascots in the window where one is made, and in that of their home. The page says what each of them does, and gets a picture for that.

use anone_stage::{Act, Picture, Theater};
use serde::Deserialize;
use std::{cell::RefCell, time::Duration};
use tauri::{AppHandle, Manager, ipc::Response};

use crate::{App, log, stage};

thread_local! {
    /// Only on the main thread, and only while the window is open.
    static THEATER: RefCell<Option<Theater>> = const { RefCell::new(None) };
}

#[derive(Deserialize)]
pub struct Play {
    acts: Vec<Act>,
    /// Of the page, in logical pixels.
    size: (f64, f64),
    scale: f64,
    /// Since the last picture.
    ms: f64,
    still: bool,
}

/// Nobody looks at less than that, and a page that was hidden must not make up for the time.
const LONGEST: f64 = 250.0;

/// Call it on the main thread. The answer is the place and the size of the picture, as four numbers, and then its pixels.
pub fn perform(handle: &AppHandle, play: Play) -> Result<Response, String> {
    // The mascot is on the desktop, and it is not in two places.
    if handle.state::<App>().engine().is_some() && !stage::is_indoors(handle) {
        return Err("CONFLICT".into());
    }
    let step = Duration::from_secs_f64(play.ms.clamp(0.0, LONGEST) / 1000.0);
    THEATER.with_borrow_mut(|theater| {
        let mut draw = || {
            let theater = match theater {
                Some(theater) => theater,
                None => theater.insert(Theater::new(&stage::catalog(handle))?),
            };
            theater.draw(&play.acts, play.size, play.scale.clamp(0.5, 4.0), step, play.still)
        };
        let drawn = draw();
        drawn.map(|picture| Response::new(packed(&picture))).map_err(|error| {
            log::note(&format!("the mascots in a window of the app cannot be drawn: {error}"));
            *theater = None;
            "UNAVAILABLE".into()
        })
    })
}

fn packed(Picture { x, y, width, height, pixels }: &Picture) -> Vec<u8> {
    let mut all = Vec::with_capacity(16 + pixels.len());
    [x, y, width, height].iter().for_each(|number| all.extend_from_slice(&number.to_le_bytes()));
    all.extend_from_slice(pixels);
    all
}

/// Lets go of the GPU. Call it on the main thread.
pub fn close() {
    THEATER.take();
}
