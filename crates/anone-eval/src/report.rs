use crate::stats::{difference, mean};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// How one way did in one case.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub way: String,
    pub id: String,
    pub group: String,
    /// From 0 to 1.
    pub score: f64,
    pub ms: f64,
    /// What it came up with, and anything else that helps to see what went wrong. Everything here is made up.
    pub note: String,
}

/// A table with one line for each way, and how much better it did than `base` in the same cases.
pub fn table(rows: &[Row], base: &str) -> String {
    let mut ways: Vec<&str> = rows.iter().map(|row| row.way.as_str()).collect();
    ways.dedup();
    let mut groups: Vec<&str> = Vec::new();
    for row in rows {
        if !groups.contains(&row.group.as_str()) {
            groups.push(&row.group);
        }
    }
    let of = |way: &str| rows.iter().filter(|row| row.way == way).collect::<Vec<_>>();
    let scores = |rows: &[&Row]| rows.iter().map(|row| row.score).collect::<Vec<_>>();
    let percent = |part: f64| format!("{:.0}", 100.0 * part);
    let base = of(base);
    let mut text = format!("| 方式 | 全体 | {} | 基準との差（95%） | ms |\n", groups.join(" | "));
    text += &format!("|---|---|{}---|---|\n", "---|".repeat(groups.len()));
    for way in ways {
        let all = of(way);
        assert!(all.iter().map(|row| &row.id).eq(base.iter().map(|row| &row.id)), "they are the same cases");
        let each = groups.iter().map(|group| {
            percent(mean(&all.iter().filter(|row| row.group == *group).map(|row| row.score).collect::<Vec<_>>()))
        });
        let (by, least, most) = difference(&scores(&all), &scores(&base));
        let ms = mean(&all.iter().map(|row| row.ms).collect::<Vec<_>>());
        text += &format!(
            "| {way} | {} | {} | {:+.0}（{:+.0}〜{:+.0}） | {ms:.1} |\n",
            percent(mean(&scores(&all))),
            each.collect::<Vec<_>>().join(" | "),
            100.0 * by,
            100.0 * least,
            100.0 * most
        );
    }
    text
}

/// `about`: what it takes to do the same again.
pub fn save(to: &Path, about: &serde_json::Value, rows: &[Row], table: &str) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    fs::write(to.join("manifest.json"), serde_json::to_string_pretty(about)?)?;
    fs::write(to.join("summary.md"), table)?;
    let lines: Result<Vec<String>, _> = rows.iter().map(serde_json::to_string).collect();
    fs::write(to.join("scores.jsonl"), lines?.join("\n") + "\n")
}
