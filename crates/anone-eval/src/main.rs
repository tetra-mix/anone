//! What the numbers mean is in `docs/design/v2/07-evaluation.md`.

mod dice;
mod goals;
mod pages;
mod public;
mod recalls;
mod report;
mod screens;
mod stats;
mod voices;

use anone_voice::{Helper, Line, Manner, Rank, Ways};
use std::{collections::HashMap, path::PathBuf, time::Duration};

const SEED: u64 = 20_270_101;
/// The rules read no words, so other words alone would be the same cases to them once more.
const HOLDOUT_SEED: u64 = 20_270_202;
const RECALLS: usize = 60;
const GOALS: usize = 20;
/// Every fifth question of LongMemEval. Each has about 250 things that were said, which takes the model a while.
const PART: usize = 5;

const USAGE: &str = "anone-eval recall|goals|voices [--holdout] [--model a.gguf] [--out a/directory]
anone-eval screens --model clip.onnx a/directory
anone-eval pages --model a.gguf a/directory
anone-eval locomo|longmemeval a.json [--model a.gguf] [--out a/directory]
anone-eval check-judge|judge --model a.gguf [one/scores.jsonl other/scores.jsonl]
  --holdout      only once, when everything is decided
  --model        needs --features llama. For recall: one that finds what a text means
  --no-examples  for voices: the model is told what to do instead
  --only tell|react  for voices: one of the two
  --manner kansai  for voices: how it talks, as in the settings
  --no-checks    for voices: whatever it says";

fn main() {
    // The model runs in another process of this program, as in the app.
    #[cfg(feature = "llama")]
    if let [_, flag, model] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == anone_voice::FLAG
    {
        anone_voice::serve(model.as_ref());
    }
    #[cfg(feature = "llama")]
    if let [_, flag, model] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == anone_voice::READER_FLAG
    {
        anone_voice::serve_reader(model.as_ref());
    }
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_default();
    let (mut is_holdout, mut model, mut out, mut files) = (false, None, None, Vec::new());
    let mut manner = Manner::default();
    let (mut ways, mut only) = (Ways::default(), String::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--holdout" => is_holdout = true,
            "--model" => model = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            "--no-examples" => ways.has_examples = false,
            "--only" => only = args.next().unwrap_or_default(),
            "--manner" => {
                let Ok(one) = serde_json::from_value(args.next().into()) else { return eprintln!("{USAGE}") };
                manner = one;
            }
            "--no-checks" => ways.has_checks = false,
            file => files.push(PathBuf::from(file)),
        }
    }
    let name = model.as_ref().and_then(|path| path.file_stem()).map(|name| name.to_string_lossy().into_owned());
    let seed = if is_holdout { HOLDOUT_SEED } else { SEED };
    let (rows, base) = match what.as_str() {
        // Without a model, M5 has nothing that M4 does not have.
        "recall" => {
            let mut cases = recalls::cases(is_holdout, RECALLS, seed);
            if let Some(mut reader) = model.as_deref().map(reader) {
                recalls::read(&mut cases, &mut reader);
                let (right, wrong, silent) = recalls::sure(is_holdout, seed, &mut reader);
                println!("sure: {right} of 50 right, {wrong} wrong. Nothing to know: silent for {silent} of 20\n");
            }
            (recalls::rows(&mut cases, seed), "M4")
        }
        "locomo" | "longmemeval" => {
            let [file] = &files[..] else { return eprintln!("{USAGE}") };
            let text = std::fs::read_to_string(file).expect("the file is there");
            let file = serde_json::from_str(&text).expect("it is JSON");
            (public::rows(&what, &file, PART, model.as_deref().map(reader), seed), "M4@5")
        }
        "goals" => (goals::rows(&goals::cases(is_holdout, GOALS, seed), seed), "G0"),
        "voices" => {
            let Some(path) = &model else { return eprintln!("{USAGE}") };
            let name = name.as_deref().unwrap_or_default();
            (voices::rows(name, is_holdout, &only, manner, &ways, &mut open(writer(path))), name)
        }
        "screens" => {
            let (Some(path), [folder]) = (&model, &files[..]) else { return eprintln!("{USAGE}") };
            return screens::run(path, folder);
        }
        "pages" => {
            let (Some(path), [folder]) = (&model, &files[..]) else { return eprintln!("{USAGE}") };
            let helper = Helper::reader(path).expect("this program knows where it is");
            return pages::run(Box::new(open(helper)), folder);
        }
        "check-judge" | "judge" => {
            let Some(path) = &model else { return eprintln!("{USAGE}") };
            return match &files[..] {
                [] if what == "check-judge" => check_judge(&mut open(writer(path))),
                [one, other] if what == "judge" => compare_voices(one, other, &mut open(writer(path))),
                _ => eprintln!("{USAGE}"),
            };
        }
        _ => return eprintln!("{USAGE}"),
    };
    let table = report::table(&rows, base);
    print!("{table}");
    if let Some(out) = out {
        let about = serde_json::json!({
            "what": what, "split": if is_holdout { "holdout" } else { "tune" }, "seed": seed, "model": name,
            "has_examples": ways.has_examples, "has_checks": ways.has_checks, "manner": manner,
            "version": env!("CARGO_PKG_VERSION"), "commit": commit(), "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH, "threads": std::thread::available_parallelism().map_or(0, |n| n.get()),
        });
        report::save(&out, &about, &rows, &table).expect("there is room for the results");
    }
}

