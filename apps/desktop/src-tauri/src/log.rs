//! A file with what went wrong. An app that is handed out has no terminal, so nobody would hear of it otherwise. Never put
//! anything in here that someone wrote or said.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

use crate::stage;

/// Then the file begins anew, and the one before it is kept.
const FULL: u64 = 256 * 1024;

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Call it once, before anything can go wrong.
pub fn open(app: &AppHandle) {
    let Ok(folder) = app.path().app_log_dir() else { return };
    let _ = FILE.set(folder.join(format!("anone-{}.log", stage::profile(app))));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // Without the message, which may have a text of someone in it.
        let place = panic.location().map(ToString::to_string).unwrap_or_default();
        write(&format!("the app broke down at {place}"));
        before(panic);
    }));
}

pub fn note(text: &str) {
    eprintln!("{text}");
    write(text);
}

fn write(text: &str) {
    let Some(file) = FILE.get() else { return };
    // Nothing is left to tell when even this fails.
    let _ = append(file, text);
}

fn append(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    if fs::metadata(file).is_ok_and(|known| known.len() >= FULL) {
        fs::rename(file, file.with_extension("old.log"))?;
    }
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let line = format!("{} {}\n", utc(seconds), text.replace('\n', " "));
    OpenOptions::new().create(true).append(true).open(file)?.write_all(line.as_bytes())
}

/// Such as 2026-12-25T17:48:53Z.
fn utc(seconds: u64) -> String {
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Counted in years that begin in March, so that the odd day is at the end. See Howard Hinnant's days_from_civil.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_when_and_the_file_does_not_grow_without_end() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_709_210_096), "2024-02-29T12:34:56Z");
        assert_eq!(utc(1_798_761_599), "2026-12-31T23:59:59Z");

        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let file = folder.join("anone-test.log");
        append(&file, "one\ntwo").unwrap();
        assert!(fs::read_to_string(&file).unwrap().ends_with("Z one two\n"));
        append(&file, &"x".repeat(FULL as usize)).unwrap();
        append(&file, "three").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 1);
        assert_eq!(fs::read_to_string(folder.join("anone-test.old.log")).unwrap().lines().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }
}
