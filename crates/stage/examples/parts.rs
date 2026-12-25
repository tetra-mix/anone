//! Makes the pictures of the parts and accessories for the window where the person dresses the mascot, and of those that a new one can start
//! from (apps/desktop/src/candidates.json). Run it when Ambit has new parts, or when those change:
//! `cargo run -p anone-stage --features ambit --example parts`

use ambit::{DEV_CATALOG, Rect, Renderer, Surface};
use anone_core::types::{Accessory, CHARACTER, Look};
use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use serde_json::Value;
use std::{fs, path::Path, time::Duration};

const DRAWN: i32 = 480;
const SIDE: u32 = 144;
const DESKTOP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/desktop");

#[derive(serde::Deserialize)]
struct Candidate {
    id: String,
    look: Look,
}

fn main() {
    let read = |file: &Path| -> Value { serde_json::from_slice(&fs::read(file).unwrap()).unwrap() };
    let catalog = Path::new(DEV_CATALOG);
    let mut renderer = Renderer::new(Surface::offscreen(DRAWN, DRAWN).unwrap(), catalog).unwrap();
    // The square of the picture to keep: its middle and how wide it is.
    let mut save = |look: &Look, (x, y, wide): (f32, f32, f32), file: String| {
        renderer.load(1, CHARACTER).unwrap();
        renderer.dress(1, &look.preset()).unwrap();
        renderer.frame(&[(1, Rect { x: 0, y: 0, width: DRAWN, height: DRAWN })], Duration::ZERO).unwrap();
        let size = IntSize::from_wh(DRAWN as u32, DRAWN as u32).unwrap();
        let drawn = Pixmap::from_vec(renderer.read().unwrap(), size).unwrap();
        let scale = SIDE as f32 / wide;
        let mut picture = Pixmap::new(SIDE, SIDE).unwrap();
        let place = Transform::from_translate(wide / 2.0 - x, wide / 2.0 - y).post_scale(scale, scale);
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        picture.draw_pixmap(0, 0, drawn.as_ref(), &paint, place, None);
        picture.save_png(file).unwrap();
    };
    let folder = |name: &str| {
        let folder = format!("{DESKTOP}/public/{name}");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    };

    let candidates = fs::read(format!("{DESKTOP}/src/candidates.json")).unwrap();
    let to = folder("candidates");
    for Candidate { id, look } in serde_json::from_slice::<Vec<Candidate>>(&candidates).unwrap() {
        save(&look, (240.0, 240.0, 440.0), format!("{to}/{id}.png"));
    }
    let to = folder("parts");

    for file in read(catalog)["parts"].as_object().unwrap().values() {
        let part = read(&catalog.with_file_name(file.as_str().unwrap()));
        let (id, slot) = (part["id"].as_str().unwrap(), part["slot"].as_str().unwrap());
        // A part of the face is alone there, except for the eyes. Hair is on a whole head.
        let mut parts = Vec::new();
        if slot != "hair" {
            parts.extend(["brows", "nose", "mouth", "cheeks"].map(|other| (other.to_owned(), None)));
        }
        parts.push((slot.to_owned(), Some(id.to_owned())));
        let look = Look {
            version: 2,
            character_id: CHARACTER.into(),
            parts: parts.into_iter().collect(),
            morphs: Default::default(),
            materials: Default::default(),
            accessories: Default::default(),
        };
        let square = if slot == "hair" { (240.0, 240.0, 400.0) } else { (240.0, 300.0, 230.0) };
        save(&look, square, format!("{to}/{id}.png"));
    }

    let wear: Value = read(Path::new(&format!("{DESKTOP}/src-tauri/wear.json")));
    for slot in wear["slots"].as_array().unwrap() {
        let name = slot["id"].as_str().unwrap();
        for asset in slot["assets"].as_array().unwrap() {
            let id = asset.as_str().unwrap();
            let look = Look {
                version: 2,
                character_id: CHARACTER.into(),
                parts: [("cheeks".to_owned(), None)].into(),
                morphs: Default::default(),
                materials: Default::default(),
                accessories: [(name.to_owned(), Accessory { asset: id.into(), materials: Default::default() })].into(),
            };
            let square = match name {
                "headwear" => (240.0, 200.0, 400.0),
                "eyewear" => (240.0, 285.0, 260.0),
                _ => (240.0, 330.0, 300.0),
            };
            save(&look, square, format!("{to}/{id}.png"));
        }
    }
}
