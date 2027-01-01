//! The colors of theme.css, which the web views use too.

const THEME: &str = include_str!("../../../theme.css");

pub struct Theme {
    pub paper: String,
    pub ink: String,
    pub edge: String,
    pub own: String,
    pub guest: String,
    pub gift: String,
    pub cross: String,
}

impl Theme {
    pub fn new() -> Self {
        Self::from(|name| color(name).into())
    }

    /// The color of the own mascot, as red, green and blue.
    pub fn light() -> (u8, u8, u8) {
        let color = color("own");
        let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).expect("a color is #rrggbb");
        (part(1), part(3), part(5))
    }

    /// `color` gets the names in theme.css.
    pub fn from(mut color: impl FnMut(&'static str) -> String) -> Self {
        Self {
            paper: color("paper"),
            ink: color("ink"),
            edge: color("edge"),
            own: color("own"),
            guest: color("guest"),
            gift: color("gift"),
            cross: color("cross"),
        }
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
    fn ink_can_be_read_on_every_surface() {
        for surface in ["paper", "panel", "own", "guest", "gift"] {
            let (a, b) = (luminance(color(surface)) + 0.05, luminance(color("ink")) + 0.05);
            assert!(a.max(b) / a.min(b) >= 4.5, "ink on {surface}");
        }
    }
}
