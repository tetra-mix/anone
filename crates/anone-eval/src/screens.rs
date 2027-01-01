//! What is seen on screens, with the very code that the app uses. The pictures come from `screens/motifs.py`, where the first word of a
//! name is what is to be seen. For those of `screens/screens.py` it only says what it has seen, and a person has to look.

use anone_sense::{Clip, Judge, Picture};
use std::{fs::File, io::BufReader, path::Path, time::Instant};

fn picture(file: &Path) -> Option<Picture> {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(file).ok()?));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    Picture::new(info.width as usize, info.height as usize, info.line_size, &pixels, [0, 1, 2])
}

pub fn run(model: &Path, folder: &Path) {
    const DOINGS: [&str; 8] = ["draws", "writes", "listens", "watches", "plays", "looksup", "makes", "unknown"];
    let began = Instant::now();
    let mut clip = Clip::new(model.into());
    assert!(clip.ready(), "the model does not open");
    println!("ready after {} ms", began.elapsed().as_millis());
    let mut files: Vec<_> =
        std::fs::read_dir(folder).expect("there is a directory").flatten().map(|e| e.path()).collect();
    files.retain(|file| file.extension().is_some_and(|ending| ending == "png"));
    files.sort();
    let (mut right, mut wrong, mut silent, mut times) = (0, 0, 0, vec![]);
    for file in &files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let expected = name.split('-').next().unwrap_or_default();
        let picture = picture(file).expect("it is a picture");
        let began = Instant::now();
        let motif = clip.judge(&picture).map(|motif| format!("{motif:?}").to_lowercase());
        times.push(began.elapsed().as_millis());
        let mark = match &motif {
            _ if DOINGS.contains(&expected) => "  ",
            Some(motif) if motif == expected => {
                right += 1;
                "ok"
            }
            Some(_) => {
                wrong += 1;
                "--"
            }
            None => {
                silent += 1;
                ".."
            }
        };
        println!("{mark}\t{name}\t{}", motif.as_deref().unwrap_or_default());
    }
    times.sort_unstable();
    println!(
        "right {right}, wrong {wrong}, says nothing {silent}, of {}; {} ms each",
        files.len(),
        times[times.len() / 2]
    );
}
