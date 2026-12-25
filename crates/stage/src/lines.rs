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
            Self::FirstVisit => &["おじゃまします。", "いらっしゃい。ゆっくりしていって。", "うん、ありがとう。"],
            Self::VisitAgain => &["また来たよ。", "いらっしゃい。また会えたね。", "えへへ。"],
            Self::Pin => &["見て、これもらったんだ。", "わあ、いいね。似合ってる。", "帰ったら見せるんだ。"],
            Self::LeavesSoon => &["そろそろ帰る時間かも。", "もうそんな時間？", "うん。また来るね。"],
        }
    }
}

pub const AFTER_PLAY: &[Lines] = &[
    &["いまの、高くとべた！", "うん、見てたよ。"],
    &["ぴったりだったね。", "ね。もう一回やりたいな。"],
    &["ちょっと目がまわった。", "だいじょうぶ？"],
];

pub const AFTER_CHASE: &[Lines] =
    &[&["はやいなあ。", "へへ、追いつけた？"], &["ふう、いい運動。", "ちょっと休もうか。"]];

pub const SMALL_TALK: &[Lines] = &[
    &["ここ、すみっこが落ち着くね。", "わかる。ちょうどいいよね。"],
    &["いま、なに考えてた？", "んー、なんにも。", "いいね、それ。"],
    &["画面って、広いねえ。", "はしっこまで行くと、けっこう遠いよ。", "あとで行ってみたいな。"],
    &["髪、さわってもいい？", "だめ。くずれちゃう。", "そっか。"],
    &["なんだか眠くなってきた。", "じゃあ、いっしょにぼーっとしよう。"],
    &["まばたきしないで、何秒いける？", "えっと……あ、しちゃった。", "はやいよ。"],
];