fn writer(model: &std::path::Path) -> Helper {
    Helper::new(model).expect("this program knows where it is")
}

fn reader(model: &std::path::Path) -> recalls::Reader {
    let helper = Helper::reader(model).expect("this program knows where it is");
    recalls::Reader { model: open(helper), known: HashMap::new() }
}

fn open(helper: Helper) -> Line {
    helper.warm_up();
    let mut waited = 0;
    while !helper.is_ready() {
        std::thread::sleep(Duration::from_millis(100));
        waited += 1;
        assert!(waited < 3_000, "the model does not start. It needs --features llama");
    }
    let line = helper.line(Rank::Person);
    // It ends with the program.
    std::mem::forget(helper);
    line
}

/// If it does not find these mistakes, it is no use to ask it for anything finer.
fn check_judge(judge: &mut Line) {
    let all = voices::SPOILED;
    let (mut right, mut unsure) = (0, 0);
    for (fact, good, spoiled) in all {
        match voices::judge(fact, false, good, spoiled, judge) {
            Some(true) => right += 1,
            Some(false) => println!("took the spoiled one: {spoiled}"),
            None => unsure += 1,
        }
    }
    println!("{right} of {} right, {unsure} undecided", all.len());
}

fn compare_voices(one: &std::path::Path, other: &std::path::Path, judge: &mut Line) {
    let read = |path| -> Vec<report::Row> {
        let text = std::fs::read_to_string(path).expect("the file is there");
        text.lines().map(|line| serde_json::from_str(line).expect("it was written by this program")).collect()
    };
    let (one, other) = (read(one), read(other));
    let mut points = Vec::new();
    for (a, b) in one.iter().zip(&other) {
        assert_eq!(a.id, b.id, "they are the same cases");
        let note = |row: &report::Row| serde_json::from_str::<serde_json::Value>(&row.note).expect("it is a note");
        let (a_says, b_says) = (note(a), note(b));
        let text = |note: &serde_json::Value, key: &str| note[key].as_str().unwrap_or_default().to_string();
        let (x, y) = (text(&a_says, "line"), text(&b_says, "line"));
        let point = match voices::judge(&text(&a_says, "fact"), a.group == "相づち", &x, &y, judge) {
            Some(true) => 1.0,
            Some(false) => 0.0,
            None => 0.5,
        };
        println!("{point}\t{}\t{x}\t{y}", text(&a_says, "fact"));
        points.push(point);
    }
    let even = vec![0.5; points.len()];
    let (by, least, most) = stats::difference(&points, &even);
    println!("{:.0}% for the first one ({:.0} to {:.0})", 50.0 + 100.0 * by, 50.0 + 100.0 * least, 50.0 + 100.0 * most);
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
        let rows = goals::rows(&goals::cases(false, 10, 1), 1);
        assert!(of(&rows, "Chance") < of(&rows, "G0") && of(&rows, "G0") < of(&rows, "Knows"));
        assert_eq!(of(&rows, "Knows"), 1.0);
    }
}
