//! Eyes for X11, to try the app where it is developed. They say of the screen what nobody has asked the system: that
//! it is not locked, and that no password is typed. So no release has them.

use anone_sense::{
    App, Clear, Eyes, Frame, Now, Picture, Refusal, WindowRef,
    fake::FakeNode,
    tree::{Node, Role},
};
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ConnectionExt, ImageFormat, MapState},
    rust_connection::RustConnection,
};

struct X11 {
    connection: RustConnection,
    root: u32,
}

/// Only if `ANONE_EYES=x11` asks for them.
pub fn open() -> Option<Box<dyn Eyes>> {
    std::env::var("ANONE_EYES").ok().filter(|eyes| eyes == "x11")?;
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    Some(Box::new(X11 { connection, root }))
}

impl X11 {
    fn property(&self, window: u32, name: &str) -> Option<Vec<u8>> {
        let atom = self.connection.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom;
        let reply = self.connection.get_property(false, window, atom, AtomEnum::ANY, 0, 4096).ok()?.reply().ok()?;
        (!reply.value.is_empty()).then_some(reply.value)
    }

    fn numbers(&self, window: u32, name: &str) -> Vec<u32> {
        let bytes = self.property(window, name).unwrap_or_default();
        bytes.as_chunks().0.iter().map(|bytes| u32::from_ne_bytes(*bytes)).collect()
    }

    fn window(&self, window: u32) -> Option<WindowRef> {
        let process = self.numbers(window, "_NET_WM_PID").first().copied().unwrap_or(0);
        let state = self.connection.get_window_attributes(window).ok()?.reply().ok()?.map_state;
        if process == std::process::id() || state != MapState::VIEWABLE {
            return None;
        }
        let size = self.connection.get_geometry(window).ok()?.reply().ok()?;
        let at = self.connection.translate_coordinates(window, self.root, 0, 0).ok()?.reply().ok()?;
        // The instance and the class, each with a zero at its end.
        let class = self.property(window, "WM_CLASS").unwrap_or_default();
        let name = class.split(|byte| *byte == 0).nth(1).map(|name| String::from_utf8_lossy(name).into_owned());
        let name = name.unwrap_or_default();
        Some(WindowRef {
            id: window.into(),
            process,
            started: 1,
            app: App { id: name.to_lowercase(), name },
            frame: Frame {
                x: at.dst_x.into(),
                y: at.dst_y.into(),
                width: size.width.into(),
                height: size.height.into(),
            },
        })
    }
}

impl Eyes for X11 {
    fn windows(&mut self) -> Vec<WindowRef> {
        let all = self.numbers(self.root, "_NET_CLIENT_LIST_STACKING");
        all.into_iter().rev().filter_map(|window| self.window(window)).collect()
    }

    fn now(&mut self) -> Now {
        Now { front: self.windows().into_iter().next(), is_locked: Some(false), types_secret: Some(false) }
    }

    fn title(&mut self, clear: Clear) -> Result<Option<String>, Refusal> {
        let title = self.property(clear.window().id as u32, "_NET_WM_NAME");
        Ok(title.map(|title| String::from_utf8_lossy(&title).into_owned()))
    }

    /// There is no one way to ask for it here, so what the window says is in the file that `ANONE_TEXT` names.
    fn content(&mut self, _: Clear) -> Result<Box<dyn Node>, Refusal> {
        let text = std::env::var("ANONE_TEXT").ok().and_then(|file| std::fs::read_to_string(file).ok());
        let lines = text.iter().flat_map(|text| text.lines());
        Ok(Box::new(FakeNode::group(lines.map(|line| FakeNode::new(Role::Text, line)).collect())))
    }

    fn picture(&mut self, clear: Clear) -> Result<Picture, Refusal> {
        let window = clear.window().id as u32;
        let picture = || {
            let size = self.connection.get_geometry(window).ok()?.reply().ok()?;
            let (width, height) = (size.width, size.height);
            let image = self.connection.get_image(ImageFormat::Z_PIXMAP, window, 0, 0, width, height, !0).ok()?;
            let data = image.reply().ok()?.data;
            Picture::new(width.into(), height.into(), usize::from(width) * 4, &data, [2, 1, 0])
        };
        picture().ok_or(Refusal::Unreadable)
    }
}
