//! The side of the model. Nothing of what it is asked or says gets into a log.

use crate::wire::{Ask, FromModel, ToModel, Why};
use anone_mind::model::ModelError;
use std::{
    io::{BufRead, Write},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub trait Engine {
    /// The rest of the line. It asks `go_on` often, and gives up with the reason.
    fn complete(&mut self, ask: &Ask, go_on: &dyn Fn() -> Result<(), ModelError>) -> Result<String, ModelError>;
}

/// Runs the model in `file` until the app lets go of this process.
#[cfg(feature = "llama")]
pub fn serve(file: &std::path::Path) -> ! {
    serve_with(|| crate::llama::Llama::open(file))
}

/// The same with a model that does not write, but finds what a text means.
#[cfg(feature = "llama")]
pub fn serve_reader(file: &std::path::Path) -> ! {
    serve_with(|| crate::reader::Reader::open(file))
}

/// The same with any engine. Without one the process is of no use, and ends.
pub fn serve_with<E: Engine>(open: impl FnOnce() -> Option<E>) -> ! {
    let (asks, asked) = mpsc::channel::<(Ask, Instant)>();
    let stopped = Arc::new(AtomicU64::new(0));
    let stops = stopped.clone();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(ToModel::Ask(ask)) => drop(asks.send((ask, Instant::now()))),
                Ok(ToModel::Stop(id)) => drop(stops.fetch_max(id, Ordering::Relaxed)),
                Err(_) => {}
            }
        }
        // The app is gone, or wants the memory back. Whatever the model is at does not matter then.
        end(0);
    });

    let Some(mut engine) = open() else { end(1) };
    answer(&FromModel::Ready);
    while let Ok((ask, since)) = asked.recv() {
        let within = Duration::from_millis(ask.within_ms);
        let go_on = || {
            if stopped.load(Ordering::Relaxed) >= ask.id {
                Err(ModelError::Stopped)
            } else if since.elapsed() >= within {
                Err(ModelError::Late)
            } else {
                Ok(())
            }
        };
        answer(&match go_on().and_then(|()| engine.complete(&ask, &go_on)) {
            Ok(text) => FromModel::Done { id: ask.id, text },
            Err(why) => {
                let why = match why {
                    ModelError::Late => Why::Late,
                    ModelError::Stopped => Why::Stopped,
                    _ => Why::Failed,
                };
                FromModel::Not { id: ask.id, why }
            }
        });
    }
    end(0)
}

/// Ends the process at once. An ordinary exit has the C++ parts clean up first, and on the graphics chip of a Mac llama.cpp aborts
/// there while a model is open, which the person gets to see as a crash of the app. The system takes everything back anyway.
fn end(code: i32) -> ! {
    #[cfg(unix)]
    // SAFETY: it only ends the process, and every answer is flushed by then.
    unsafe {
        libc::_exit(code)
    }
    #[cfg(not(unix))]
    std::process::exit(code)
}

fn answer(what: &FromModel) {
    let mut line = serde_json::to_string(what).expect("it is plain data");
    line.push('\n');
    let mut out = std::io::stdout().lock();
    if out.write_all(line.as_bytes()).and_then(|()| out.flush()).is_err() {
        end(0);
    }
}
