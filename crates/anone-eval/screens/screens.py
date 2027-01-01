"""Screens that nobody has: what a person could have in front of them, drawn up for trying out how well they are told apart.

    python3 screens.py OUT

Makes OUT/{tune,holdout}/NAME.png, NAME.txt (what stands there, as it is in the page) and NAME.ocr.txt (what PP-OCR reads, for which
`rapidocr` and `onnxruntime` have to be there). The name begins with what is being done. It needs Google Chrome, and no network
apart from the models of the first run of PP-OCR. None of these imitates a real app, and no two sets share a layout.
"""

import html
import random
import subprocess
import sys
import tempfile
from pathlib import Path

W, H = 1280, 800
R = random.Random(7)

CSS = """
*{box-sizing:border-box;margin:0}body{width:1280px;height:800px;overflow:hidden;font:15px 'IPAPGothic','Noto Sans CJK JP',sans-serif;
background:var(--b);color:var(--f);display:flex;flex-direction:column}
.r{display:flex;flex-direction:row}.c{display:flex;flex-direction:column}.g{flex:1;min-width:0;min-height:0;overflow:hidden}
.p{padding:12px}.s{gap:10px}.m{align-items:center}.k{justify-content:center}.e{justify-content:space-between}
.a{background:var(--a)}.d{opacity:.65;font-size:13px}.h{font-size:24px;font-weight:bold}.x{font-size:34px;font-weight:bold}
[style*=flex-wrap]{align-content:flex-start}
.o{border:1px solid color-mix(in srgb,var(--f) 22%,transparent)}.u{border-radius:8px}.i{width:30px;height:30px}
"""
LIGHT = ("#fafafa", "#222", "#ececec")
DARK = ("#1d1e22", "#ddd", "#2b2d33")
PAPER = ("#f6f1e4", "#3a3226", "#e9e0cb")
NIGHT = ("#0b0b10", "#eee", "#1a1b24")


def e(text):
    return html.escape(text)


def div(cls, *inner, style=""):
    return f'<div class="{cls}" style="{style}">{"".join(inner)}</div>'


def t(text, cls="", style=""):
    return div(cls, e(text), style=style)


def rows(items, cls="p", style=""):
    return "".join(t(item, cls, style) for item in items)


def icon(shape=None, size=26):
    """A little picture without a word."""
    shape = shape or R.choice("abcdefgh")
    d = {
        "a": "M4 20 L16 8 L20 12 L8 24 Z",
        "b": "M5 5 h14 v14 h-14 z",
        "c": "M12 4 a8 8 0 1 0 .1 0 z",
        "d": "M4 12 h16 M12 4 v16",
        "e": "M5 18 C8 4 16 4 19 18",
        "f": "M4 20 L12 4 L20 20 Z",
        "g": "M4 7 h16 M4 12 h16 M4 17 h16",
        "h": "M6 4 l6 16 l2 -7 l7 -2 z",
        "play": "M7 4 L20 12 L7 20 Z",
        "pause": "M7 4 v16 M16 4 v16",
        "next": "M5 4 L14 12 L5 20 Z M18 4 v16",
        "prev": "M19 4 L10 12 L19 20 Z M6 4 v16",
    }[shape]
    fill = "currentColor" if shape in ("play", "next", "prev") else "none"
    return f'<svg width="{size}" height="{size}" viewBox="0 0 24 24"><path d="{d}" fill="{fill}" stroke="currentColor" stroke-width="2"/></svg>'


