//! Cuts a text the way that Ruri was taught to read: into the pieces that are the likeliest together (a unigram model). The file of
//! the model has all of the pieces, but llama.cpp takes them for those of another kind and cuts elsewhere, which costs a good part
//! of what the model is able to tell.

use std::collections::HashMap;

/// Much less likely than any piece that is known.
const UNKNOWN: f32 = 10.0;

pub struct Pieces {
    known: HashMap<Box<str>, (i32, f32)>,
    /// For a letter that is in no piece: one for each byte.
    bytes: HashMap<u8, i32>,
    /// In letters.
    longest: usize,
    unknown: f32,
}

impl Pieces {
    /// `all`: what each piece stands for, and how likely it is. Bytes look like `<0xE3>`.
    pub fn new<'a>(all: impl Iterator<Item = (i32, &'a str, f32)>) -> Self {
        let (mut known, mut bytes) = (HashMap::new(), HashMap::new());
        let (mut longest, mut least) = (1, 0.0_f32);
        for (id, text, score) in all {
            let byte = text.strip_prefix("<0x").and_then(|rest| u8::from_str_radix(rest.strip_suffix('>')?, 16).ok());
            if let Some(byte) = byte {
                bytes.insert(byte, id);
            } else {
                longest = longest.max(text.chars().count());
                least = least.min(score);
                known.insert(text.into(), (id, score));
            }
        }
        Self { known, bytes, longest, unknown: least - UNKNOWN }
    }

    pub fn cut(&self, text: &str) -> Vec<i32> {
        let text = text.replace(' ', "▁");
        let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
        // For each letter: the best way to get there, and the last piece of it.
        let mut best: Vec<(f32, usize, Option<i32>)> = vec![(f32::NEG_INFINITY, 0, None); ends.len()];
        best[0].0 = 0.0;
        for from in 0..ends.len() - 1 {
            let so_far = best[from].0;
            for to in from + 1..ends.len().min(from + self.longest + 1) {
                let piece = self.known.get(&text[ends[from]..ends[to]]).copied();
                let (id, score) = match piece {
                    Some((id, score)) => (Some(id), score),
                    None if to == from + 1 => (None, self.unknown),
                    None => continue,
                };
                if so_far + score > best[to].0 {
                    best[to] = (so_far + score, from, id);
                }
            }
        }
        let mut pieces = Vec::new();
        let mut at = ends.len() - 1;
        while at > 0 {
            let (_, from, id) = best[at];
            match id {
                Some(id) => pieces.push(id),
                None => {
                    let bytes = text[ends[from]..ends[at]].bytes().rev();
                    pieces.extend(bytes.filter_map(|byte| self.bytes.get(&byte)));
                }
            }
            at = from;
        }
        pieces.reverse();
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_the_likeliest_pieces_together() {
        let all = [(1, "絵を", -2.0), (2, "描いて", -2.0), (3, "絵を描いて", -3.0), (4, "い", -5.0), (5, "▁", -3.0)];
        let bytes = [(7, "<0xC3>", 0.0), (8, "<0xA9>", 0.0)];
        let pieces = Pieces::new(all.into_iter().chain(bytes));
        assert_eq!(pieces.cut("絵を描いて い"), [3, 5, 4]);
        assert_eq!(pieces.cut("絵をé"), [1, 7, 8]);
        assert!(pieces.cut("").is_empty());
    }
}
