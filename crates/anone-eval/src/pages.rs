//! What pages are about, with the very code that the app uses. They come from `screens/pages.js`, which takes down what can be seen of
//! real ones, and the name of the topic that a person has given each. `-` is for those about which it should say nothing.

use anone_mind::model::{Model, Stop};
use anone_sense::{About, Reader, Topics, fake::FakeNode, tree};
use serde::Deserialize;
use std::{path::Path, time::Instant};

#[derive(Deserialize)]
struct Page {
    topic: String,
    title: String,
    tree: Node,
}

#[derive(Deserialize)]
struct Node {
    role: String,
    text: String,
    #[serde(default)]
    children: Vec<Node>,
}

impl Node {
    fn fake(&self) -> FakeNode {
        let role = match self.role.as_str() {
            "heading" => tree::Role::Heading,
            "text" => tree::Role::Text,
            "field" => tree::Role::Field,
            _ => tree::Role::Group,
        };
        FakeNode::new(role, &self.text).with(self.children.iter().map(Self::fake).collect())
    }
}

pub fn run(model: Box<dyn Model>, folder: &Path) {
    let mut topics = Topics::new(model);
    assert!(topics.ready(), "the model does not run");
    let mut files: Vec<_> =
        std::fs::read_dir(folder).expect("there is a directory").flatten().map(|e| e.path()).collect();
    files.sort();
    let (mut right, mut wrong, mut silent, mut times) = (0, 0, 0, vec![]);
    for file in &files {
        let text = std::fs::read_to_string(file).expect("it can be read");
        let page: Page = serde_json::from_str(&text).expect("it is a page");
        let text = tree::read(&page.tree.fake(), false, &Stop::default()).unwrap_or_default();
        let began = Instant::now();
        let about = topics.read(&text, &Stop::default());
        times.push(began.elapsed().as_millis());
        let said = match about {
            About::Topic(topic) => format!("{topic:?}"),
            About::Private | About::Nothing => "-".into(),
        };
        let mark = match &*said {
            "-" => {
                silent += 1;
                ".."
            }
            said if said == page.topic => {
                right += 1;
                "ok"
            }
            _ => {
                wrong += 1;
                "--"
            }
        };
        println!("{mark}\t{}\t{about:?}\t{}", page.topic, page.title.chars().take(50).collect::<String>());
    }
    times.sort_unstable();
    println!(
        "right {right}, wrong {wrong}, says nothing {silent}, of {}; {} ms each",
        files.len(),
        times[times.len() / 2]
    );
}
