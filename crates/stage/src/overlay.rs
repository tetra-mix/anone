//! What is around the mascots: names, pins, what is said and the cushion. It changes rarely, so it is an SVG that is painted to
//! memory when it does, and the window only shows the picture.

use crate::{
    SIZE, WINDOW,
    input::{Hit, Target},
    marks::{Mark, Sign},
    theme::Theme,
};
use anone_core::{
    Actor, Cushion, Place, Scene,
    types::{Called, Pin},
};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{self, FontdbResolver, Resolvers, Tree, fontdb::Database},
};
use std::fmt::Write;

const FONTS: &str = "Hiragino Sans, Yu Gothic UI, Noto Sans CJK JP, Noto Sans JP, sans-serif";

/// The box of a mascot, with its name at the bottom.
const BOX_WIDTH: f64 = 150.0;
const BOX_TOP: f64 = 110.0;
fn box_left(place: Place) -> f64 {
    match place {
        Place::Own => 172.0,
        Place::Guest => 8.0,
    }
}

/// From where to where a mascot is, in logical pixels from the left of the window.
pub fn box_of(place: Place) -> (f64, f64) {
    (box_left(place), box_left(place) + BOX_WIDTH)
}

/// The middle of a head, from the top of the window, and the top of it. What is above that may be off the screen.
pub const HEAD: f64 = 179.0;
pub const HEAD_TOP: f64 = HEAD - 58.0;

/// Around a surface, for a wall behind the window that has the same color.
const EDGE: f64 = 1.0;
/// The corners of a surface.
const ROUND: f64 = 12.0;
const LABEL_HEIGHT: f64 = 22.0;
const LABEL_TOP: f64 = SIZE.1 - LABEL_HEIGHT - 4.0;
const MARGIN: f64 = 8.0;
/// The room of a dot before a text.
const DOT: f64 = 14.0;

/// Where the point of a bubble is, just above the head.
const SPEECH_TIP: f64 = 124.0;
const SPEECH_TAIL: f64 = 8.0;
const SPEECH_PADDING: f64 = 15.0;
/// How a bubble is written: the size of the letters, and from one row to the next. What is long is written small, so that it
/// can be read at once.
#[derive(Clone, Copy)]
struct Print {
    font: f64,
    row: f64,
}
const LARGE: Print = Print { font: 14.0, row: 21.0 };
const SMALL: Print = Print { font: 12.0, row: 16.8 };
/// How many rows a bubble has at most: large ones, and small ones.
const ROWS: (usize, usize) = (4, 5);
/// Where the tallest bubble above a head begins. With less than that on the screen, bubbles are below the head.
pub const SPEECH_TOP: f64 = SPEECH_TIP - SPEECH_TAIL - bubble_height(ROWS.0, LARGE);
/// Where the point of a bubble below a head is, just under the chin.
const LOW_TIP: f64 = 232.0;
/// How much lower the signs are then: a thought reaches the furthest up.
const LOW_THOUGHT: f64 = 42.0;
const LOW_SIGN: f64 = 18.0;

const fn bubble_height(rows: usize, print: Print) -> f64 {
    rows as f64 * print.row + 16.0
}

/// What is in a bubble at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    /// With a line break after each line.
    pub text: String,
    pub is_small: bool,
}

/// What a mascot says.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub place: Place,
    /// One of [`Painter::bubbles`].
    pub bubble: Bubble,
    /// Whether it is to the person, who can click it to answer.
    pub to_person: bool,
}

/// How to paint it, besides what there is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    /// Whether the cushion tells where the mascot is.
    pub asked: bool,
    /// Physical pixels for each logical one.
    pub scale: f64,
    /// Whether to draw the mascots too.
    pub bodies: bool,
    /// Whether what is above the heads is off the screen.
    pub is_high: bool,
}

pub struct Overlay {
    pub width: u32,
    pub height: u32,
    /// RGBA with premultiplied alpha, top row first.
    pub pixels: Vec<u8>,
    pub hits: Vec<Hit>,
}

pub struct Painter {
    options: usvg::Options,
    fonts: FontdbResolver,
    theme: Theme,
}

