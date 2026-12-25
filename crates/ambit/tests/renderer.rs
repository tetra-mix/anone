#![cfg(ambit)]

use ambit::{DEV_CATALOG, Error, Reaction, Rect, Renderer, Surface};
use std::{path::Path, time::Duration};

const SIDE: usize = 200;
const LEFT: Rect = Rect { x: 0, y: 0, width: 100, height: 100 };
const RIGHT: Rect = Rect { x: 100, y: 100, width: 100, height: 100 };

fn renderer() -> Renderer {
    Renderer::new(Surface::offscreen(SIDE as i32, SIDE as i32).unwrap(), Path::new(DEV_CATALOG)).unwrap()
}

/// How many pixels are not empty in a part of the picture.
fn covered(picture: &[u8], part: Rect) -> usize {
    let inside = |i: usize| {
        let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
        (part.x..part.x + part.width).contains(&x) && (part.y..part.y + part.height).contains(&y)
    };
    picture.chunks(4).enumerate().filter(|(i, pixel)| inside(*i) && pixel[3] > 0).count()
}

#[test]
fn draws_who_is_there() {
    let mut stage = renderer();
    let still = Duration::ZERO;

    stage.load(1, "soft-boy").unwrap();
    stage.load(2, "soft-boy").unwrap();
    stage.frame(&[(1, LEFT), (2, RIGHT)], still).unwrap();
    let both = stage.read().unwrap();
    assert!(covered(&both, LEFT) > 1000 && covered(&both, RIGHT) > 1000);

    stage.unload(2);
    stage.frame(&[(1, LEFT)], still).unwrap();
    let alone = stage.read().unwrap();
    assert!(covered(&alone, LEFT) > 1000);
    assert_eq!(covered(&alone, RIGHT), 0);
    assert!(matches!(stage.frame(&[(2, RIGHT)], still), Err(Error::Refused(_))));

    // The same number again, as when another guest comes.
    stage.load(1, "test-round").unwrap();
    stage.frame(&[(1, LEFT)], still).unwrap();
    assert_ne!(stage.read().unwrap(), alone);

    // It has no eyes to close.
    assert!(matches!(stage.react(1, Reaction::Notice, 1.0), Err(Error::Unsupported(_))));
    stage.react(1, Reaction::Relax, 1.0).unwrap();
    assert!(matches!(stage.react(1, Reaction::Relax, 1.1), Err(Error::Refused(_))));

    stage.equip(1, "glasses").unwrap();
    stage.take_off(1, "eyewear").unwrap();
    stage.set_activity(1, "Thinking").unwrap();
    stage.play(1, "Peek").unwrap();
    let Err(Error::Refused(why)) = stage.play(1, "Fly") else { panic!("there is no such motion") };
    assert!(!why.is_empty());

    // More than Ambit can do is only as much as it can.
    stage.face(1, -54.0, 20.0).unwrap();
    stage.bend(1, 60.0, 2.0).unwrap();
    stage.frame(&[(1, LEFT)], still).unwrap();

    stage.frame(&[], still).unwrap();
    assert!(stage.read().unwrap().iter().all(|&byte| byte == 0));
}
