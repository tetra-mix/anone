//! What may be said on a line, and by whom. It has no clock and no network.

use anone_mind::{
    Released, Thing,
    wire::{BodyDeed, Envelope, Heard, LONGEST, Message, VERSION, Why},
};
use serde::Deserialize;
use std::{
    collections::{HashSet, VecDeque},
    fmt,
    time::Duration,
};
use uuid::Uuid;

/// How long a head has to come up with something when it is its turn, and when the person there has said something to it.
pub const TURN: Duration = Duration::from_secs(3);
pub const ANSWER: Duration = Duration::from_secs(30);
/// In characters.
pub const LONGEST_SAY: usize = 120;
pub const LONGEST_PERSON: usize = 500;

const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);
/// What one side sends at most.
const PER_SECOND: usize = 5;
const PER_MINUTE: usize = 60;
/// Messages can pile up on their way. So whoever gets them is not as strict.
const LENIENT: usize = 2;
/// Whoever sends this much in a minute that makes no sense is not worth listening to.
const MOST_MISSES: usize = 10;

/// What is at this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The mascot lives here, and is out.
    Head,
    /// The mascot is a guest here.
    Body,
}

/// One connection during a visit, as the server has told both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub side: Side,
    pub visit: Uuid,
    pub epoch: u64,
    pub nonce: Uuid,
}

