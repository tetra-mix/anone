//! What a mascot can begin with when nothing has happened. Each of these is easy to answer, tells nobody what to do, and says nothing
//! that is not so.

use anone_voice::Question::{self, *};

pub struct Opener {
    /// It stays the same, as it is how it knows that it has asked that.
    pub name: &'static str,
    pub asks: Question,
    /// When it makes sense to ask: from one hour to another one, which can be on the next day.
    hours: (u8, u8),
    /// Not again for so many days.
    pub days: i64,
    /// What a short answer to it is, which is then worth remembering.
    pub topic: Option<&'static str>,
}

impl Opener {
    pub fn fits(&self, hour: u8) -> bool {
        let (from, to) = self.hours;
        if from <= to { (from..to).contains(&hour) } else { hour >= from || hour < to }
    }
}

const ANY: (u8, u8) = (0, 24);

const fn at(name: &'static str, asks: Question, hours: (u8, u8), days: i64) -> Opener {
    Opener { name, asks, hours, days, topic: None }
}

const fn of(name: &'static str, asks: Question, topic: &'static str) -> Opener {
    Opener { name, asks, hours: ANY, days: 10, topic: Some(topic) }
}

pub const QUESTIONS: &[Opener] = &[
    at("slept", Whether("よく眠れた"), (5, 11), 3),
    at("today", What("きょうはなにする"), (5, 13), 3),
    at("breakfast", What("朝はなに食べた"), (7, 11), 4),
    at("lunch", What("お昼はなに食べた"), (13, 16), 3),
    at("snack", Whether("おやつはもう食べた"), (15, 18), 4),
    at("day", What("きょうはどんな日だった"), (18, 2), 3),
    at("best", What("きょういちばんたのしかったのって、なんだった"), (19, 2), 5),
    at("supper", What("晩ごはんはなに食べた"), (20, 24), 4),
    at("now", What("いまなにしてる"), ANY, 4),
    at("sky", What("外はどんな天気な"), (7, 18), 4),
    at("good", Whether("最近、なにかいいことあった"), ANY, 8),
    at("into", What("最近、なににはまってる"), ANY, 10),
    at("off", What("つぎの休みはなにする"), ANY, 7),
    at("dream", What("きのうはどんな夢見た"), (5, 12), 8),
    at("child", What("小さいころはなにして遊んでた"), ANY, 30),
    at("night", What("朝と夜、どっちが好きな"), ANY, 30),
    at("sea", What("海と山、どっちが好きな"), ANY, 30),
    at("rice", What("ごはんとパン、どっちが好きな"), ANY, 30),
    at("pets", What("いぬとねこ、どっちが好きな"), ANY, 30),
    at("sun", What("晴れと雨、どっちが好きな"), ANY, 30),
    at("sweet", What("あまいのとしょっぱいの、どっちが好きな"), ANY, 30),
    at("bath", What("おふろとシャワー、どっちが好きな"), (17, 24), 30),
    at("train", What("電車と飛行機、どっちが好きな"), ANY, 30),
    at("hot", What("暑いのと寒いの、どっちが平気な"), ANY, 30),
    at("noodles", What("うどんとそば、どっちが好きな"), ANY, 30),
    at("early", What("早起きと夜ふかし、どっちがとくいな"), ANY, 30),
    at("quiet", What("にぎやかなのと静かなの、どっちが好きな"), ANY, 30),
    at("drink", What("いまなに飲んでる"), ANY, 6),
    at("desk", What("机の上ってなにがある"), ANY, 14),
    at("window", What("窓からなにが見える"), (7, 18), 14),
    at("laugh", What("最近いちばん笑ったのってなんだった"), ANY, 14),
    at("bought", What("最近なに買った"), ANY, 14),
    at("new", Whether("きょう、はじめて知ったことってある"), (15, 2), 7),
    at("after", What("これがおわったらなにする"), (9, 22), 5),
    at("tomorrow", What("あしたはなにする"), (19, 2), 4),
    at("walk", Whether("きょうは外に出た"), (14, 23), 4),
    at("birds", Whether("鳥と話したことってある"), ANY, 40),
    at("snow", Whether("雪だるまって作ったことある"), ANY, 40),
    at("fly", What("空を飛べたらどこに行く"), ANY, 30),
    at("small", What("マスコットくらい小さくなったらなにする"), ANY, 30),
    at("robot", What("ロボットがいたらなに頼む"), ANY, 30),
    at("island", What("無人島になに持っていく"), ANY, 30),
    at("animal", What("動物になるならなにがいい"), ANY, 30),
    at("time", What("むかしと未来、どっちに行ってみたい"), ANY, 30),
    of("dislikes", Whether("にがてな食べものってある"), "にがてな食べもの"),
    of("good at", Whether("とくいなことってある"), "とくいなこと"),
    of("would go", Whether("行ってみたい場所ってある"), "行ってみたい場所"),
    of("song", Whether("好きな曲ってある"), "好きな曲"),
    of("game", Whether("好きなゲームってある"), "好きなゲーム"),
    of("book", Whether("好きな本ってある"), "好きな本"),
    of("film", Whether("好きな映画ってある"), "好きな映画"),
    of("drinks", Whether("好きな飲みものってある"), "好きな飲みもの"),
    of("word", Whether("好きなことばってある"), "好きなことば"),
    of("flower", Whether("好きな花ってある"), "好きな花"),
    of("sweets", Whether("好きなおかしってある"), "好きなおかし"),
    of("day of week", Whether("好きな曜日ってある"), "好きな曜日"),
];

