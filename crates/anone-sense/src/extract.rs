//! Makes one thing out of a title.

use crate::{
    apps::{is_browser, split, use_of, use_of_site},
    eyes::App,
};
use anone_mind::{
    is_sensitive,
    sight::{Sight, Sureness},
};

const ENDINGS: &[&str] = &[
    "clip",
    "kra",
    "psd",
    "ai",
    "png",
    "jpg",
    "jpeg",
    "procreate",
    "mdp",
    "aseprite",
    "blend",
    "sb3",
    "band",
    "logicx",
    "mp4",
    "mov",
    "mkv",
    "mp3",
    "m4a",
    "wav",
    "flac",
];
/// They are no names.
const NAMELESS: &[&str] =
    &["無題", "名称未設定", "untitled", "新規", "ホーム", "home", "spotify premium", "spotify free"];
/// It would be about a person, who was not asked.
const OF_SOMEONE: &[&str] = &["さん", "様", "氏", "くん", "ちゃん", "先生"];

pub(crate) fn from_title(app: &App, title: Option<&str>) -> Option<Sight> {
    let parts: Vec<&str> = title.map(split).unwrap_or_default();
    let ((activity, has_name), name) = if is_browser(app) {
        // After the name of the site come those of the browser and of the person who uses it.
        let (at, does) = parts.iter().enumerate().rev().find_map(|(i, part)| Some((i, use_of_site(part)?)))?;
        (does, parts[..at].join(" - "))
    } else {
        let name = app.name.to_lowercase();
        let own = |part: &&&str| !part.to_lowercase().contains(&name);
        (use_of(app)?, parts.iter().filter(own).copied().collect::<Vec<_>>().join(" - "))
    };
    // What is wrong with any part of a title is wrong with all of it.
    let is_fine = has_name && !title.is_some_and(is_sensitive);
    let subject = is_fine.then(|| tidy(&name)).flatten();
    Some(Sight::new(activity, subject, Sureness::Read))
}

/// Without the marks of what is not saved, the number of news in front, and the ending of a file.
fn tidy(name: &str) -> Option<&str> {
    let mut name = name.trim_matches(|c: char| c.is_whitespace() || "*●•".contains(c));
    if let Some((count, rest)) = name.strip_prefix('(').and_then(|rest| rest.split_once(')'))
        && count.trim_end_matches('+').parse::<u32>().is_ok()
    {
        name = rest.trim();
    }
    if let Some((stem, ending)) = name.rsplit_once('.')
        && ENDINGS.contains(&ending.to_lowercase().as_str())
    {
        name = stem;
    }
    let lower = name.to_lowercase();
    let is_name = !NAMELESS.iter().any(|nameless| lower.starts_with(nameless))
        && !OF_SOMEONE.iter().any(|ending| name.contains(ending))
        && !name.contains(['/', '\\']);
    (is_name && !name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_mind::sight::Activity;

    fn sees(app: (&str, &str), title: &str) -> Option<(Activity, Option<String>)> {
        let app = App { id: app.0.into(), name: app.1.into() };
        from_title(&app, Some(title)).map(|sight| (sight.activity, sight.subject().map(Into::into)))
    }

    const CHROME: (&str, &str) = ("com.google.Chrome", "Google Chrome");
    const PAINT: (&str, &str) = ("CLIPStudioPaint.exe", "CLIP STUDIO PAINT");

    #[test]
    fn a_title_says_what_it_is() {
        let some = |activity, subject: &str| Some((activity, Some(subject.to_string())));
        assert_eq!(sees(PAINT, "青い海.clip* - CLIP STUDIO PAINT PRO"), some(Activity::Draws, "青い海"));
        assert_eq!(sees(CHROME, "(3) 猫の一日 - YouTube - Google Chrome - Ren"), some(Activity::Watches, "猫の一日"));
        assert_eq!(
            sees(("msedge.exe", "Microsoft Edge"), "猫の一日 - YouTube - 個人 - Microsoft\u{200b} Edge"),
            some(Activity::Watches, "猫の一日")
        );
    }

    #[test]
    fn a_name_that_is_none_or_says_too_much_stays_out() {
        for (app, title, activity) in [
            (PAINT, "無題 - CLIP STUDIO PAINT", Activity::Draws),
            (PAINT, "CLIP STUDIO PAINT", Activity::Draws),
            (PAINT, "田中さんの似顔絵.clip - CLIP STUDIO PAINT", Activity::Draws),
            (PAINT, r"C:\Users\ren\海.clip - CLIP STUDIO PAINT", Activity::Draws),
            (CHROME, "病院の選び方 - YouTube - Google Chrome", Activity::Watches),
            (CHROME, "とても長い題名がついていて二十字ではおさまらない動画 - YouTube", Activity::Watches),
            (CHROME, "なやみごと - Google 検索 - Google Chrome", Activity::LooksUp),
            (("com.microsoft.Word", "Microsoft Word"), "企画書.docx", Activity::Writes),
        ] {
            assert_eq!(sees(app, title), Some((activity, None)), "{title}");
        }
        assert_eq!(sees(CHROME, "社内ポータル - Google Chrome - Ren"), None);
        assert_eq!(sees(("com.example.app", "なにか"), "なにか"), None);
    }
}
