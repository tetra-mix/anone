//! Texts in a stream of bytes. Each has its length in front: four bytes, the highest first.

use anone_mind::wire::LONGEST;

/// What is in front of a text.
const HEAD: usize = size_of::<u32>();

/// The stream cannot be made sense of any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken;

/// None: nobody would take it.
pub fn frame(text: &str) -> Option<Vec<u8>> {
    let length = u32::try_from(text.len()).ok().filter(|_| text.len() <= LONGEST)?;
    Some([&length.to_be_bytes(), text.as_bytes()].concat())
}

/// What has arrived and is no whole text yet.
#[derive(Default)]
pub struct Frames(Vec<u8>);

impl Frames {
    pub fn push(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// The next whole text. Nothing is kept ready for one that would be too long.
    pub fn next(&mut self) -> Result<Option<String>, Broken> {
        let Some(head) = self.0.first_chunk::<HEAD>() else { return Ok(None) };
        let length = u32::from_be_bytes(*head) as usize;
        if length > LONGEST {
            return Err(Broken);
        }
        let Some(text) = self.0.get(HEAD..HEAD + length) else { return Ok(None) };
        let text = str::from_utf8(text).map_err(|_| Broken)?.to_owned();
        self.0.drain(..HEAD + length);
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(frames: &mut Frames) -> Vec<String> {
        std::iter::from_fn(|| frames.next().unwrap()).collect()
    }

    #[test]
    fn texts_come_out_whole_however_they_arrive() {
        let texts = ["やあ", "", "またね"];
        let bytes: Vec<u8> = texts.iter().flat_map(|text| frame(text).unwrap()).collect();
        for size in 1..=bytes.len() {
            let mut frames = Frames::default();
            let mut got = Vec::new();
            for piece in bytes.chunks(size) {
                frames.push(piece);
                got.extend(all(&mut frames));
            }
            assert_eq!(got, texts, "{size} at a time");
            assert!(frames.0.is_empty());
        }
    }

    #[test]
    fn the_longest_message_fits_and_nothing_longer() {
        let longest = "a".repeat(LONGEST);
        let mut frames = Frames::default();
        frames.push(&frame(&longest).unwrap());
        assert_eq!(frames.next(), Ok(Some(longest.clone())));
        assert_eq!(frame(&(longest + "a")), None);

        // Its length is enough to know.
        frames.push(&(LONGEST as u32 + 1).to_be_bytes());
        assert_eq!(frames.next(), Err(Broken));
    }

    #[test]
    fn what_is_no_text_breaks_it() {
        let mut frames = Frames::default();
        frames.push(&[0, 0, 0, 2, 0xff, 0xfe]);
        assert_eq!(frames.next(), Err(Broken));
        let mut frames = Frames::default();
        frames.push(&[0, 0, 0, 2, b'a']);
        assert_eq!(frames.next(), Ok(None), "the rest may still come");
    }
}
