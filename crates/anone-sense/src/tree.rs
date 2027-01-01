//! Reading what a window has for screen readers, with what is nobody's business left out.

use anone_mind::model::Stop;

const DEEPEST: usize = 12;
const MOST_NODES: usize = 300;
const MOST_LETTERS: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Heading,
    Text,
    /// Anything that one types into, for passwords or not.
    Field,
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

/// The texts that can be seen, in their order, one on each line. None if it was stopped on the way.
pub(crate) fn read(root: &dyn Node, stop: &Stop) -> Option<String> {
    let mut reader = Reader { text: String::new(), nodes: 0, letters: 0, stop };
    reader.read(root, 0);
    (!stop.is_stopped()).then_some(reader.text)
}

struct Reader<'a> {
    text: String,
    nodes: usize,
    letters: usize,
    stop: &'a Stop,
}

impl Reader<'_> {
    fn is_full(&self) -> bool {
        self.nodes >= MOST_NODES || self.letters >= MOST_LETTERS || self.stop.is_stopped()
    }

    fn read(&mut self, node: &dyn Node, depth: usize) {
        if depth > DEEPEST || self.is_full() {
            return;
        }
        self.nodes += 1;
        let role = node.role();
        // With all that is in it.
        if matches!(role, Role::Field | Role::Tab { is_chosen: false }) || node.is_hidden() {
            return;
        }
        if matches!(role, Role::Heading | Role::Text)
            && let Some(text) = node.text()
        {
            let text: String = text.trim().chars().take(MOST_LETTERS - self.letters).collect();
            self.letters += text.chars().count();
            if !text.is_empty() {
                self.text += &text;
                self.text.push('\n');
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
        ]);
        assert_eq!(read(&root, &Stop::default()).unwrap(), "色えんぴつ\n青い色\n");
    }

    #[test]
    fn stops_somewhere() {
        let wide = FakeNode::group((0..1_000).map(|_| FakeNode::new(Role::Text, "あ")).collect());
        assert_eq!(read(&wide, &Stop::default()).unwrap().lines().count(), MOST_NODES - 1);

        let long = FakeNode::group(vec![FakeNode::new(Role::Text, &"あ".repeat(9_000)); 2]);
        assert_eq!(read(&long, &Stop::default()).unwrap().trim().chars().count(), MOST_LETTERS);

        let mut deep = FakeNode::new(Role::Text, "底");
        for _ in 0..=DEEPEST {
            deep = FakeNode::group(vec![deep]);
        }
        assert_eq!(read(&deep, &Stop::default()).unwrap(), "");

        let stop = Stop::default();
        stop.stop();
        assert!(read(&wide, &stop).is_none());
    }
}
