//! What is known of apps by their names. To take one for another here only ever means to see less.

use crate::eyes::App;
use anone_mind::sight::Activity;

/// Whatever holds keys and money, what other people have written, and what shows several apps under one name.
const NEVER: &[&str] = &[
    // Passwords and keys
    "1password",
    "bitwarden",
    "keepass",
    "lastpass",
    "dashlane",
    "proton pass",
    "protonpass",
    "enpass",
    "nordpass",
    "com.apple.passwords",
    "keychain",
    "authenticator",
    "authy",
    "credential",
    // The system
    "systempreferences",
    "systemsettings",
    "system settings",
    "システム設定",
    "securityagent",
    "loginwindow",
    "applicationframehost",
    "regedit",
    // Money
    "銀行",
    "bank",
    "証券",
    "wallet",
    "ウォレット",
    "paypay",
    "moneyforward",
    "マネーフォワード",
    "zaim",
    // Letters and talks with others
    "mail",
    "メール",
    "outlook",
    "thunderbird",
    "mobilesms",
    "メッセージ",
    "messenger",
    "slack",
    "discord",
    "teams",
    "telegram",
    "signal",
    "whatsapp",
    "zoom",
    "facetime",
    "jp.naver.line",
    // Commands, with keys among them
    "terminal",
    "ターミナル",
    "iterm",
    "powershell",
    "wezterm",
    "alacritty",
    "ghostty",
    "anone",
];
const NEVER_EXACTLY: &[&str] = &["line", "line.exe", "cmd.exe", "conhost.exe", "explorer.exe"];

/// By their ids, with what they put into the title of an ordinary window. In a private one more follows right after that, in any
/// language. Chrome on Windows only says so to screen readers, and not surely, so it is not here.
const BROWSERS: &[(&str, &str)] = &[
    ("com.google.chrome", "google chrome"),
    ("com.microsoft.edgemac", "microsoft edge"),
    ("msedge.exe", "microsoft edge"),
    ("firefox.exe", "mozilla firefox"),
];
/// For these nobody has made sure of that.
const OTHER_BROWSERS: &[&str] = &[
    "safari",
    "browser",
    "ブラウザ",
    "chromium",
    "brave",
    "vivaldi",
    "opera",
    "orion",
    "duckduckgo",
    "librewolf",
    "waterfox",
    "floorp",
    "sleipnir",
    "chrome",
    "microsoft edge",
    "firefox",
];
const OTHER_BROWSERS_EXACTLY: &[&str] = &["arc", "arc.exe", "dia", "zen", "zen.exe"];

const PRIVATE: &[&str] = &["シークレット", "プライベート", "incognito", "inprivate", "private"];

/// What one does in an app, and whether its title has the name of a work that people would speak of.
const USES: &[(&[&str], Activity, bool)] = &[
    (
        &[
            "clip studio paint",
            "clipstudiopaint",
            "krita",
            "procreate",
            "ibis paint",
            "ibispaint",
            "medibang",
            "firealpaca",
            "aseprite",
            "photoshop",
            "illustrator",
            "mspaint",
        ],
        Activity::Draws,
        true,
    ),
    (
        &["microsoft word", "winword", "iwork.pages", "textedit", "notepad", "obsidian", "scrivener"],
        Activity::Writes,
        false,
    ),
    (&["spotify", "com.apple.music", "apple music", "itunes", "amazon music"], Activity::Listens, true),
    (&["vlc", "quicktime", "iina", "com.apple.tv", "netflix", "prime video"], Activity::Watches, true),
    (&["minecraft"], Activity::Plays, false),
    (&["visual studio code", "vscode", "xcode", "code.exe", "devenv.exe"], Activity::Makes, false),
    (&["blender", "unity.exe", "unityeditor", "godot", "garageband", "logic pro", "scratch"], Activity::Makes, true),
];

/// What one does on a site, by the name that it puts at the end of its titles. What someone looks up is left out: a few words say
/// too much of them, and no list catches that.
const SITES: &[(&[&str], Activity, bool)] = &[
    (&["youtube", "ニコニコ動画", "netflix", "twitch", "vimeo"], Activity::Watches, true),
    (&["youtube music", "spotify", "soundcloud"], Activity::Listens, true),
    (&["google 検索", "google search", "検索", "search", "wikipedia"], Activity::LooksUp, false),
    (&["google ドキュメント", "google docs"], Activity::Writes, false),
    (&["scratch", "scratch studio"], Activity::Makes, true),
];

pub(crate) type Use = (Activity, bool);

fn has(app: &App, words: &[&str]) -> bool {
    let (id, name) = (app.id.to_lowercase(), app.name.to_lowercase());
    words.iter().any(|word| id.contains(word) || name.contains(word))
}

fn is(app: &App, names: &[&str]) -> bool {
    let (id, name) = (app.id.to_lowercase(), app.name.to_lowercase());
    names.iter().any(|known| id == *known || name == *known)
}

