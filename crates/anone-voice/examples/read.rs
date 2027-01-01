//! What a model takes each line of the standard input for, one line of numbers each: `read model.gguf < lines`. For a look at how
//! close things are, and for benchmarks.

use anone_mind::{meaning, model::Stop};
use anone_voice::{Helper, READER_FLAG, Rank};
use std::{io::BufRead, time::Duration};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, model] = &args[..]
        && flag == READER_FLAG
    {
        anone_voice::serve_reader(model.as_ref());
    }
    let helper = Helper::reader(args[1].as_ref()).expect("this program knows where it is");
    let mut line = helper.line(Rank::Person);
    for text in std::io::stdin().lock().lines() {
        let text = text.expect("it is text");
        let found = meaning(&mut line, &text, Duration::from_secs(60), &Stop::default()).expect("the model runs");
        println!("{}", found.line());
    }
}