impl Painter {
    pub fn new() -> Self {
        let fonts = FontdbResolver::new(|| {
            let mut fonts = Database::new();
            fonts.load_system_fonts();
            fonts
        });
        Self {
            options: usvg::Options { languages: vec!["ja".into()], ..Default::default() },
            fonts,
            theme: Theme::new(),
        }
    }

    pub fn paint(&self, scene: &Scene, words: Option<&Words>, marks: &[Mark], style: Style) -> Overlay {
        let scale = style.scale;
        let (width, height) = ((SIZE.0 * scale).round() as u32, (WINDOW.1 * scale).round() as u32);
        let Sheet { svg, hits, .. } = self.sheet(scene, words, marks, style);
        let mut pixmap = Pixmap::new(width, height).expect("the window has a size");
        let tree = self.parse(&svg, WINDOW);
        resvg::render(&tree, Transform::from_scale(scale as f32, scale as f32), &mut pixmap.as_mut());
        Overlay { width, height, pixels: pixmap.take(), hits }
    }

    fn sheet(&self, scene: &Scene, words: Option<&Words>, marks: &[Mark], style: Style) -> Sheet<'_> {
        let Style { asked, bodies, is_high, .. } = style;
        let mut sheet = Sheet { painter: self, svg: String::new(), hits: Vec::new() };
        for actor in &scene.actors {
            // There the bubble is where the name would be.
            let is_covered = is_high && words.is_some_and(|words| words.place == actor.place);
            sheet.mascot(actor, bodies, !is_covered);
        }
        if let Some(cushion) = &scene.cushion {
            sheet.cushion(cushion, asked);
        }
        // What is said tells more than a sign, and is in the same place. Only the lens is always to be seen.
        let is_shown = |mark: &&Mark| mark.sign == Sign::Lens || words.is_none_or(|words| words.place != mark.place);
        for mark in marks.iter().filter(is_shown) {
            sheet.mark(mark, is_high);
        }
        // Last, so that it is above a mascot that it reaches.
        if let Some(words) = words {
            let speaker = scene.actors.iter().find(|actor| actor.place == words.place);
            let answers = speaker.filter(|_| words.to_person).map(|actor| actor.mascot_id);
            sheet.speech(words, answers, is_high);
        }
        sheet
    }

    fn parse(&self, content: &str, (width, height): (f64, f64)) -> Tree {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" font-family="{FONTS}" font-weight="500">{content}</svg>"#
        );
        let resolvers = Resolvers { font: &self.fonts, ..Default::default() };
        Tree::from_str(&svg, &self.options, &resolvers).expect("all text in it is escaped")
    }

    fn width(&self, text: &str, size: f64) -> f64 {
        let tree = self.parse(&format!(r#"<text id="t" font-size="{size}">{}</text>"#, escape(text)), SIZE);
        tree.node_by_id("t").and_then(|node| node.abs_bounding_box()).map_or(0.0, |area| f64::from(area.width()))
    }

    /// Puts what a mascot says into one bubble. Only what is too long even in small letters goes on in another one, if possible
    /// with a new sentence.
    pub fn bubbles(&self, text: &str) -> Vec<Bubble> {
        let (large, small) = ROWS;
        let text = text.trim();
        if text.is_empty() {
            return vec![Bubble { text: "…".into(), is_small: false }];
        }
        let lines = self.lines(text, LARGE);
        if lines.len() <= large {
            return vec![Bubble { text: lines.join("\n"), is_small: false }];
        }
        let mut pages: Vec<Vec<String>> = Vec::new();
        let mut page = String::new();
        for sentence in text.split_inclusive(['。', '！', '？', '!', '?', '\n']) {
            if sentence.trim().is_empty() {
                continue;
            }
            let longer = self.lines(&format!("{page}{sentence}"), SMALL);
            if page.is_empty() || longer.len() > small {
                page = sentence.into();
                pages.extend(self.lines(sentence, SMALL).chunks(small).map(<[_]>::to_vec));
            } else {
                page += sentence;
                *pages.last_mut().expect("the page has begun") = longer;
            }
        }
        pages.iter().map(|lines| Bubble { text: lines.join("\n"), is_small: true }).collect()
    }

    fn lines(&self, text: &str, print: Print) -> Vec<String> {
        const WIDEST: f64 = SIZE.0 - 2.0 * MARGIN - 2.0 * SPEECH_PADDING;
        text.lines().flat_map(|line| self.wrap(line, print.font, WIDEST, usize::MAX)).collect()
    }

    /// Breaks a text into at most `lines` lines that are no wider than `width`. What does not fit ends in an ellipsis.
    fn wrap(&self, text: &str, size: f64, width: f64, lines: usize) -> Vec<String> {
        let mut rest: Vec<char> = text.trim().chars().collect();
        let mut result = Vec::new();
        while !rest.is_empty() && result.len() < lines {
            let fits = |count: usize, end: &str| {
                let line: String = rest[..count].iter().collect();
                self.width(&(line + end), size) <= width
            };
            if fits(rest.len(), "") {
                result.push(rest.iter().collect());
                break;
            }
            let end = if result.len() + 1 == lines { "…" } else { "" };
            // The longest beginning that fits, and at least one character so that it ends.
            let (mut low, mut high) = (1, rest.len());
            while low < high {
                let middle = (low + high).div_ceil(2);
                if fits(middle, end) { low = middle } else { high = middle - 1 }
            }
            result.push(rest.drain(..low).chain(end.chars()).collect());
        }
        result
    }
}

/// What is painted around the mascots, as an SVG with its text as shapes. Its colors are the variables of theme.css, so that a
/// page can show it in others.
pub fn drawing(scene: &Scene, words: Option<&Words>, asked: bool) -> String {
    let mut names = Vec::new();
    // An SVG that was read has no variables any more, so each of them is a color of its own until then.
    let theme = Theme::from(|name| {
        names.push(name);
        format!("#0000{:02x}", names.len())
    });
    let painter = Painter { theme, ..Painter::new() };
    let tree = painter.parse(&painter.sheet(scene, words, &[], Style { asked, ..Style::default() }).svg, SIZE);
    let svg = tree.to_string(&usvg::WriteOptions {
        indent: usvg::Indent::None,
        coordinates_precision: 2,
        ..Default::default()
    });
    names
        .iter()
        .enumerate()
        .fold(svg, |svg, (i, name)| svg.replace(&format!("#0000{:02x}", i + 1), &format!("var(--color-{name})")))
}

struct Sheet<'a> {
    painter: &'a Painter,
    svg: String,
    hits: Vec<Hit>,
}

