//! What two mascots say to each other. It is only about what both of them see right now: never about their owners, what was
//! said to one of them, or a message that one carries. That stays so when a model writes the lines.

/// Said by turns. The first line is by the one who begins.
pub type Lines = &'static [&'static str];

/// Something that has just happened, to talk about at the next opportunity. The guest begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    FirstVisit,
    VisitAgain,
    /// The person at this PC has given the guest a pin.
    Pin,
    LeavesSoon,
}

impl Topic {
    pub fn lines(self) -> Lines {
        match self {
            Self::FirstVisit => &["おじゃまします", "いらっしゃい！"],
            Self::VisitAgain => &["また来たよ", "おかえり…じゃないや"],
            Self::Pin => &["見て、もらった！", "いいなあ"],
            Self::LeavesSoon => &["そろそろ帰るね", "え、もう？", "また来る！"],
        }
    }
}

pub const AFTER_PLAY: &[Lines] =
    &[&["高くとべた！", "見てた！"], &["ぴったり！", "もう一回！"], &["目がまわる…", "だいじょうぶ？"]];

pub const AFTER_CHASE: &[Lines] = &[&["はやい！", "へへ"], &["つかれた…", "ひとやすみ"]];

pub const SMALL_TALK: &[Lines] = &[
    &["すみっこ、いいね", "わかる"],
    &["なに考えてた？", "なんにも", "いいね"],
    &["画面、広いね", "はしっこ遠いよ"],
    &["髪さわっていい？", "だめ！"],
    &["ねむい…", "ぼーっとしよ"],
    &["にらめっこしよ", "…", "負けた！"],
];
