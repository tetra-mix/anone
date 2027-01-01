//! What the numbers mean is in `docs/design/v2/07-evaluation.md`.

mod dice;
mod goals;
#[cfg(feature = "llama")]
mod llama;
mod recalls;
mod report;
mod stats;

use std::path::PathBuf;

const SEED: u64 = 20_270_101;
const RECALLS: usize = 60;
const GOALS: usize = 20;

const USAGE: &str = "anone-eval recall|goals [--holdout] [--model a.gguf] [--out a/directory]
  --holdout  only once, when everything is decided
  --model    needs --features llama";

fn main() {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_default();
    let (mut is_holdout, mut model, mut out) = (false, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--holdout" => is_holdout = true,
            "--model" => model = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            _ => return eprintln!("{USAGE}"),
        }
    }
    let name = model.as_ref().and_then(|path| path.file_stem()).map(|name| name.to_string_lossy().into_owned());
    let (rows, base) = match what.as_str() {
        "recall" => (recalls::rows(&mut recalls::cases(is_holdout, RECALLS, SEED), SEED), "M1"),
        "goals" => {
            let cases = goals::cases(is_holdout, GOALS, SEED);
            let rows = match &model {
                None => goals::rows(&cases, SEED, "", None),
                #[cfg(feature = "llama")]
                Some(path) => {
                    let mut model = llama::Llama::open(path);
                    goals::rows(&cases, SEED, name.as_deref().unwrap_or_default(), Some(&mut model))
                }
                #[cfg(not(feature = "llama"))]
                Some(_) => return eprintln!("{USAGE}"),
            };
            (rows, "G0")
        }
        _ => return eprintln!("{USAGE}"),
    };
    let table = report::table(&rows, base);
    print!("{table}");
    if let Some(out) = out {
        let about = serde_json::json!({
            "what": what, "split": if is_holdout { "holdout" } else { "tune" }, "seed": SEED, "model": name,
            "version": env!("CARGO_PKG_VERSION"), "commit": commit(), "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH, "threads": std::thread::available_parallelism().map_or(0, |n| n.get()),
        });
        report::save(&out, &about, &rows, &table).expect("there is room for the results");
    }
}

fn commit() -> Option<String> {
    let out = std::process::Command::new("git").args(["describe", "--always", "--dirty"]).output().ok()?;
    Some(String::from_utf8(out.stdout).ok()?.trim().into())
}

/// If these fail, the cases are broken, and the numbers say nothing.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{report::Row, stats::mean};

    fn of(rows: &[Row], way: &str) -> f64 {
        mean(&rows.iter().filter(|row| row.way == way).map(|row| row.score).collect::<Vec<_>>())
    }

    #[test]
    fn bad_ways_to_remember_are_worse() {
        let rows = recalls::rows(&mut recalls::cases(false, 6, 1), 1);
        assert_eq!((of(&rows, "Nothing"), of(&rows, "Knows")), (0.0, 1.0));
        assert!(of(&rows, "Chance") + 0.2 < of(&rows, "M1"));
        assert!(of(&rows, "M1") <= of(&rows, "M4"));
    }

    #[test]
    fn bad_ways_to_choose_are_worse() {
        let rows = goals::rows(&goals::cases(false, 10, 1), 1, "", None);
        assert!(of(&rows, "Chance") < of(&rows, "G0") && of(&rows, "G0") < of(&rows, "Knows"));
        assert_eq!(of(&rows, "Knows"), 1.0);
    }
}