impl<'a> Sheet<'a> {
    fn color(&self, place: Place) -> &'a str {
        match place {
            Place::Own => &self.painter.theme.own,
            Place::Guest => &self.painter.theme.guest,
        }
    }

    fn add(&mut self, svg: std::fmt::Arguments) {
        self.svg.write_fmt(svg).expect("a string takes everything");
    }

    fn hit(&mut self, x: f64, y: f64, width: f64, height: f64, target: Target) {
        self.hits.push(Hit { x, y, width, height, target });
    }

    fn mascot(&mut self, actor: &Actor, body: bool, is_named: bool) {
        let left = box_left(actor.place);
        if body {
            self.body(actor, left);
        }
        let name = match &actor.owner_name {
            Some(owner) => format!("{owner}の{}", actor.name),
            None => actor.name.clone(),
        };
        self.hit(left + 18.0, BOX_TOP + 22.0, 114.0, 108.0, Target::Mascot(actor.mascot_id));
        if name.is_empty() || !is_named {
            return;
        }
        // The pin hangs on the name, because the mascot moves and this picture does not.
        let room = if actor.pin.is_some() { 20.0 } else { 0.0 };
        // It hangs where the dot would be.
        let dot = actor.pin.is_none().then(|| self.color(actor.place));
        let (label, _) = self.label(&name, left + (BOX_WIDTH + room) / 2.0, BOX_WIDTH - room, dot);
        if let Some(pin) = actor.pin {
            let (x, y) = (label - 8.0, LABEL_TOP + LABEL_HEIGHT / 2.0);
            let Theme { ink, gift, .. } = &self.painter.theme;
            let shape = pin_shape(pin);
            self.add(format_args!(
                r#"<circle cx="{x}" cy="{y}" r="14" fill="{gift}"/>
                <g transform="translate({} {})" fill="{ink}" stroke="{gift}" stroke-width="1.5" stroke-linejoin="round">{shape}</g>"#,
                x - 12.0,
                y - 12.0,
            ));
        }
    }

    fn mark(&mut self, mark: &Mark, is_high: bool) {
        let low = match mark.sign {
            _ if !is_high => 0.0,
            Sign::Thought(_) => LOW_THOUGHT,
            _ => LOW_SIGN,
        };
        let x = box_left(mark.place) + BOX_WIDTH / 2.0 + f64::from(mark.shift.0);
        let y = HEAD + low - f64::from(mark.shift.1);
        let shape = mark.sign.draw(mark.frame, &self.painter.theme);
        self.add(format_args!(r#"<g transform="translate({x} {y})">{shape}</g>"#));
    }

    /// A stand-in for the model. Its color tells mascots apart.
    fn body(&mut self, actor: &Actor, left: f64) {
        const COLORS: [&str; 6] = ["#f2c9a1", "#b9d7ea", "#cfe3b4", "#e6c3dc", "#f3dd8f", "#c9c3ec"];
        let color = COLORS[actor.mascot_id.as_bytes()[0] as usize % COLORS.len()];
        let eye = if actor.thinking || actor.asleep { 1.5 } else { 6.0 };
        self.add(format_args!(
            r##"<g transform="translate({left} {BOX_TOP})">
            <ellipse cx="75" cy="132" rx="42" ry="6" fill="#000" opacity=".12"/>
            <path d="M42 48 36 22l22 14M108 48l6-26-22 14" fill="{color}" stroke="{color}" stroke-width="8" stroke-linejoin="round"/>
            <path d="M75 30c34 0 48 26 48 54s-18 46-48 46-48-18-48-46 14-54 48-54Z" fill="{color}"/>
            <ellipse cx="75" cy="104" rx="27" ry="21" fill="#fff" opacity=".55"/>
            <ellipse cx="57" cy="74" rx="4.5" ry="{eye}" fill="#2b2a28"/><ellipse cx="93" cy="74" rx="4.5" ry="{eye}" fill="#2b2a28"/>
            <path d="M69 85q6 5 12 0" fill="none" stroke="#2b2a28" stroke-width="2.5" stroke-linecap="round"/>
            <circle cx="46" cy="86" r="6" fill="#f08a8a" opacity=".5"/><circle cx="104" cy="86" r="6" fill="#f08a8a" opacity=".5"/>"##
        ));
        if actor.thinking {
            self.add(format_args!(
                r##"<g fill="#8a8d88"><circle cx="112" cy="22" r="4"/><circle cx="124" cy="14" r="5"/><circle cx="138" cy="10" r="6"/></g>"##
            ));
        }
        self.add(format_args!("</g>"));
    }

    /// A small line of text at the bottom, with a dot in the color of the mascot, around `center` but inside the window. Says where it begins and how wide it is.
    fn label(&mut self, text: &str, center: f64, room: f64, dot: Option<&str>) -> (f64, f64) {
        const FONT: f64 = 12.0;
        const PADDING: f64 = 10.0;
        let text = self.painter.wrap(text, FONT, room - DOT - 2.0 * PADDING, 1).concat();
        let before = if dot.is_some() { DOT } else { 0.0 };
        let width = self.painter.width(&text, FONT) + before + 2.0 * PADDING;
        let left = (center - width / 2.0).min(SIZE.0 - MARGIN - width);
        self.surface(left, LABEL_TOP, width, LABEL_HEIGHT, 7.0);
        if let Some(color) = dot {
            self.dot(left + PADDING, LABEL_TOP + LABEL_HEIGHT / 2.0, color);
        }
        self.text(&text, left + PADDING + before, LABEL_TOP + 15.4, FONT, &self.painter.theme.ink);
        (left, width)
    }

    /// What the app itself says is on this.
    fn surface(&mut self, x: f64, y: f64, width: f64, height: f64, round: f64) {
        let Theme { paper, edge, .. } = &self.painter.theme;
        self.add(format_args!(
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{round}" fill="{paper}" stroke="{edge}" stroke-width="{EDGE}"/>"#
        ));
    }

    /// At the left of a text.
    fn dot(&mut self, x: f64, y: f64, color: &str) {
        self.add(format_args!(r#"<circle cx="{}" cy="{y}" r="4" fill="{color}"/>"#, x + 4.0));
    }

    fn text(&mut self, text: &str, x: f64, y: f64, size: f64, fill: &str) {
        let text = escape(text);
        self.add(format_args!(r#"<text x="{x}" y="{y}" font-size="{size}" fill="{fill}">{text}</text>"#));
    }

    fn cushion(&mut self, cushion: &Cushion, asked: bool) {
        let answer = match cushion.called {
            Some(Called::Coming) => "・帰るって",
            Some(Called::Staying) => "・まだ遊ぶって",
            None => "",
        };
        let text = if asked { format!("{}のところ{answer}", cushion.host_name) } else { "おでかけ中".into() };
        let center = box_left(Place::Own) + BOX_WIDTH / 2.0;
        let (left, width) = self.label(&text, center, SIZE.0 - 2.0 * MARGIN, None);
        let (x, y) = (center - 32.0, LABEL_TOP - 34.0);
        let Theme { ink, own, .. } = &self.painter.theme;
        self.add(format_args!(
            r#"<g transform="translate({x} {y})"><path d="M2 14v6c0 13 60 13 60 0v-6Z" fill="{own}"/><path d="M2 14v6c0 13 60 13 60 0v-6Z" fill="{ink}" opacity=".3"/>
            <ellipse cx="32" cy="14" rx="30" ry="10" fill="{own}"/><circle cx="32" cy="14" r="2" fill="{ink}"/></g>"#
        ));
        self.hit(x, y, 64.0, 34.0, Target::Cushion);
        self.hit(left, LABEL_TOP, width, LABEL_HEIGHT, Target::Cushion);
    }

    fn speech(&mut self, words: &Words, answers: Option<uuid::Uuid>, is_high: bool) {
        let print = if words.bubble.is_small { SMALL } else { LARGE };
        let lines: Vec<_> = words.bubble.text.lines().collect();
        let widest = lines.iter().map(|line| self.painter.width(line, print.font)).fold(0.0, f64::max);
        let width = (widest + 2.0 * SPEECH_PADDING).max(48.0);
        let height = bubble_height(lines.len(), print);
        let tip = box_left(words.place) + BOX_WIDTH / 2.0;
        let left = (tip - width / 2.0).clamp(MARGIN, SIZE.0 - MARGIN - width);
        let top = if is_high { LOW_TIP + SPEECH_TAIL } else { SPEECH_TIP - SPEECH_TAIL - height };
        let (right, bottom) = (left + width, top + height);
        let Theme { paper, ink, edge, .. } = &self.painter.theme;
        let (l, r, t, b) = (left + ROUND, right - ROUND, top + ROUND, bottom - ROUND);
        let (from, to) = (tip + 7.0, tip - 7.0);
        // One path, so that no line is between the bubble and its tail.
        let (above, below) = if is_high {
            (format!("H{to}L{tip} {LOW_TIP}L{from} {top}"), String::new())
        } else {
            (String::new(), format!("H{from}L{tip} {SPEECH_TIP}L{to} {bottom}"))
        };
        self.add(format_args!(
            r##"<path d="M{l} {top}{above}H{r}A{ROUND} {ROUND} 0 0 1 {right} {t}V{b}A{ROUND} {ROUND} 0 0 1 {r} {bottom}{below}H{l}A{ROUND} {ROUND} 0 0 1 {left} {b}V{t}A{ROUND} {ROUND} 0 0 1 {l} {top}Z" fill="{paper}" stroke="{edge}" stroke-width="{EDGE}"/>"##,
        ));
        for (row, line) in lines.iter().enumerate() {
            self.text(line, left + SPEECH_PADDING, top + 9.0 + print.font + row as f64 * print.row, print.font, ink);
        }
        if let Some(mascot) = answers {
            self.hit(left, top, width, height, Target::Mascot(mascot));
        }
    }
}

fn escape(text: &str) -> String {
    // Control characters are not allowed in XML at all.
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The same shapes as in ui.tsx, 24 pixels wide. They are filled, and lines are in the color of what is around them.
fn pin_shape(pin: Pin) -> &'static str {
    match pin {
        Pin::PaperPlane => r#"<path d="M4 12 20 5l-5 14-3.5-5.5L4 12Z" stroke="none"/><path d="M11.5 13.5 20 5"/>"#,
        Pin::Star => {
            r#"<path d="m12 4 2.4 5 5.6.7-4.1 3.8 1.1 5.5-5-2.8L7 19l1.1-5.5L4 9.7 9.6 9 12 4Z" stroke="none"/>"#
        }
        Pin::Leaf => r#"<path d="M5 19C4 10 10 5 20 4c0 10-5 16-15 15Z" stroke="none"/><path d="m4 20 10-10"/>"#,
        Pin::Coffee => {
            r#"<path d="M14 9h3.5a2.8 2.8 0 0 1 0 5.6H14V13h3a1.2 1.2 0 0 0 0-2.4h-3Z" stroke="none"/><path d="M5 7.5h10.5V14a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4Z" stroke="none"/>"#
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ledge::FEET, marks::Idea};
    use uuid::Uuid;

    fn actor(place: Place, name: &str) -> Actor {
        Actor {
            mascot_id: Uuid::from_u128(1),
            place,
            name: name.into(),
            look: None,
            nature: Default::default(),
            owner_name: None,
            leaves_at: None,
            bond: Default::default(),
            fondness: Default::default(),
            loose: false,
            pin: None,
            thinking: false,
            asleep: false,
            mood: None,
            errand: None,
            says: None,
            cue: None,
        }
    }

    /// How many pixels are as dark as text and lines.
    fn dark(overlay: &Overlay) -> usize {
        overlay.pixels.chunks(4).filter(|p| p[3] > 200 && p[0] < 100 && p[1] < 100).count()
    }

    #[test]
    fn writes_names_as_they_are() {
        let painter = Painter::new();
        let paint = |name: &str| {
            let scene = Scene { actors: vec![actor(Place::Own, name)], ..Scene::default() };
            painter.paint(&scene, None, &[], Style { scale: 2.0, ..Style::default() })
        };
        assert_eq!((paint("ミモ").width, paint("ミモ").height), (660, 684));
        // The outline of the label is dark too.
        let none = dark(&paint(""));
        // The system has a font with Japanese: different letters give different pictures, and not the same empty box.
        assert!(dark(&paint("ミモ")) > none + 20);
        assert_ne!(paint("ミモ").pixels, paint("ポポ").pixels);
        // What means something in SVG is only text here.
        assert!(dark(&paint("<&\"'>\u{1}")) > none + 20);
    }

    #[test]
    fn keeps_long_texts_inside() {
        let painter = Painter::new();
        let long = "とてもとてもとても長い名前".repeat(4);
        let label = painter.wrap(&long, 12.0, 126.0, 1);
        assert!(label.len() == 1 && label[0].ends_with('…') && painter.width(&label[0], 12.0) <= 126.0);
        let lines = painter.wrap("レンのポポが遊びに来たいってとてもとてもとても", 14.0, 200.0, 2);
        assert_eq!(lines.len(), 2);
        assert_eq!(painter.wrap("ミモ", 12.0, 126.0, 1), ["ミモ"]);

        let scene =
            Scene { cushion: Some(Cushion { host_name: long, called: Some(Called::Staying) }), ..Scene::default() };
        for hit in
            painter.paint(&scene, None, &[], Style { asked: true, scale: 1.0, bodies: true, is_high: false }).hits
        {
            assert!(hit.x >= 0.0 && hit.x + hit.width <= SIZE.0 && hit.y + hit.height <= SIZE.1, "{hit:?}");
        }
    }

    #[test]
    fn what_is_long_is_written_small_before_it_is_taken_apart() {
        let painter = Painter::new();
        let short = "うん、聞いてるよ。";
        // As long as an answer should be at most, and a longer one.
        let (answer, longer) =
            (&"きょうは本を読んでたよ。".repeat(4)[..40 * 3], &"あのね、窓の上はね、".repeat(11)[..100 * 3]);
        for (text, is_small) in [(short, false), (answer, false), (longer, true)] {
            let [bubble] = &painter.bubbles(text)[..] else { panic!("{text} is taken apart") };
            assert_eq!((bubble.text.replace('\n', ""), bubble.is_small), (text.to_owned(), is_small));
        }
        // Too long for one: each begins with a sentence, and nothing is left out.
        let story = "とてもながいはなしをするよ。".repeat(20);
        let parts: Vec<_> = painter.bubbles(&story).iter().map(|bubble| bubble.text.replace('\n', "")).collect();
        assert!(parts.len() > 1 && parts.iter().all(|part| part.ends_with('。')), "{parts:?}");
        assert_eq!(parts.concat(), story);
        assert!(painter.bubbles(&"あ".repeat(400)).iter().all(|bubble| bubble.text.lines().count() <= ROWS.1));
        // Empty lines between them do not make one go missing.
        let (long, next) = ("あ".repeat(400), "つぎ。");
        assert!(
            painter
                .bubbles(&format!("{long}。\n\n{next}"))
                .iter()
                .map(|bubble| bubble.text.replace('\n', ""))
                .collect::<String>()
                == format!("{long}。{next}")
        );
        assert_eq!(painter.bubbles(" \n")[0].text, "…");
    }

    #[test]
    fn what_is_said_stays_inside() {
        let painter = Painter::new();
        for place in [Place::Own, Place::Guest] {
            let scene = Scene { actors: vec![actor(place, "ミモ")], ..Scene::default() };
            for (long, is_high) in [(80, false), (400, false), (80, true), (400, true)] {
                let bubble = painter.bubbles(&"あ".repeat(long))[0].clone();
                let words = Words { place, bubble, to_person: true };
                let overlay =
                    painter.paint(&scene, Some(&words), &[], Style { scale: 1.0, is_high, ..Style::default() });
                let hit = overlay.hits.last().unwrap();
                assert!(hit.x >= 0.0 && hit.x + hit.width <= SIZE.0, "{hit:?}");
                // Above the head, or below the face of someone who is at the top of the screen.
                let (from, to) = if is_high { (FEET, WINDOW.1) } else { (SPEECH_TOP, HEAD_TOP) };
                assert!(hit.y >= from && hit.y + hit.height <= to, "{hit:?}");
            }
        }
    }

    #[test]
    fn signs_are_on_the_screen_when_the_head_is_at_the_top_of_it() {
        let painter = Painter::new();
        let scene = Scene { actors: vec![actor(Place::Own, "")], ..Scene::default() };
        for sign in Sign::ALL {
            let mark = Mark { place: Place::Own, sign, frame: sign.still(), shift: (0, 0) };
            let overlay = painter.paint(&scene, None, &[mark], Style { scale: 1.0, is_high: true, ..Style::default() });
            let first = overlay.pixels.chunks(4).position(|pixel| pixel[3] > 0).unwrap() / SIZE.0 as usize;
            assert!(first as f64 >= HEAD_TOP, "{sign:?}: {first}");
        }
    }

    #[test]
    fn every_sign_is_beside_the_head_and_inside() {
        let painter = Painter::new();
        for place in [Place::Own, Place::Guest] {
            for sign in Sign::ALL.into_iter().chain(Idea::ALL.map(Sign::Thought)) {
                for frame in (0..40).step_by(3).chain([sign.still()]) {
                    // Without the name, only the sign is left.
                    let mark = Mark { place, sign, frame, shift: (0, 16) };
                    let scene = Scene { actors: vec![actor(place, "")], ..Scene::default() };
                    let paint =
                        |marks: &[Mark]| painter.paint(&scene, None, marks, Style { scale: 1.0, ..Style::default() });
                    let seen: Vec<_> = paint(&[mark]).pixels.chunks(4).map(|pixel| pixel[3] > 0).collect();
                    let width = SIZE.0 as usize;
                    let (left, right) = box_of(place);
                    for (at, _) in seen.iter().enumerate().filter(|(_, seen)| **seen) {
                        let (x, y) = ((at % width) as f64, (at / width) as f64);
                        assert!(x > 0.0 && x < SIZE.0 - 1.0 && y > 60.0 && y < HEAD, "{sign:?} {frame}: {x} {y}");
                        assert!((left..right + 8.0).contains(&x), "{sign:?} {frame}: {x}");
                    }
                    assert!(frame != sign.still() || seen.iter().any(|seen| *seen), "{sign:?}");
                }
            }
        }
    }
}
