//! Windows that are not there, for tests and for the demo. Whoever shows something that was seen with these has to say so.

use crate::{
    eyes::{App, Clear, Eyes, Frame, Now, Refusal, WindowRef},
    picture::{Judge, Picture},
    topics::{About, Reader},
    tree::{Node, Role},
};
use anone_mind::{model::Stop, sight::Motif};

#[derive(Clone)]
pub struct FakeNode {
    role: Role,
    text: String,
    is_hidden: bool,
    children: Vec<FakeNode>,
}

impl FakeNode {
    pub fn new(role: Role, text: &str) -> Self {
        Self { role, text: text.into(), is_hidden: false, children: vec![] }
    }

    pub fn group(children: Vec<Self>) -> Self {
        Self::new(Role::Group, "").with(children)
    }

    pub fn with(self, children: Vec<Self>) -> Self {
        Self { children, ..self }
    }

    pub fn hidden(self) -> Self {
        Self { is_hidden: true, ..self }
    }
}

impl Node for FakeNode {
    fn role(&self) -> Role {
        self.role
    }

    fn is_hidden(&self) -> bool {
        self.is_hidden
    }

    fn text(&self) -> Option<String> {
        Some(self.text.clone())
    }

    fn children(&self) -> Vec<Box<dyn Node>> {
        self.children.iter().cloned().map(|child| Box::new(child) as _).collect()
    }
}

/// A screen with one window at the front.
#[derive(Clone)]
pub struct Scene {
    pub now: Now,
    pub title: Option<String>,
    pub content: FakeNode,
    /// Whether the system lets anyone take a picture of it.
    pub can_be_seen: bool,
}

impl Scene {
    pub fn new(app_id: &str, app_name: &str, title: &str) -> Self {
        let app = App { id: app_id.into(), name: app_name.into() };
        let frame = Frame { x: 100.0, y: 100.0, width: 800.0, height: 600.0 };
        let window = WindowRef { id: 1, process: 10, started: 1_000, app, frame };
        Self {
            now: Now { front: Some(window), is_locked: Some(false), types_secret: Some(false) },
            title: Some(title.into()),
            content: FakeNode::group(vec![]),
            can_be_seen: true,
        }
    }

    pub fn window(&self) -> WindowRef {
        self.now.front.clone().expect("there is one")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Now,
    Title,
    Content,
    Picture,
}

type Change = Box<dyn FnMut(usize, &mut Scene) + Send>;

pub struct FakeEyes {
    pub scene: Scene,
    /// What it was asked for so far.
    pub asked: Vec<Asked>,
    change: Option<Change>,
}

impl FakeEyes {
    pub fn new(scene: Scene) -> Self {
        Self { scene, asked: vec![], change: None }
    }

    /// Something happens right before the system answers a question, which comes with its number from 0.
    pub fn changing(scene: Scene, change: impl FnMut(usize, &mut Scene) + Send + 'static) -> Self {
        Self { change: Some(Box::new(change)), ..Self::new(scene) }
    }

    fn ask(&mut self, what: Asked) {
        if let Some(change) = &mut self.change {
            change(self.asked.len(), &mut self.scene);
        }
        self.asked.push(what);
    }
}

impl Eyes for FakeEyes {
    fn windows(&mut self) -> Vec<WindowRef> {
        self.scene.now.front.iter().cloned().collect()
    }

    fn now(&mut self) -> Now {
        self.ask(Asked::Now);
        self.scene.now.clone()
    }

    fn title(&mut self, _: Clear) -> Result<Option<String>, Refusal> {
        self.ask(Asked::Title);
        Ok(self.scene.title.clone())
    }

    fn content(&mut self, _: Clear) -> Result<Box<dyn Node>, Refusal> {
        self.ask(Asked::Content);
        Ok(Box::new(self.scene.content.clone()))
    }

    fn wait(&mut self) {}

    fn picture(&mut self, _: Clear) -> Result<Picture, Refusal> {
        self.ask(Asked::Picture);
        let pixels: Vec<u8> = (0..64).collect();
        self.scene.can_be_seen.then(|| Picture::new(4, 4, 16, &pixels, [0, 1, 2])).flatten().ok_or(Refusal::Unreadable)
    }
}

/// Always sees the same.
#[derive(Default)]
pub struct FakeJudge {
    pub motif: Option<Motif>,
    /// How many pictures it got to see.
    pub seen: usize,
}

impl FakeJudge {
    pub fn new(motif: Motif) -> Self {
        Self { motif: Some(motif), seen: 0 }
    }
}

impl Judge for FakeJudge {
    fn ready(&mut self) -> bool {
        true
    }

    fn judge(&mut self, _: &Picture) -> Option<Motif> {
        self.seen += 1;
        self.motif
    }
}

/// Always makes the same of it, and keeps what it got to read.
pub struct FakeReader {
    pub about: About,
    pub read: Vec<String>,
}

impl FakeReader {
    pub fn new(about: About) -> Self {
        Self { about, read: vec![] }
    }
}

impl Reader for FakeReader {
    fn ready(&mut self) -> bool {
        true
    }

    fn read(&mut self, text: &str, _: &Stop) -> About {
        self.read.push(text.into());
        self.about
    }
}
