//! The colors of theme.css, which the web views use too.

const THEME: &str = include_str!("../../../theme.css");

pub struct Theme {
    pub paper: &'static str,
    pub ink: &'static str,
    pub own: &'static str,
    pub guest: &'static str,
    pub gift: &'static str,
}

impl Theme {
    pub fn new() -> Self {
        Self { paper: color("paper"), ink: color("ink"), own: color("own"), guest: color("guest"), gift: color("gift") }
    }
}

fn color(name: &str) -> &'static str {
    let (_, rest) = THEME.split_once(&format!("--color-{name}: ")).unwrap_or_else(|| panic!("theme.css has no {name}"));
    rest.split_once(';').expect("theme.css ends a color with a semicolon").0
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
    fn ink_can_be_read_on_every_color() {
        let Theme { paper, ink, own, guest, gift } = Theme::new();
        for color in [paper, own, guest, gift] {
            let (a, b) = (luminance(color) + 0.05, luminance(ink) + 0.05);
            assert!(a.max(b) / a.min(b) >= 4.5, "{ink} on {color}");
        }
    }
}
