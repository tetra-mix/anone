//! Reading what a window has for screen readers, with what is nobody's business left out.

use anone_mind::model::Stop;
use std::time::{Duration, Instant};

/// Pages go deep, and begin with much that is not what they are about.
const DEEPEST: usize = 60;
const MOST_NODES: usize = 2_000;
/// More than this does not fit into the model that reads it.
const MOST_LETTERS: usize = 1_500;
/// What is there by then has to do.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Heading,
    Text,
    /// Anything that one types into.
    Field,
    /// It is never read: a field for a password, or something that does not say what it is.
    Secret,
    Tab {
        is_chosen: bool,
    },
    /// It only holds others.
    Group,
}

/// One element of a window. Each question goes to the system only when it is asked.
pub trait Node {
    fn role(&self) -> Role;
    /// It is there, but cannot be seen: outside of the window, scrolled away or switched off. True also if nobody knows.
    fn is_hidden(&self) -> bool;
    fn text(&self) -> Option<String>;
    fn children(&self) -> Vec<Box<dyn Node>>;
}

/// The texts that can be seen, in their order, one on each line. Those that the person has typed are only among them if they allow
/// that. None if it was stopped on the way.
pub fn read(root: &dyn Node, typed: bool, stop: &Stop) -> Option<String> {
    let mut reader =
        Reader { text: String::new(), nodes: 0, letters: 0, until: Instant::now() + PATIENCE, typed, stop };
    reader.read(root, 0);
    (!stop.is_stopped()).then_some(reader.text)
}

struct Reader<'a> {
    text: String,
    nodes: usize,
    letters: usize,
    until: Instant,
    typed: bool,
    stop: &'a Stop,
}

impl Reader<'_> {
    fn is_full(&self) -> bool {
        self.nodes >= MOST_NODES
            || self.letters >= MOST_LETTERS
            || self.stop.is_stopped()
            || Instant::now() >= self.until
    }

    fn read(&mut self, node: &dyn Node, depth: usize) {
        if depth > DEEPEST || self.is_full() {
            return;
        }
        self.nodes += 1;
        let role = node.role();
        // With all that is in it.
        let is_left_out = match role {
            Role::Secret | Role::Tab { is_chosen: false } => true,
            Role::Field => !self.typed,
            _ => false,
        };
        if is_left_out || node.is_hidden() {
            return;
        }
        if matches!(role, Role::Heading | Role::Text | Role::Field)
            && let Some(text) = node.text()
        {
            let text: String = text.trim().chars().take(MOST_LETTERS - self.letters).collect();
            self.letters += text.chars().count();
            if !text.is_empty() {
                self.text += &text;
                self.text.push('\n');
                // What is below it says the same once more.
                if role == Role::Field {
                    return;
                }
            }
        }
        for child in node.children() {
            if self.is_full() {
                return;
            }
            self.read(&*child, depth + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeNode;

    #[test]
    fn leaves_out_what_is_typed_and_what_cannot_be_seen() {
        let root = FakeNode::group(vec![
            FakeNode::new(Role::Heading, "色えんぴつ"),
            FakeNode::new(Role::Field, "ひみつの言葉").with(vec![FakeNode::new(Role::Text, "打った字")]),
            FakeNode::new(Role::Tab { is_chosen: false }, "別の頁").with(vec![FakeNode::new(Role::Text, "別の中身")]),
            FakeNode::new(Role::Tab { is_chosen: true }, "この頁").with(vec![FakeNode::new(Role::Text, "青い色")]),
            FakeNode::new(Role::Text, "隠れた字").hidden(),
            FakeNode::new(Role::Secret, "合言葉").with(vec![FakeNode::new(Role::Text, "合言葉の字")]),
        ]);
        assert_eq!(read(&root, false, &Stop::default()).unwrap(), "色えんぴつ\n青い色\n");
        // Passwords stay out, whatever the person allows.
        assert_eq!(read(&root, true, &Stop::default()).unwrap(), "色えんぴつ\nひみつの言葉\n青い色\n");
    }

    #[test]
    fn stops_somewhere() {
        let wide = |count| {
            let empty = (0..count).map(|_| FakeNode::new(Role::Text, ""));
            FakeNode::group(empty.chain([FakeNode::new(Role::Text, "末")]).collect())
        };
        assert_eq!(read(&wide(MOST_NODES - 2), false, &Stop::default()).unwrap(), "末\n");
        assert_eq!(read(&wide(MOST_NODES - 1), false, &Stop::default()).unwrap(), "");

        let long = FakeNode::group(vec![FakeNode::new(Role::Text, &"あ".repeat(9_000)); 2]);
        assert_eq!(read(&long, false, &Stop::default()).unwrap().trim().chars().count(), MOST_LETTERS);

        let mut deep = FakeNode::new(Role::Text, "底");
        for _ in 0..=DEEPEST {
            deep = FakeNode::group(vec![deep]);
        }
        assert_eq!(read(&deep, false, &Stop::default()).unwrap(), "");

        let stop = Stop::default();
        stop.stop();
        assert!(read(&wide(1), false, &stop).is_none());
    }
}