def art(kind, w="100%", h="100%"):
    """Something drawn: a place, a face, a cat, or an album cover."""
    hue = R.randrange(360)
    c = lambda l, o=0, s=60: f"hsl({(hue + o) % 360} {s}% {l}%)"
    if kind == "sea":
        waves = "".join(
            f'<path d="M0 {260 + i * 28} Q100 {235 + i * 28 + R.randrange(20)} 200 {260 + i * 28} T400 {260 + i * 28} T600 {260 + i * 28} V400 H0Z" fill="hsl(205 65% {62 - i * 9}%)"/>'
            for i in range(5)
        )
        body = f'<rect width="600" height="400" fill="hsl(200 70% 85%)"/><circle cx="450" cy="90" r="40" fill="#fff2b0"/>{waves}'
    elif kind == "face":
        body = f"""<rect width="600" height="400" fill="#fff"/><path d="M200 400 Q300 290 400 400Z" fill="{c(60)}"/>
<path d="M180 210 Q170 60 300 55 Q430 60 420 210 Q430 300 400 320 L200 320 Q170 290 180 210" fill="{c(35)}"/>
<ellipse cx="300" cy="210" rx="92" ry="105" fill="#fbdcc8"/><path d="M205 190 Q230 90 300 120 Q380 90 397 190 Q340 150 300 160 Q250 150 205 190" fill="{c(35)}"/>
<ellipse cx="262" cy="220" rx="15" ry="22" fill="{c(30, 180)}"/><ellipse cx="340" cy="220" rx="15" ry="22" fill="{c(30, 180)}"/>
<circle cx="267" cy="212" r="5" fill="#fff"/><circle cx="345" cy="212" r="5" fill="#fff"/><path d="M285 268 Q300 280 316 268" stroke="#a55" stroke-width="3" fill="none"/>"""
    elif kind == "rough":
        lines = "".join(
            f'<path d="M{R.randrange(120, 480)} {R.randrange(60, 340)} q{R.randrange(-90, 90)} {R.randrange(-90, 90)} {R.randrange(-130, 130)} {R.randrange(-90, 90)}" stroke="#457" stroke-width="{R.choice((1, 2, 3))}" fill="none" opacity=".7"/>'
            for _ in range(46)
        )
        body = f'<rect width="600" height="400" fill="#fff"/><circle cx="300" cy="170" r="88" stroke="#345" stroke-width="2" fill="none"/>{lines}'
    elif kind == "cat":
        body = f"""<rect width="600" height="400" fill="{c(80)}"/><ellipse cx="300" cy="300" rx="130" ry="100" fill="#e8a25c"/><circle cx="300" cy="180" r="80" fill="#e8a25c"/>
<path d="M232 145 L238 75 L285 108Z M368 145 L362 75 L315 108Z" fill="#c97f3a"/><circle cx="272" cy="175" r="9"/><circle cx="328" cy="175" r="9"/><path d="M292 200 h16 l-8 9z" fill="#a44"/>"""
    elif kind == "city":
        body = f'<rect width="600" height="400" fill="{c(18, 0, 45)}"/>' + "".join(
            f'<rect x="{i * 50}" y="{(y := R.randrange(110, 300))}" width="44" height="{400 - y}" fill="{c(28, 30, 30)}"/>'
            + "".join(
                f'<rect x="{i * 50 + 7 + 16 * (k % 2)}" y="{y + 12 + 22 * (k // 2)}" width="8" height="10" fill="#fd8" opacity="{R.choice((0.2, 1))}"/>'
                for k in range(8)
            )
            for i in range(12)
        )
    else:
        body = f'<rect width="600" height="400" fill="{c(45)}"/>' + "".join(
            f'<circle cx="{R.randrange(600)}" cy="{R.randrange(400)}" r="{R.randrange(30, 130)}" fill="{c(R.randrange(30, 80), R.randrange(120))}" opacity=".6"/>'
            for _ in range(9)
        )
    return f'<svg style="width:{w};height:{h};display:block" viewBox="0 0 600 400" preserveAspectRatio="xMidYMid slice">{body}</svg>'


def swatches(n, size=20):
    return div("r", *(f'<i style="width:{size}px;height:{size}px;background:hsl({i * 360 // n} 70% 55%)"></i>' for i in range(n)), style="flex-wrap:wrap")


def bar(part, height=5, color="#d44"):
    return f'<div style="height:{height}px;background:#8886;width:100%"><div style="height:100%;width:{part}%;background:{color}"></div></div>'


def buttons(*shapes, size=26):
    return div("r s m k", *(icon(s, size) for s in shapes))


S = {}


def screen(which, name, look=LIGHT):
    def add(make):
        S[f"{which}/{name}"] = (look, make)
        return make

    return add


# ---- for trying things out

@screen("tune", "draws-layers", DARK)
def _():
    tools = div("c a p s", *(icon() for _ in range(11)))
    layers = div("c a p s", t("レイヤー", "h"), *(div("r s m", art("sea", "50px", "34px"), t(n)) for n in ("線画", "色塗り", "影", "背景")), t("不透明度 80%"), t("ブラシサイズ 12"), swatches(24), style="width:230px")
    return div("r p s a", *map(t, ("ファイル", "編集", "フィルター", "選択範囲", "表示"))) + div("r g", tools, div("g p", art("sea")), layers)


@screen("tune", "draws-icons")
def _():
    return div("r p s a k", *(icon() for _ in range(14))) + div("r g", div("g", art("face")), div("c a p s", swatches(40, 26), style="width:90px"))


@screen("tune", "writes-office")
def _():
    text = ["地域の図書館をもっと使ってもらうために", "このごろ、駅前の図書館を訪れる人が減っている。理由の一つは、開いている時間が仕事の時間と重なることだ。", "そこで本稿では、夜の開館と、本の受け取り場所を増やすことの二つを考える。", "まず、夜の開館について述べる。"]
    return div("r p s a", *map(t, ("ホーム", "挿入", "ページ レイアウト", "参考資料", "校閲", "表示"))) + div("r p s a", *map(t, ("明朝", "10.5", "太字", "斜体", "下線", "箇条書き"))) + div("g r k a p", div("c", *(t(x, "h" if i == 0 else "", "margin:14px 0;line-height:2;color:#222") for i, x in enumerate(text)), style="width:700px;background:#fff;padding:60px")) + div("r p e a d", t("1/3 ページ"), t("842 文字"))


@screen("tune", "writes-plain", DARK)
def _():
    return div("g p", rows(("雨の朝だった。", "傘を持たずに出た私は、角のパン屋の軒先で足を止めた。", "「入りなよ」と、店の奥から声がした。", "知らない声だった。けれど、なぜか懐かしかった。", "|"), "", "font-size:20px;line-height:2.4;padding-left:160px"))


