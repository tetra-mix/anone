//! What mascots like, and the words by which one of them knows what another one is talking about. What is not in here is talked
//! about, and not remembered: to make more of it would take a model, and those make things up.

use uuid::Uuid;

/// What there is to like, and what of it.
const TASTES: &[(&str, &[&str])] = &[
    ("好きな色", &["青", "赤", "緑", "黄色", "紫", "オレンジ", "白", "水色"]),
    ("好きな食べもの", &["プリン", "おにぎり", "カレー", "ラーメン", "りんご", "パン", "ココア", "たまごやき"]),
    ("好きな季節", &["春", "夏", "秋", "冬"]),
    ("好きな動物", &["ねこ", "いぬ", "うさぎ", "ペンギン", "くじら", "きつね"]),
    ("好きな場所", &["海", "山", "川", "森", "空", "宇宙"]),
    ("好きなこと", &["絵", "音楽", "ゲーム", "読書", "おさんぽ", "おひるね", "電車"]),
];

/// As people also write it.
const ALSO: &[(&str, &str)] = &[
    ("猫", "ねこ"),
    ("ネコ", "ねこ"),
    ("犬", "いぬ"),
    ("イヌ", "いぬ"),
    ("みどり", "緑"),
    ("むらさき", "紫"),
    ("あお", "青"),
    ("雪", "冬"),
    ("桜", "春"),
    ("星", "宇宙"),
    ("歌", "音楽"),
    ("曲", "音楽"),
    ("ピアノ", "音楽"),
    ("本を", "読書"),
];

pub fn kinds() -> impl Iterator<Item = &'static str> + Clone {
    TASTES.iter().map(|(kind, _)| *kind)
}

/// It was born with these, as with its temper.
pub fn own(mascot: Uuid) -> Vec<(&'static str, &'static str)> {
    let bytes = mascot.as_bytes();
    let pick = |(i, (kind, all)): (usize, &(&'static str, &'static [&'static str]))| {
        (*kind, all[bytes[i] as usize % all.len()])
    };
    TASTES.iter().enumerate().map(pick).collect()
}

/// Which of them someone asks for.
pub fn kind_in(text: &str) -> Option<&'static str> {
    let asks = |kind: &&str| {
        let what = kind.trim_start_matches("好きな");
        text.contains("好き") && (text.contains(what) || (what == "食べもの" && text.contains("食べ物")))
    };
    // The last one goes with anything.
    kinds().filter(|kind| *kind != "好きなこと").find(asks).or_else(|| kinds().find(|kind| text.contains(kind)))
}

/// What of the things that it knows comes up in there, with what kind each is.
pub fn things_in(text: &str) -> Vec<(&'static str, &'static str)> {
    let is_there =
        |thing: &str| text.contains(thing) || ALSO.iter().any(|(also, is)| *is == thing && text.contains(also));
    TASTES
        .iter()
        .flat_map(|(kind, all)| all.iter().map(|thing| (*kind, *thing)))
        .filter(|(_, thing)| is_there(thing))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_what_is_asked_for() {
        assert_eq!(kind_in("ねえ、好きな色ってある？"), Some("好きな色"));
        assert_eq!(kind_in("食べ物は何が好き？"), Some("好きな食べもの"));
        assert_eq!(kind_in("きのう何してた？"), None);
        assert_eq!(things_in("飼い主が青い絵を描いてたよ"), [("好きな色", "青"), ("好きなこと", "絵")]);
        assert_eq!(things_in("猫と遊んだ"), [("好きな動物", "ねこ")]);
    }

    #[test]
    fn what_it_likes_never_changes() {
        let mascot = Uuid::from_u128(0x1234_5678_9abc_def0_1234_5678_9abc_def0);
        assert_eq!(own(mascot), own(mascot));
        assert_eq!(own(mascot).len(), kinds().count());
    }
}
