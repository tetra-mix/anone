use tokio::sync::mpsc;

/// A few messages are all that is ever on its way.
const ROOM: usize = 32;

/// Carries texts to the other PC and back, in order and without losing any. When `heard` ends, the line is dead. To drop it hangs up.
/// After `said` alone is dropped, `heard` ends as soon as the last words are there, or cannot get there.
pub struct Link {
    pub said: mpsc::Sender<String>,
    pub heard: mpsc::Receiver<String>,
}

impl Link {
    /// Two ends in the same process.
    pub fn pair() -> (Self, Self) {
        let (said, other_heard) = mpsc::channel(ROOM);
        let (other_said, heard) = mpsc::channel(ROOM);
        (Self { said, heard }, Self { said: other_said, heard: other_heard })
    }
}
