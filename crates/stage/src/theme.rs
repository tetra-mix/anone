//! The colors of theme.css, which the web views use too.

const THEME: &str = include_str!("../../../theme.css");

pub struct Theme {
    pub ink: String,
    pub own: String,
    pub guest: String,
    pub gift: String,
    pub say_own: String,
    pub say_own_edge: String,
    pub say_guest: String,
    pub say_guest_edge: String,
    pub on_say: String,
    pub write: String,
    pub write_edge: String,
    pub on_write: String,
}

impl Theme {
    pub fn new() -> Self {
        Self::from(|name| color(name).into())
    }

    /// `color` gets the names in theme.css.
    pub fn from(mut color: impl FnMut(&'static str) -> String) -> Self {
        Self {
            ink: color("ink"),
            own: color("own"),
            guest: color("guest"),
            gift: color("gift"),
            say_own: color("say-own"),
            say_own_edge: color("say-own-edge"),
            say_guest: color("say-guest"),
            say_guest_edge: color("say-guest-edge"),
            on_say: color("on-say"),
            write: color("write"),
            write_edge: color("write-edge"),
            on_write: color("on-write"),
        }
    }
}

fn color(name: &str) -> &'static str {
    let (_, rest) = THEME.split_once(&format!("--color-{name}: ")).unwrap_or_else(|| panic!("theme.css has no {name}"));
    let value = rest.split_once(';').expect("theme.css ends a color with a semicolon").0;
    match value.strip_prefix("var(--color-").and_then(|other| other.strip_suffix(')')) {
        Some(other) => color(other),
        None => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative luminance of WCAG.
    fn luminance(color: &str) -> f64 {
        assert!(color.len() == 7 && color.starts_with('#'), "{color}");
        let part = |at: usize| {
            let value = f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap()) / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    #[test]
    fn text_can_be_read() {
        for (text, on) in [
            ("ink", "paper"),
            ("ink", "gift"),
            ("ink", "panel"),
            ("ink", "own"),
            ("ink", "guest"),
            ("on-say", "say-own"),
            ("on-say", "say-guest"),
            ("on-write", "write"),
            ("on-said", "said"),
            ("on-head", "head"),
        ] {
            let (a, b) = (luminance(color(text)) + 0.05, luminance(color(on)) + 0.05);
            assert!(a.max(b) / a.min(b) >= 4.5, "{text} on {on}");
        }
    }
}
