//! The colors of theme.css, which the web views use too.

const THEME: &str = include_str!("../../../theme.css");

/// A color and the one for what is written on it.
#[derive(Clone, Copy)]
pub struct Tone {
    pub fill: &'static str,
    pub text: &'static str,
}

pub struct Theme {
    pub paper: &'static str,
    pub own: Tone,
    pub guest: Tone,
    pub gift: Tone,
}

impl Theme {
    pub fn new() -> Self {
        let tone = |name| Tone { fill: color(name), text: color(&format!("on-{name}")) };
        Self { paper: color("paper"), own: tone("own"), guest: tone("guest"), gift: tone("gift") }
    }
}

fn color(name: &str) -> &'static str {
    let (_, rest) = THEME.split_once(&format!("--color-{name}: ")).unwrap_or_else(|| panic!("theme.css has no {name}"));
    rest.split_once(';').expect("theme.css ends a color with a semicolon").0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contrast of WCAG.
    fn contrast(Tone { fill, text }: Tone) -> f64 {
        let light = |color: &str| {
            let part = |at: usize| {
                let value = f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap()) / 255.0;
                if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5) + 0.05
        };
        let (a, b) = (light(fill), light(text));
        a.max(b) / a.min(b)
    }

    #[test]
    fn what_is_written_can_be_read() {
        let Theme { paper, own, guest, gift } = Theme::new();
        let me = Tone { fill: color("me"), text: color("on-me") };
        for tone in [own, guest, gift, me, Tone { fill: paper, text: color("ink") }] {
            assert_eq!((tone.fill.len(), tone.text.len()), (7, 7));
            assert!(contrast(tone) >= 4.5, "{} on {}", tone.text, tone.fill);
        }
    }
}