@screen("tune", "listens-list", DARK)
def _():
    songs = [("夜明けの自転車", "3:42"), ("みずたまり", "4:10"), ("青い電車", "3:05"), ("さかなの夢", "5:21"), ("手紙を出す日", "4:33")]
    return div("r g", div("c a p s", *map(t, ("ライブラリ", "プレイリスト", "お気に入りの曲", "最近再生した曲")), style="width:220px"), div("c g p s", t("朝に聴く", "x"), t("12 曲、48 分", "d"), *(div("r e p o", t(f"{i + 1}　{n}"), t(d)) for i, (n, d) in enumerate(songs)))) + div("c a p s", buttons("prev", "pause", "next"), bar(40))


@screen("tune", "listens-cover", NIGHT)
def _():
    return div("c g m k s", div("", art("cover"), style="width:380px;height:380px"), t("みずたまり", "h"), t("こみち", "d"), div("", bar(62), style="width:380px"), buttons("prev", "pause", "next", size=40))


@screen("tune", "watches-page")
def _():
    more = div("c p s", *(div("r s", art(R.choice(("sea", "cat", "city")), "140px", "80px"), div("c", t(n), t(v, "d"))) for n, v in (("庭の鳥を見る", "3.1万 回視聴"), ("パンを焼く朝", "12万 回視聴"), ("山道を歩く", "8,204 回視聴"), ("夜の港", "1.4万 回視聴"))), style="width:380px")
    return div("r g", div("c g p s", div("g", art("cat")), bar(30), t("ねこが箱に入るまで", "h"), div("r e", t("45万 回視聴・3 日前", "d"), t("チャンネル登録")), t("コメント 1,204 件")), more)


@screen("tune", "watches-full", NIGHT)
def _():
    return div("g", art("city")) + div("c p s", bar(55), div("r e m", buttons("pause", "next"), t("48:10 / 1:52:30")), style="position:absolute;bottom:0;width:100%")


@screen("tune", "plays-field", NIGHT)
def _():
    return f'<div style="position:absolute;inset:0">{art("sea")}</div>' + div("r e p", t("HP 82/120　MP 31", "h"), t("レベル 14", "h"), style="position:relative;color:#123") + div("g") + div("p u", t("たびびと「この先の森には、気をつけなされ。」", "h"), t("▼"), style="position:relative;background:#012c;margin:20px;border:3px solid #fff")


@screen("tune", "plays-blocks", NIGHT)
def _():
    grid = "".join(f'<i style="width:32px;height:32px;border:1px solid #333;background:{"hsl(" + str(R.randrange(6) * 60) + " 70% 50%)" if y > 11 and R.random() < .8 else "#111"}"></i>' for y in range(20) for _ in range(10))
    return div("r g k p s", f'<div style="display:flex;flex-wrap:wrap;width:320px">{grid}</div>', div("c p s", t("SCORE"), t("12,480", "x"), t("LINES 32"), t("NEXT")))


@screen("tune", "looksup-results")
def _():
    hits = [("アサガオの育て方", "種まきは五月ごろ。水はけのよい土を使い、日当たりのよい所に置きます。"), ("アサガオの種はいつまく？", "発芽には二十度以上が必要です。"), ("つるの伸ばし方と支柱", "本葉が八枚になったら、先を摘みます。")]
    return div("r p s m", div("o u p g", t("アサガオ 育て方")), icon("c")) + div("r p s d", *map(t, ("すべて", "画像", "動画", "地図"))) + div("c p s", t("約 1,240,000 件", "d"), *(div("c p", t(a, "h", "color:#24c"), t(b)) for a, b in hits))


@screen("tune", "looksup-article")
def _():
    return div("r g", div("c p s a", *map(t, ("目次", "1 概要", "2 歴史", "3 構造", "4 脚注")), style="width:200px"), div("c g p s", t("灯台", "x"), t("出典: 百科事典", "d"), t("灯台（とうだい）は、岬の先や港に置かれ、夜に光を出して船に場所を知らせる塔である。", "", "line-height:2"), t("歴史", "h"), t("古くは火を焚いて目印とした。十九世紀にレンズが改良され、光が遠くまで届くようになった[1]。", "", "line-height:2"), div("", art("sea"), style="height:260px;width:400px")))


@screen("tune", "makes-code", DARK)
def _():
    code = ["fn main() {", "    let name = read_line();", "    for i in 0..10 {", '        println!("{i}: {name}");', "    }", "}"]
    return div("r g", div("c a p s", *map(t, ("エクスプローラー", "src", "main.rs", "lib.rs", "Cargo.toml")), style="width:220px"), div("g p", *(t(f"{i + 1:>3}  {c}", "", "font:16px monospace;white-space:pre;line-height:1.8") for i, c in enumerate(code)))) + div("c a p", t("ターミナル　問題 0　出力"), t("Compiling hello v0.1.0", "", "font-family:monospace"))


@screen("tune", "makes-solid", DARK)
def _():
    lines = "".join(f'<path d="M{i * 60} 560 L{400 + (i * 60 - 400) * .2} 260" stroke="#666"/>' for i in range(15))
    cube = '<path d="M300 220 L420 180 L540 220 L420 265Z" fill="#aaa"/><path d="M300 220 L420 265 V400 L300 345Z" fill="#777"/><path d="M540 220 L420 265 V400 L540 345Z" fill="#555"/>'
    return div("r g", div("c a p s", *(icon() for _ in range(8))), f'<svg class="g" viewBox="0 0 840 560">{lines}{cube}</svg>', div("c a p s", *map(t, ("オブジェクト", "位置 X 0.0", "位置 Y 1.2", "回転 45°", "マテリアル", "レンダー")), style="width:220px"))