fn brand(app: &App) -> Option<&'static str> {
    BROWSERS.iter().find(|(id, _)| app.id.eq_ignore_ascii_case(id)).map(|(_, brand)| *brand)
}

pub(crate) fn is_browser(app: &App) -> bool {
    brand(app).is_some()
}

/// Whether a person gets to choose this app at all.
pub fn can_be_allowed(app: &App) -> bool {
    let is_odd_browser = !is_browser(app) && (has(app, OTHER_BROWSERS) || is(app, OTHER_BROWSERS_EXACTLY));
    !app.id.is_empty() && !has(app, NEVER) && !is(app, NEVER_EXACTLY) && !is_odd_browser
}

/// True also if the title does not tell.
pub(crate) fn may_be_private(app: &App, title: Option<&str>) -> bool {
    let Some(brand) = brand(app) else { return false };
    let Some(title) = title.map(plain) else { return true };
    // The last one is from the browser. Those before it may be from the page.
    let is_ordinary = split(&title).iter().rfind(|part| part.starts_with(brand)).is_some_and(|part| *part == brand);
    !is_ordinary || PRIVATE.iter().any(|word| title.contains(word))
}

/// Edge has a mark in its name that cannot be seen.
fn plain(title: &str) -> String {
    title.to_lowercase().replace('\u{200b}', "")
}

const SEPARATORS: &[&str] = &[" - ", " — ", " – ", " | "];

pub(crate) fn split(title: &str) -> Vec<&str> {
    let mut parts = vec![title];
    for separator in SEPARATORS {
        parts = parts.into_iter().flat_map(|part| part.split(separator)).collect();
    }
    parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).collect()
}

pub(crate) fn use_of(app: &App) -> Option<Use> {
    USES.iter().find(|(words, ..)| has(app, words)).map(|(_, does, names)| (*does, *names))
}

pub(crate) fn use_of_site(name: &str) -> Option<Use> {
    let name = name.to_lowercase();
    SITES.iter().find(|(names, ..)| names.contains(&name.as_str())).map(|(_, does, names)| (*does, *names))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> App {
        App { id: id.into(), name: name.into() }
    }

    #[test]
    fn some_apps_cannot_be_chosen() {
        for (id, name) in [
            ("com.1password.1password", "1Password"),
            ("com.apple.keychainaccess", "キーチェーンアクセス"),
            ("com.apple.systempreferences", "システム設定"),
            ("ApplicationFrameHost.exe", "設定"),
            ("com.apple.Safari", "Safari"),
            ("chrome.exe", "Google Chrome"),
            ("org.mozilla.firefox", "Firefox"),
            ("company.thebrowser.Browser", "Arc"),
            ("com.google.Chrome.canary.helper", "みずほ銀行"),
            ("LINE.exe", "LINE"),
            ("com.apple.Terminal", "ターミナル"),
            ("", "なにか"),
        ] {
            assert!(!can_be_allowed(&app(id, name)), "{name}");
        }
        for (id, name) in [
            ("com.google.Chrome", "Google Chrome"),
            ("msedge.exe", "Microsoft Edge"),
            ("firefox.exe", "Firefox"),
            ("org.kde.krita", "krita"),
            ("com.spotify.client", "Spotify"),
        ] {
            assert!(can_be_allowed(&app(id, name)), "{name}");
        }
    }
    #[test]
    fn only_a_window_that_is_surely_an_ordinary_one_counts_as_such() {
        let (chrome, edge, firefox) = (app("com.google.Chrome", ""), app("msedge.exe", ""), app("firefox.exe", ""));
        for (app, title) in [
            (&chrome, "猫 - YouTube - Google Chrome"),
            (&chrome, "猫 - YouTube - Google Chrome - Ren"),
            (&edge, "猫 - 個人 - Microsoft\u{200b} Edge"),
            (&firefox, "猫 — Mozilla Firefox"),
        ] {
            assert!(!may_be_private(app, Some(title)), "{title}");
        }
        for (app, title) in [
            (&chrome, "猫 - YouTube - Google Chrome（シークレット モード）"),
            (&chrome, "猫 - YouTube - Google Chrome (Navigation privée)"),
            (&chrome, "猫 - Google Chrome - 使い方 - Google Chrome (Navigation privée)"),
            (&chrome, "猫 - YouTube"),
            (&edge, "猫 - [InPrivate] - Microsoft\u{200b} Edge"),
            (&firefox, "猫 — Mozilla Firefox プライベートブラウジング"),
            (&firefox, "猫 — Navigation privée de Mozilla Firefox"),
        ] {
            assert!(may_be_private(app, Some(title)), "{title}");
        }
        assert!(may_be_private(&chrome, None));
        assert!(!may_be_private(&app("org.kde.krita", "krita"), None));
    }
}
