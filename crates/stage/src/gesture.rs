//! What a mascot does once.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// A motion, by its name.
    Plays(&'static str),
    /// What it feels about a hand, and from 0 to 1 how much it shows of such things. How that looks is up to Ambit.
    Reacts(Reaction, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Enjoy,
    Notice,
    Dislike,
    /// The hand may go on.
    Ask,
    /// Where has the hand gone?
    Wonder,
    /// It is over, and it takes a breath.
    Relax,
}

impl From<&'static str> for Gesture {
    fn from(motion: &'static str) -> Self {
        Self::Plays(motion)
    }
}