@screen("tune", "unknown-files")
def _():
    return div("r g", div("c a p s", *map(t, ("最近の項目", "書類", "ダウンロード", "デスクトップ")), style="width:200px"), div("c g", *(div("r e p o", t(n), t(d, "d")) for n, d in (("写真 2026", "フォルダ"), ("説明書.pdf", "2.1 MB"), ("地図.png", "840 KB"), ("古いもの", "フォルダ"), ("名簿.csv", "12 KB")))))


@screen("tune", "unknown-settings")
def _():
    return div("r g", div("c a p s", *map(t, ("一般", "表示", "通知", "サウンド", "バッテリー")), style="width:220px"), div("c g p s", t("表示", "x"), *(div("r e p o u", t(a), t(b)) for a, b in (("明るさ", "70%"), ("文字の大きさ", "標準"), ("夜間モード", "オフ"), ("外観", "自動")))))


# ---- for the comparison

@screen("holdout", "draws-studio")
def _():
    brushes = div("c p s a", t("サブツール"), *map(t, ("Gペン", "丸ペン", "水彩", "エアブラシ", "消しゴム")), t("ツールプロパティ"), t("線の太さ 8.0"), t("手ブレ補正 15"), style="width:170px")
    return div("r p s a d", *map(t, ("ファイル", "編集", "ページ管理", "レイヤー", "選択範囲", "ウィンドウ"))) + div("r g", brushes, div("g a p", art("face")), div("c p s a", swatches(36), t("レイヤー 3"), t("乗算 45%"), t("下描き"), t("用紙"), style="width:180px"))


@screen("holdout", "draws-canvas-only")
def _():
    return f'<div style="position:absolute;inset:0">{art("rough")}</div>' + div("c u p s", *(f'<i style="width:30px;height:30px;border-radius:50%;background:{c}"></i>' for c in ("#222", "#d55", "#48c", "#5a5", "#eb4")), style="position:absolute;left:16px;top:200px;background:#eee")


@screen("holdout", "draws-pixels", DARK)
def _():
    cell = lambda x, y: "#e8a25c" if (x - 8) ** 2 + (y - 9) ** 2 < 30 else ("#48a" if y > 13 else "#cde")
    grid = "".join(f'<i style="width:36px;height:36px;border:1px solid #0002;background:{cell(x, y)}"></i>' for y in range(16) for x in range(16))
    return div("r g s p k", div("c s", *(icon() for _ in range(7))), f'<div style="display:flex;flex-wrap:wrap;width:576px">{grid}</div>', div("c s", swatches(16, 34), t("16 × 16"), t("フレーム 1"), style="width:140px"))


@screen("holdout", "draws-sketch-paper", PAPER)
def _():
    return div("r g", div("g p", art("cat")), div("c p s a k", *(icon("a", 44) for _ in range(5)))) + div("r p k", swatches(18, 40))


@screen("holdout", "draws-comic")
def _():
    panel = lambda k, w: div("o", art(k), style=f"width:{w}px;height:300px;border:3px solid #111")
    return div("r p a s d", *map(t, ("コマ割り", "フキダシ", "トーン", "集中線", "定規"))) + div("r g", div("c g m k s a", div("r s", panel("face", 260), panel("rough", 300)), div("r s", panel("city", 380), panel("face", 180))), div("c p s a", t("ペン先"), t("2.5 px"), swatches(12), style="width:120px"))


@screen("holdout", "writes-tategaki", PAPER)
def _():
    text = "　坂の上の家には、もう誰も住んでいない。それなのに、夕方になると窓に明かりがつくのだという。わたしは弟の手を引いて、その坂をのぼった。石段は濡れていて、靴の底がきゅっと鳴った。"
    return f'<div class="g" style="writing-mode:vertical-rl;padding:70px;font-size:22px;line-height:2.2;margin-left:auto">{text}</div>' + div("r e p d", t("第二章"), t("原稿用紙 14 枚"))


@screen("holdout", "writes-markdown", DARK)
def _():
    left = ["# 夏の旅の記録", "", "## 一日目", "- 朝六時の電車に乗る", "- 海の見える駅で降りた", "", "風が強くて、帽子が飛んだ。"]
    return div("r g", div("g p o", *(t(x or " ", "", "font:16px monospace;line-height:2") for x in left)), div("g p o", t("夏の旅の記録", "x"), t("一日目", "h", "margin:16px 0"), t("・朝六時の電車に乗る"), t("・海の見える駅で降りた"), t("風が強くて、帽子が飛んだ。", "", "margin-top:16px"))) + div("r e p a d", t("下書き"), t("126 字"))