pub const WONDERS: &[&str] = &[
    "雲ってどんなにおいがする",
    "海ってどこまでつづいてる",
    "ねこっていつもなに考えてる",
    "画面のうらってどうなってる",
    "星ってぜんぶでいくつある",
    "夢ってどこから来る",
    "風ってどこで生まれる",
    "カーソルって夜もおきてる",
    "ごみ箱の中ってどうなってる",
    "虹ってさわれる",
    "魚っていつ寝てる",
    "あくびってどうしてうつる",
    "時計ってつかれない",
    "月ってどうしてついてくる",
    "アイスってどうしてすぐとける",
    "しゃっくりってどこから来る",
    "ペンギンって空にあこがれてる",
    "消したファイルってどこに行く",
    "ドーナツの穴ってどんな味な",
    "影って暗いところだとどこにいる",
    "くじらって歌の練習する",
    "電気ってねむくならない",
    "雪ってどんな音がする",
    "キーボードってくすぐったくない",
    "かみなりってなにに怒ってる",
    "たまごってどっちが上な",
    "ひまわりって夜はどっち向いてる",
    "かたつむりって引っこしする",
    "パンの耳ってなにか聞こえてる",
    "ねむいってどこから来る",
    "マウスって本物のねずみと仲いい",
    "砂漠って夜はしずかな",
    "においってどうして見えない",
    "砂時計っていそがしい",
    "こだまってどこに住んでる",
    "くしゃみってどうして二回出る",
    "サボテンってさみしくない",
    "飛行機雲ってだれが消してる",
    "エレベーターって上と下のどっちが好きな",
    "水たまりってどこに帰る",
    "電池って最後になに思う",
    "パズルの最後のひとつってどんな気分な",
    "信号って夜もねむくない",
    "ラッコってどうして手をつなぐ",
    "おばけってパソコン使う",
    "未読のメールってずっと待ってる",
    "たこの足ってけんかしない",
    "毛布ってどうしてあんなにえらい",
    "ふうせんってどこまで行く",
    "冷蔵庫の中って夜は暗い",
    "右と左ってどっちが先に生まれた",
    "スクリーンセーバーって夢な",
    "うさぎって月を見て懐かしくなる",
    "石ってなに考えてる",
    "ソファの下ってどこかにつづいてる",
    "ほこりってどこから集まってくる",
    "にじみってだれのしわざな",
    "音って最後はどこに行く",
    "まくらって夢を覚えてる",
    "ペンって書きたいことがある",
];

/// What the time of day makes it say: from one hour to another one. It is so then, and 〜だね goes with it.
pub const NOTICES: &[(u8, u8, &str)] = &[
    (5, 7, "ずいぶん早起き"),
    (11, 13, "そろそろお昼"),
    (15, 16, "おやつの時間"),
    (17, 19, "もう夕方"),
    (21, 23, "もう夜"),
    (23, 24, "もうすぐあした"),
    (0, 3, "もう真夜中"),
];

/// What it would like to do with the things that it likes, by what kind they are. `{}` is the thing.
pub const WISHES: &[(&str, &str)] = &[
    ("好きな色", "{}のもの、あつめたい"),
    ("好きな色", "{}にぬってみたい"),
    ("好きな食べもの", "{}食べてみたい"),
    ("好きな食べもの", "{}のにおい、かいでみたい"),
    ("好きな季節", "{}にお昼寝したい"),
    ("好きな動物", "{}に会ってみたい"),
    ("好きな動物", "{}の背中に乗ってみたい"),
    ("好きな場所", "{}に行ってみたい"),
    ("好きな場所", "{}の音、聞いてみたい"),
];