/// What this PC would like to say. Words of a mascot have to be [`Released`], for this visit.
#[derive(Debug)]
pub enum Tell {
    /// `reply_to`: a turn or something the person has said, for a head. It can only speak when it is asked.
    Say {
        words: Released,
        reply_to: Option<Uuid>,
    },
    Pass,
    Shown {
        say: Uuid,
    },
    Turn {
        reply_to: Option<Uuid>,
    },
    Person(Heard),
    Body(BodyDeed),
    /// The guest may take one of these home.
    Present(Vec<&'static Thing>),
    /// It has taken this.
    Took(&'static Thing),
    Leave(Why),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Got {
    /// To reply to.
    pub id: Uuid,
    pub message: Message,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Untold {
    #[error("there is no line to the other one")]
    NoLine,
    #[error("that was for another visit")]
    Elsewhere,
    #[error("it is up to the other side to say that")]
    NotOurs,
    #[error("it is too long or empty")]
    Length,
    #[error("that is too much at once")]
    TooFast,
}

/// The other side is not who it should be, or goes on and on with what makes no sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Cut {
    #[error("it is someone else")]
    Stranger,
    #[error("it does not keep to the rules")]
    Unruly,
}

pub struct Session {
    call: Call,
    sent: u64,
    received: u64,
    greeted: bool,
    ready: bool,
    ids: HashSet<Uuid>,
    /// What was said from here and not shown there yet.
    unshown: HashSet<Uuid>,
    /// What the head may answer, and until when.
    asked: Vec<(Uuid, Duration, Asked)>,
    out: Rate,
    inn: Rate,
    misses: VecDeque<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    Turn,
    Person,
}

/// What to make of a message.
enum Worth {
    Much(Got),
    /// It is all right, but nobody has to know.
    Nothing,
    /// It should not have been sent.
    AMiss,
}

#[derive(Default)]
struct Rate(VecDeque<Duration>);

impl Rate {
    fn allows(&mut self, now: Duration, times: usize) -> bool {
        self.0.retain(|at| now < *at + MINUTE);
        let last = self.0.iter().filter(|at| now < **at + SECOND).count();
        let fits = last < PER_SECOND * times && self.0.len() < PER_MINUTE * times;
        if fits {
            self.0.push_back(now);
        }
        fits
    }
}

/// The message is read on its own. One that makes no sense must not hide that it has come.
#[derive(Deserialize)]
struct Outer {
    version: u32,
    visit: Uuid,
    epoch: u64,
    seq: u64,
    id: Uuid,
    message: serde_json::Value,
}

impl Session {
    /// With the first thing to send.
    pub fn new(call: Call) -> (Self, String) {
        let mut session = Self {
            call,
            sent: 0,
            received: 0,
            greeted: false,
            ready: false,
            ids: HashSet::new(),
            unshown: HashSet::new(),
            asked: Vec::new(),
            out: Rate::default(),
            inn: Rate::default(),
            misses: VecDeque::new(),
        };
        let (_, hello) = session.pack(Message::Hello { nonce: call.nonce });
        (session, hello)
    }

    /// The next thing to send, when the other one has said who it is.
    pub fn ready(&mut self) -> String {
        self.pack(Message::Ready).1
    }

    /// Both know each other, and can show what the other one says.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn tell(&mut self, tell: Tell, now: Duration) -> Result<(Uuid, String), Untold> {
        if !self.ready {
            return Err(Untold::NoLine);
        }
        let is_goodbye = matches!(tell, Tell::Leave(_));
        let (is_said, asks) = (matches!(tell, Tell::Say { .. }), asks(&tell));
        let message = match tell {
            Tell::Say { words, .. } if words.to().visit != self.call.visit => return Err(Untold::Elsewhere),
            Tell::Say { words, reply_to } => Message::Say { words: words.into(), reply_to },
            Tell::Pass => Message::Pass,
            Tell::Shown { say } => Message::Shown { say },
            Tell::Turn { reply_to } => Message::Turn { reply_to },
            Tell::Person(Heard(text)) => Message::Person { text: Heard(text.trim().to_owned()) },
            Tell::Body(deed) => Message::Body { deed },
            Tell::Present(things) => {
                Message::Present { things: things.into_iter().map(|thing| thing.id.into()).collect() }
            }
            Tell::Took(thing) => Message::Took { thing: thing.id.into() },
            Tell::Leave(why) => Message::Leave { why },
        };
        if !may_send(self.call.side, &message) {
            return Err(Untold::NotOurs);
        }
        if !fits(&message) {
            return Err(Untold::Length);
        }
        if !is_goodbye && !self.out.allows(now, 1) {
            return Err(Untold::TooFast);
        }
        let (id, text) = self.pack(message);
        if text.len() > LONGEST {
            self.sent -= 1;
            return Err(Untold::Length);
        }
        if is_said {
            self.unshown.insert(id);
        }
        if let Some((what, wait)) = asks {
            // There is one turn at a time.
            self.asked.retain(|(_, until, asked)| now < *until && (what, *asked) != (Asked::Turn, Asked::Turn));
            self.asked.push((id, now + wait, what));
        }
        Ok((id, text))
    }

    /// What is worth hearing of `text`. Whatever breaks the rules is left out without a word.
    pub fn hear(&mut self, text: &str, now: Duration) -> Result<Option<Got>, Cut> {
        match self.unpack(text, now)? {
            Worth::Much(got) => Ok(Some(got)),
            Worth::Nothing => Ok(None),
            Worth::AMiss if !self.greeted => Err(Cut::Stranger),
            Worth::AMiss => {
                self.misses.retain(|at| now < *at + MINUTE);
                self.misses.push_back(now);
                if self.misses.len() > MOST_MISSES { Err(Cut::Unruly) } else { Ok(None) }
            }
        }
    }

    fn unpack(&mut self, text: &str, now: Duration) -> Result<Worth, Cut> {
        if text.len() > LONGEST {
            return Ok(Worth::AMiss);
        }
        let Ok(outer) = serde_json::from_str::<Outer>(text) else { return Ok(Worth::AMiss) };
        let is_this = (outer.version, outer.visit, outer.epoch) == (VERSION, self.call.visit, self.call.epoch);
        if !is_this || outer.seq != self.received + 1 || !self.ids.insert(outer.id) {
            return Ok(Worth::AMiss);
        }
        self.received += 1;
        if !self.inn.allows(now, LENIENT) {
            return Ok(Worth::AMiss);
        }
        let Ok(message) = serde_json::from_value::<Message>(outer.message) else { return Ok(Worth::AMiss) };
        let other = if self.call.side == Side::Head { Side::Body } else { Side::Head };
        let got = Got { id: outer.id, message };
        match &got.message {
            Message::Hello { nonce } if !self.greeted && *nonce == self.call.nonce => {
                self.greeted = true;
                return Ok(Worth::Nothing);
            }
            _ if !self.greeted => return Err(Cut::Stranger),
            Message::Ready => {
                self.ready = true;
                return Ok(Worth::Nothing);
            }
            // From a newer app. That is nothing bad.
            Message::Unknown => return Ok(Worth::Nothing),
            _ if !self.ready => return Ok(Worth::AMiss),
            message if !may_send(other, message) || !fits(message) => return Ok(Worth::AMiss),
            Message::Shown { say } if !self.unshown.remove(say) => return Ok(Worth::AMiss),
            Message::Say { reply_to, .. } if other == Side::Head && !self.is_answer(*reply_to, now) => {
                // It took too long, and someone else speaks by now.
                return Ok(Worth::Nothing);
            }
            Message::Pass => self.asked.retain(|(_, _, what)| *what != Asked::Turn),
            _ => {}
        }
        Ok(Worth::Much(got))
    }

    /// Each question has one answer.
    fn is_answer(&mut self, to: Option<Uuid>, now: Duration) -> bool {
        self.asked.retain(|(_, until, _)| now < *until);
        let question = self.asked.iter().position(|(id, ..)| Some(*id) == to);
        question.map(|at| self.asked.swap_remove(at)).is_some()
    }

    fn pack(&mut self, message: Message) -> (Uuid, String) {
        self.sent += 1;
        let Call { visit, epoch, .. } = self.call;
        let id = Uuid::new_v4();
        let envelope = Envelope { version: VERSION, visit, epoch, seq: self.sent, id, message };
        (id, serde_json::to_string(&envelope).expect("it is made of texts and numbers"))
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session").field("call", &self.call).field("ready", &self.ready).finish_non_exhaustive()
    }
}

fn asks(tell: &Tell) -> Option<(Asked, Duration)> {
    match tell {
        Tell::Turn { .. } => Some((Asked::Turn, TURN)),
        Tell::Person(_) => Some((Asked::Person, ANSWER)),
        _ => None,
    }
}

fn may_send(side: Side, message: &Message) -> bool {
    match message {
        Message::Turn { .. } | Message::Person { .. } | Message::Body { .. } | Message::Present { .. } => {
            side == Side::Body
        }
        Message::Took { .. } => side == Side::Head,
        Message::Hello { .. } => false,
        _ => true,
    }
}

fn fits(message: &Message) -> bool {
    let is_within = |text: &str, most| !text.trim().is_empty() && text.chars().count() <= most;
    match message {
        Message::Say { words, .. } => is_within(words.text(), LONGEST_SAY),
        Message::Person { text } => is_within(&text.0, LONGEST_PERSON),
        // A newer app may have other things. Nobody here would know what that is.
        Message::Took { thing } => Thing::gift(thing).is_some(),
        _ => true,
    }
}