@screen("holdout", "writes-blog")
def _():
    return div("r e p o m", t("記事を書く"), div("r s", t("下書き保存", "o u p"), t("公開に進む", "o u p"))) + div("c g m", div("c p s", t("はじめての味噌づくり", "x"), t("大豆を一晩水につけるところから始めます。思ったより時間がかかりました。", "", "line-height:2"), t("次の日、鍋いっぱいの豆をゆでます。部屋中が甘いにおいになって、", "", "line-height:2"), t("＋ 見出し　画像　リンク", "d"), style="width:720px;padding-top:50px"))


@screen("holdout", "writes-report")
def _():
    note = div("c p s a", t("コメント"), div("o u p", t("ここは言い切らないほうがよさそうです。")), div("o u p", t("図の番号を直す")), style="width:260px")
    return div("r p s a d", *map(t, ("書式", "段落", "表の挿入", "脚注", "変更履歴", "文字数カウント"))) + div("r g a", div("c g", t("3.2 調査の方法", "h"), t("参加者は大学生二十四名であった。はじめに同意を得たうえで、三つの課題に取り組んでもらった。", "", "line-height:2.2;margin-top:12px"), t("課題の順番は、人によって入れ替えた。表 2 に、その割り当てを示す。", "", "line-height:2.2"), style="background:#fff;margin:20px 120px;padding:60px"), note)


@screen("holdout", "writes-notes")
def _():
    return div("r g", div("c a p s", *map(t, ("すべてのメモ", "日記", "考えごと", "読んだ本")), style="width:180px"), div("c o p s", *(div("c", t(a), t(b, "d")) for a, b in (("十二月三十日", "きょうは寒かった"), ("十二月二十九日", "大掃除のつづき"))), style="width:220px"), div("c g p s", t("十二月三十日", "h"), t("きょうは寒かった。昼すぎに少しだけ雪が降って、すぐにやんだ。", "", "line-height:2"), t("夕飯は鍋にした。白菜が甘かった。", "", "line-height:2")))


@screen("holdout", "listens-album")
def _():
    grid = div("r s", *(div("c", div("", art("cover"), style="width:180px;height:180px"), t(n), t(a, "d")) for n, a in (("雨の標本", "みどり町"), ("帰り道", "オトノハ"), ("惑星の庭", "三日月"), ("波の音", "こみち"), ("冬の窓", "ひなた"), ("星くず", "あかり"))), style="flex-wrap:wrap")
    return div("c g p s", t("あなたへのおすすめのアルバム", "h"), grid) + div("r e p a m", div("r s m", div("", art("cover"), style="width:50px;height:50px"), t("帰り道 ― オトノハ")), buttons("prev", "pause", "next"), t("1:12 / 4:05"))


@screen("holdout", "listens-lyrics", NIGHT)
def _():
    lines = ["きみの声が 遠くなる", "改札の向こうで 手をふった", "またねと言えずに", "夏だけが 走っていく", "ラララ"]
    return div("c g m k s", *(t(x, "x" if i == 2 else "h", f"opacity:{1 if i == 2 else .4};margin:12px") for i, x in enumerate(lines))) + div("c p s", bar(48, color="#6cf"), buttons("prev", "pause", "next"))


@screen("holdout", "listens-wave", DARK)
def _():
    wave = "".join(f'<i style="width:6px;height:{R.randrange(20, 260)}px;background:{"#f83" if i < 60 else "#777"};margin:1px"></i>' for i in range(140))
    return div("c g k m", div("r m", wave), style="") + div("r p k m s", buttons("prev", "pause", "next", size=46))


@screen("holdout", "listens-radio")
def _():
    return div("r g", div("", art("cover"), style="width:440px"), div("c g p s", t("深夜の長電話ラジオ", "x"), t("第 84 回　こわくない話", "h"), t("配信日 12 月 28 日・52 分", "d"), bar(20, 8), buttons("prev", "pause", "next", size=40), t("再生速度 1.2 倍　スリープタイマー"), t("前の回", "h"), *map(t, ("第 83 回　冬のにおい", "第 82 回　忘れもの"))))


@screen("holdout", "listens-small", LIGHT)
def _():
    return div("r g m k", div("r o u p s m", div("", art("cover"), style="width:150px;height:150px"), div("c s", t("波の音", "h"), t("こみち", "d"), buttons("prev", "pause", "next"), bar(70)), style="width:460px"))


@screen("holdout", "watches-subtitle", NIGHT)
def _():
    return f'<div style="position:absolute;inset:0">{art("face")}</div>' + div("g") + t("もう一度だけ、あの海へ行こう。", "x", "position:relative;text-align:center;color:#fff;text-shadow:0 0 6px #000,0 0 6px #000;padding:40px")


@screen("holdout", "watches-live", DARK)
def _():
    chat = div("c p s a", t("ライブチャット", "h"), *map(t, ("きのこ: こんばんは！", "もち: 音ちょうどいいです", "そら: かわいい", "ゆず: 888888", "まめ: 初見です")), style="width:300px")
    return div("r g", div("c g", div("g", art("city")), div("c p", t("夜景を見ながら雑談します", "h"), t("1,482 人が視聴中・配信開始から 42 分", "d"))), chat)


