//! Sway answers over a socket, as i3 does.

use super::desk::{At, Desk, Own, Seen};
use serde_json::Value;
use std::{
    cell::RefCell,
    io::{Error, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

const MAGIC: &[u8] = b"i3-ipc";
const WORKSPACES: u32 = 1;
const TREE: u32 = 4;
/// The mascots wait for the answer, which takes about a millisecond.
const ANSWERS: Duration = Duration::from_millis(100);

pub fn is_there() -> bool {
    std::env::var_os("SWAYSOCK").is_some_and(|path| !path.is_empty())
}

thread_local! {
    static SOCKET: RefCell<Option<UnixStream>> = const { RefCell::new(None) };
}

pub fn look() -> Desk {
    let all = || {
        let (tree, workspaces) = (ask(TREE)?, ask(WORKSPACES)?);
        Ok::<_, Error>(read(&tree, &workspaces, std::process::id()))
    };
    all().unwrap_or_else(|_| {
        // The rest of an answer may still come. So the next one goes over another connection.
        SOCKET.take();
        Desk::default()
    })
}

fn ask(what: u32) -> Result<Value, Error> {
    SOCKET.with_borrow_mut(|socket| {
        let socket = match socket {
            Some(socket) => socket,
            None => {
                let new = UnixStream::connect(std::env::var_os("SWAYSOCK").unwrap_or_default())?;
                new.set_read_timeout(Some(ANSWERS))?;
                new.set_write_timeout(Some(ANSWERS))?;
                socket.insert(new)
            }
        };
        socket.write_all(&[MAGIC, &0u32.to_ne_bytes(), &what.to_ne_bytes()].concat())?;
        let mut head = [0; 14];
        socket.read_exact(&mut head)?;
        let length = u32::from_ne_bytes([head[6], head[7], head[8], head[9]]);
        let mut answer = vec![0; length as usize];
        socket.read_exact(&mut answer)?;
        Ok(serde_json::from_slice(&answer)?)
    })
}

fn rect(of: &Value) -> Option<At> {
    let length = |name| of[name].as_f64();
    Some([length("x")?, length("y")?, length("width")?, length("height")?])
}

fn read(tree: &Value, workspaces: &Value, own: u32) -> Desk {
    let mut desk = Desk::default();
    add(tree, own, &mut desk);
    // What fills the screen is in front of everything else there.
    desk.windows.sort_by_key(|seen| !seen.full);
    let seen = workspaces.as_array().into_iter().flatten().filter(|workspace| workspace["visible"] == true);
    desk.areas = seen.filter_map(|workspace| rect(&workspace["rect"])).collect();
    desk.areas.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    desk
}

/// The front ones first: what floats is above the rest, and the last of it above the others.
fn add(node: &Value, own: u32, desk: &mut Desk) {
    let nodes = |name| node[name].as_array().into_iter().flatten();
    nodes("floating_nodes").rev().chain(nodes("nodes")).for_each(|node| add(node, own, desk));
    if node["visible"] != true || node["pid"].is_null() {
        return;
    }
    let (Some(id), Some(mut at)) = (node["id"].as_u64(), rect(&node["rect"])) else { return };
    // The title is above it.
    let title = node["deco_rect"]["height"].as_f64().unwrap_or(0.0);
    (at[1], at[3]) = (at[1] - title, at[3] + title);
    if node["pid"] == own {
        desk.own.push(Own { title: node["name"].as_str().unwrap_or_default().into(), at });
    } else {
        desk.windows.push(Seen { id, at, full: node["fullscreen_mode"].as_u64().is_some_and(|mode| mode > 0) });
    }
}
