//! Makes what the page of all parts of the UI (apps/desktop/gallery) cannot draw itself: what is on the desktop, and what there
//! is to wear. Run it when that changes: `cargo run -p anone-stage --features ambit --example gallery`

#[allow(dead_code)]
#[path = "../../../apps/desktop/src-tauri/src/wardrobe.rs"]
mod wardrobe;

use ambit::{DEV_CATALOG, Rect, Renderer, Surface};
use anone_core::{
    Actor, Cushion, Notice, Place, Scene,
    types::{CHARACTER, Pin},
};
use anone_stage::{Words, drawing};
use resvg::tiny_skia::{IntSize, Pixmap};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};
use uuid::Uuid;

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/desktop/gallery/made");
/// A mascot is drawn in a square of 166.
const SIDE: i32 = 332;
/// How far they turn when they talk to each other, as in director.rs.
const TALK: f64 = 32.0;

fn main() {
    fs::create_dir_all(FOLDER).unwrap();
    let write = |name: &str, content: String| fs::write(format!("{FOLDER}/{name}"), content + "\n").unwrap();
    write("desktop.json", serde_json::to_string_pretty(&drawings()).unwrap());
    let wardrobe = wardrobe::Wardrobe::read(Path::new(DEV_CATALOG)).unwrap();
    write("wardrobe.json", serde_json::to_string_pretty(&wardrobe).unwrap());
    heads();
}

fn drawings() -> BTreeMap<&'static str, String> {
    let actor = |place, name: &str| Actor {
        mascot_id: Uuid::nil(),
        place,
        name: name.into(),
        look: None,
        nature: Default::default(),
        owner_name: None,
        leaves_at: None,
        pin: None,
        thinking: false,
        asleep: false,
        says: None,
        cue: None,
    };
    let own = || actor(Place::Own, "ポポ");
    let guest = || Actor { owner_name: Some("アキ".into()), ..actor(Place::Guest, "ミモ") };
    let with = |actors| Scene { actors, ..Scene::default() };
    let words = |place, text: &str| Words { place, text: text.into(), to_person: false };
    let draw = |scene: &Scene, words: Option<Words>| drawing(scene, words.as_ref(), 0);
    let both = with(vec![own(), guest()]);
    let away = |until| Scene { cushion: Some(Cushion { host_name: "アキ".into(), until }), ..Scene::default() };
    let notice = |notice| Scene { notice: Some(notice), ..with(vec![own()]) };
    BTreeMap::from([
        ("own", draw(&with(vec![own()]), None)),
        ("pin", draw(&with(vec![Actor { pin: Some(Pin::Star), ..own() }]), None)),
        ("own-says", draw(&both, Some(words(Place::Own, "見て、もらった！")))),
        ("guest-says", draw(&both, Some(words(Place::Guest, "いいなあ")))),
        (
            "long",
            draw(
                &with(vec![own()]),
                Some(words(
                    Place::Own,
                    "紙飛行機、窓から飛ばしたら\n思ったより遠くまで行ったよ。\nこんど一緒にやろう。",
                )),
            ),
        ),
        (
            "wants-to-come",
            draw(&notice(Notice::WantsToCome { owner_name: "アキ".into(), mascot_name: "ミモ".into() }), None),
        ),
        ("invited", draw(&notice(Notice::Invited { host_name: "アキ".into() }), None)),
        ("moving", draw(&away(None), None)),
        ("away", draw(&away(Some(24 * 60_000)), None)),
    ])
}

fn heads() {
    let mut renderer = Renderer::new(Surface::offscreen(SIDE, SIDE).unwrap(), Path::new(DEV_CATALOG)).unwrap();
    for (name, yaw) in [("front", 0.0), ("to-right", TALK), ("to-left", -TALK)] {
        renderer.load(1, CHARACTER).unwrap();
        renderer.face(1, yaw, 0.0).unwrap();
        // It takes a moment to turn.
        for _ in 0..60 {
            renderer.frame(&[(1, Rect { x: 0, y: 0, width: SIDE, height: SIDE })], Duration::from_millis(33)).unwrap();
        }
        let size = IntSize::from_wh(SIDE as u32, SIDE as u32).unwrap();
        let picture = Pixmap::from_vec(renderer.read().unwrap(), size).unwrap();
        picture.save_png(format!("{FOLDER}/{name}.png")).unwrap();
    }
}