@screen("holdout", "watches-series", NIGHT)
def _():
    eps = div("r s", *(div("c", art(k, "220px", "124px"), t(f"第 {i + 3} 話　{n}"), t("24 分", "d")) for i, (k, n) in enumerate((("sea", "海のはじまり"), ("city", "眠らない町"), ("cat", "ふたりの家"), ("face", "さよなら")))))
    return div("g", art("sea")) + div("c p s", buttons("pause", "next"), bar(12), t("エピソード", "h"), eps)


@screen("holdout", "watches-short", NIGHT)
def _():
    return div("r g k m s", div("u", art("cat"), style="width:430px;height:760px;overflow:hidden"), div("c s", icon("c", 44), t("2.4万"), icon("e", 44), t("318"), icon("h", 44)))


@screen("holdout", "watches-lecture")
def _():
    slide = div("c p", t("第 4 回　光の屈折", "x"), t("・空気から水へ入ると曲がる"), t("・角度と速さの関係"), style="background:#fff;height:100%;padding:60px;line-height:3")
    return div("r g", div("c g", div("g o", slide), div("r p s m", buttons("pause"), bar(35), t("12:08 / 34:50")), t("倍速 1.5　字幕 オン　画質 720p", "p d")), div("c p s a", t("講義の一覧"), *map(t, ("第 1 回　光とは", "第 2 回　影", "第 3 回　反射", "第 4 回　光の屈折")), style="width:240px"))


@screen("holdout", "plays-command", NIGHT)
def _():
    return div("r g k m a", art("cat", "300px", "240px")) + div("r p s", div("c o p s", *map(t, ("たたかう", "まほう", "どうぐ", "にげる")), style="width:220px;font-size:22px;border-width:3px"), div("c g o p s", t("おおねこが あらわれた！"), t("ユウ　HP 64　MP 12"), t("リコ　HP 48　MP 30"), style="font-size:22px;border-width:3px"))


@screen("holdout", "plays-race", NIGHT)
def _():
    road = '<svg style="position:absolute;inset:0" width="1280" height="800"><rect width="1280" height="400" fill="#8cd"/><rect y="400" width="1280" height="400" fill="#4a7"/><path d="M600 400 L680 400 L1180 800 L100 800Z" fill="#555"/><path d="M636 420 h8 l20 90 h-44z M624 560 h32 l40 200 h-112z" fill="#fff"/><path d="M540 700 q100 -90 200 0 v60 h-200z" fill="#d33"/><circle cx="1130" cy="680" r="80" fill="#0008" stroke="#fff" stroke-width="4"/><path d="M1130 680 L1185 640" stroke="#f55" stroke-width="6"/></svg>'
    return road + div("r e p", t("3rd", "x"), t("2/3", "x"), t("1:24.08", "x"), style="position:relative;color:#fff")


@screen("holdout", "plays-shogi", PAPER)
def _():
    put = {(0, i): p for i, p in enumerate("香桂銀金王金銀桂香")} | {(8, i): p for i, p in enumerate("香桂銀金玉金銀桂香")} | {(2, i): "歩" for i in range(9)} | {(6, i): "歩" for i in range(9)} | {(1, 1): "飛", (1, 7): "角", (7, 1): "角", (7, 7): "飛"}
    grid = "".join(f'<i style="width:66px;height:72px;border:1px solid #543;font:normal 34px IPAPGothic;text-align:center;line-height:70px">{put.get((y, x), "")}</i>' for y in range(9) for x in range(9))
    return div("r g k p s", f'<div style="display:flex;flex-wrap:wrap;width:594px;background:#e5b96a">{grid}</div>', div("c p s", t("先手の番", "h"), t("残り 08:42"), t("△３四歩"), t("▲７六歩"), t("投了")))


@screen("holdout", "plays-blockworld", NIGHT)
def _():
    top = [5, 5, 4, 4, 3, 4, 5, 6, 6, 5, 4, 5, 5, 6, 7, 6]
    blocks = "".join(f'<rect x="{x * 80}" y="{y * 80}" width="80" height="80" fill="{"#5a3" if y == top[x] else "#864" if y < 8 else "#777"}" stroke="#0003"/>' for x in range(16) for y in range(top[x], 10))
    slots = div("r", *(div("o k r m", icon(), style="width:58px;height:58px;background:#0006;border:3px solid #aaa") for _ in range(9)))
    return f'<svg style="position:absolute;inset:0" width="1280" height="800"><rect width="1280" height="800" fill="#9ce"/>{blocks}</svg>' + div("g") + div("c m p s", t("♥♥♥♥♥♥♥♡♡♡", "h", "color:#d22"), slots, style="position:relative")


@screen("holdout", "plays-cards", DARK)
def _():
    card = lambda n, k, v: div("c u p s", t(n), art(k, "130px", "90px"), t(v, "h"), style="background:#eee;color:#222;width:156px;border:4px solid #b93")
    return div("r e p", t("あいて　ライフ 18", "h"), t("のこり山札 23")) + div("r g k m s", card("灯台もり", "sea", "3 / 4"), card("夜の猫", "cat", "2 / 1")) + div("r k s p a", *(card(*c) for c in (("いかずち", "city", "4"), ("子どもの竜", "cover", "5 / 5"), ("薬草", "sea", "＋3")))) + div("r e p", t("ターン終了", "o u p"), t("マナ 5/7"))


@screen("holdout", "looksup-dictionary", PAPER)
def _():
    return div("r p s", div("o u p g", t("たたずむ"))) + div("c p s", t("たたず・む【佇む】", "x"), t("［動マ五］"), t("１　しばらくその場所に立ったままでいる。「門の前に―・む」", "", "line-height:2.2"), t("２　そのあたりをうろつく。", "", "line-height:2.2"), t("類語　立ちつくす・立ちどまる"), t("関連する言葉　たたずまい　たちすくむ", "d"))


@screen("holdout", "looksup-answers")
def _():
    return div("c p s", t("質問", "d"), t("ホットケーキがふくらみません。何がいけないのでしょうか？", "h"), t("回答 3 件・閲覧 2,140", "d"), div("o u p", t("ベストアンサー", "h", "color:#c60"), t("生地を混ぜすぎているのかもしれません。粉っぽさが少し残るくらいで止めてみてください。", "", "line-height:2")), div("o u p", t("火が強すぎると、中がふくらむ前に表面が固まります。", "", "line-height:2")), t("この質問に関連する質問", "h"), t("ベーキングパウダーと重曹の違いは？", "", "color:#24c"))


@screen("holdout", "looksup-manual")
def _():
    return div("r g", div("c a p s", *map(t, ("入門", "文字列の操作", "一覧の操作", "ファイルの読み書き", "エラー処理")), style="width:220px"), div("c g p s", t("split 関数", "x"), t("文字列を区切り文字で分け、一覧にして返します。", "", "line-height:2"), t("引数", "h"), t("sep ― 区切る文字。省くと空白で分けます。"), t("例", "h"), t('"a,b,c".split(",")  →  ["a", "b", "c"]', "a p", "font-family:monospace"), t("注意　バージョン 3 から動作が変わりました。")))


@screen("holdout", "looksup-compare")
def _():
    row = lambda *c, head=False: div("r", *(t(x, "p o g", "font-weight:bold" if head else "") for x in c))
    return div("c p s", t("炊飯器の選び方と比較（2026 年版）", "x"), t("この記事では、三合炊きの四つの方式を、味・手入れ・電気の使い方で比べます。"), row("方式", "味", "手入れ", "電気", head=True), row("マイコン", "ふつう", "楽", "少ない"), row("IH", "よい", "ふつう", "多い"), row("圧力 IH", "とてもよい", "手間", "多い"), t("まとめ", "h"), t("少ない量を炊くことが多いなら、方式よりも釜の厚さを見ましょう。"))


@screen("holdout", "looksup-images")
def _():
    return div("r p s m", div("o u p g", t("灯台 構造")), icon("c")) + div("r p s d", *map(t, ("すべて", "画像", "ニュース", "ツール"))) + div("r p s", *(div("c", art(R.choice(("sea", "city", "cover")), "230px", "170px"), t(n, "d")) for n in ("灯台の断面図", "岬の灯台", "レンズのしくみ", "白い塔", "港のあかり", "昔の灯台", "灯台の中", "海図")), style="flex-wrap:wrap")


@screen("holdout", "makes-music", DARK)
def _():
    track = lambda n, c: div("r m", t(n, "a p", "width:150px"), div("g r s p", *(f'<i style="width:{R.randrange(60, 260)}px;height:44px;background:{c};border-radius:4px"></i>' for _ in range(4))))
    return div("r p s a m", buttons("prev", "play"), t("120 BPM"), t("4/4"), t("1.1.1")) + div("c g", *(track(n, c) for n, c in (("ドラム", "#c84"), ("ベース", "#4a8"), ("ピアノ", "#48c"), ("うた", "#c5a"), ("ストリングス", "#aa4")))) + div("r p s a", *map(t, ("ミキサー", "ピアノロール", "エフェクト")))


@screen("holdout", "makes-movie", DARK)
def _():
    clips = lambda *w: div("r", *(div("", art(R.choice(("sea", "cat", "city"))), style=f"width:{x}px;height:60px;border:2px solid #fc3") for x in w))
    return div("r g", div("c a p s", t("素材"), art("sea", "150px", "90px"), art("city", "150px", "90px"), style="width:190px"), div("g p", art("cat")), div("c a p s", *map(t, ("切り替え効果", "字幕を追加", "色の補正", "速度 100%")), style="width:170px")) + div("c p s a", t("00:00　　　　00:10　　　　00:20　　　　00:30", "d"), clips(300, 220, 380), clips(140, 90), t("書き出し"))


@screen("holdout", "makes-blocks")
def _():
    b = lambda x, c, i=0: t(x, "u p", f"background:{c};color:#fff;width:fit-content;margin-left:{i}px")
    return div("r g", div("c a p s", *map(t, ("うごき", "みため", "音", "イベント", "制御", "変数")), style="width:110px"), div("c g p", b("はたが押されたとき", "#c90"), b("ずっと", "#d70"), b("10 歩動かす", "#47c", 24), b("もし端に着いたら、跳ね返る", "#47c", 24), b("次の見た目にする", "#96c", 24)), div("c o", art("cat", "440px", "330px"), t("スプライト　ネコ", "p")))


@screen("holdout", "makes-web", DARK)
def _():
    code = ["export function Card({ title }) {", "  const [open, setOpen] = useState(false);", "  return (", '    <section className="card">', "      <h2>{title}</h2>", "    </section>", "  );", "}"]
    return div("r g", div("g p", *(t(c, "", f"font:16px monospace;white-space:pre;line-height:1.9;color:{R.choice(('#9cf', '#ddd', '#fc9'))}") for c in code)), div("g", div("o u p", t("プレビュー", "h"), t("カードの見本"), style="background:#fff;color:#222;margin:40px"))) + t("✔ 14 tests passed", "p a", "font-family:monospace")


@screen("holdout", "makes-room", LIGHT)
def _():
    plan = '<svg class="g" viewBox="0 0 700 560"><g fill="none" stroke="#345" stroke-width="6"><path d="M80 80 H620 V480 H80Z M330 80 V260 H80 M330 340 V480"/></g><g fill="#cde" stroke="#789"><rect x="100" y="100" width="120" height="80"/><rect x="420" y="330" width="150" height="100"/><circle cx="480" cy="180" r="50"/></g><text x="130" y="240" font-size="16">3,640</text><text x="440" y="75" font-size="16">2,730</text></svg>'
    return div("r p s a", *(icon() for _ in range(9)), t("スナップ オン"), t("縮尺 1:50")) + div("r g", plan, div("c p s a", *map(t, ("部品", "壁", "窓", "ドア", "家具", "寸法線")), style="width:150px"))


@screen("holdout", "unknown-calendar")
def _():
    days = "".join(f'<div class="o p" style="width:182px;height:108px">{i if 0 < i < 32 else ""}{"<br>歯みがき粉を買う" if i == 9 else "<br>14:00 集まり" if i in (15, 22) else ""}</div>' for i in range(-3, 32))
    return div("r e p", t("2027 年 1 月", "h"), t("日　週　月")) + f'<div class="g" style="display:flex;flex-wrap:wrap">{days}</div>'


@screen("holdout", "unknown-sheet")
def _():
    cells = div("c g", *(div("r", *(t(str(R.randrange(10, 900)) if x and y else ("" if not x and not y else chr(64 + x) if not y else str(y)), "o p", "width:140px;text-align:right") for x in range(9))) for y in range(16)))
    return div("r p s a d", *map(t, ("挿入", "数式", "データ", "並べ替え", "グラフ"))) + t("fx　=SUM(B2:B14)", "p o") + cells


@screen("holdout", "unknown-cart")
def _():
    return div("c p s", t("カート", "x"), *(div("r o u p s m", art(k, "120px", "80px"), div("c g", t(n, "h"), t("在庫あり", "d")), t("数量 1")) for k, n in (("cover", "毛糸の帽子"), ("sea", "水筒"), ("cat", "猫の置物"))), div("r e p a", t("小計（3 点）"), t("レジに進む", "o u p")))


@screen("holdout", "unknown-transit")
def _():
    return div("r g", div("c p s a", t("経路", "h"), t("出発　中央駅"), t("到着　港町"), t("電車　34 分　乗り換え 1 回", "o u p"), t("バス　52 分", "o u p"), t("徒歩　2 時間 10 分", "o u p"), style="width:320px"), '<svg class="g" viewBox="0 0 900 800"><rect width="900" height="800" fill="#e8ead8"/><path d="M0 600 Q400 500 900 700 V800 H0Z" fill="#a9cfe8"/><g stroke="#fff" stroke-width="14" fill="none"><path d="M0 200 H900 M300 0 V560 M620 0 V600 M0 420 H900"/></g><path d="M200 200 H300 V420 H620 V560" stroke="#36f" stroke-width="8" fill="none"/></svg>')


@screen("holdout", "unknown-start", NIGHT)
def _():
    return f'<div style="position:absolute;inset:0">{art("sea")}</div>' + div("c g m k", t("10:24", "", "font-size:90px;color:#fff"), t("1 月 3 日 日曜日", "h", "color:#fff"), div("r s p", *(div("u a r k m", icon(), style="width:64px;height:64px") for _ in range(8))), style="position:relative")


def text_of(page):
    import re

    page = re.sub(r"<style.*?</style>|<title.*?</title>", "", page, flags=re.S)
    return "\n".join(x.strip() for x in html.unescape(re.sub(r"<[^>]+>", "\n", page)).splitlines() if x.strip())


def main(out):
    from rapidocr import RapidOCR

    read = RapidOCR()
    with tempfile.TemporaryDirectory() as tmp:
        for name, ((back, front, soft), make) in S.items():
            R.seed(name)
            page = f'<!doctype html><meta charset="utf-8"><title>x</title><style>{CSS}:root{{--b:{back};--f:{front};--a:{soft}}}</style><body>{make()}</body>'
            file, png = Path(tmp, "page.html"), Path(out, f"{name}.png").absolute()
            png.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(page)
            subprocess.run(["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={tmp}/p", f"--window-size={W},{H}", f"--screenshot={png}", file.as_uri()], check=True, capture_output=True)
            png.with_suffix(".txt").write_text(text_of(page))
            found = read(str(png))
            png.with_suffix(".ocr.txt").write_text("\n".join(found.txts or ()))


if __name__ == "__main__":
    main(sys.argv[1])
