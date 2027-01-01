//! The real windows, on macOS and Windows.

use crate::eyes::Eyes;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// None where there is no way to look at windows. Use it on the thread that [jobs](crate::Job) run on.
pub fn eyes() -> Option<Box<dyn Eyes>> {
    #[cfg(target_os = "macos")]
    return Some(Box::new(macos::MacEyes::default()));
    #[cfg(target_os = "windows")]
    return Some(Box::<windows::WindowsEyes>::default());
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    None
}

/// Whether the system lets it read titles and contents. macOS wants the person to allow that in its settings.
pub fn may_read() -> bool {
    #[cfg(target_os = "macos")]
    return macos::is_trusted(false);
    #[cfg(not(target_os = "macos"))]
    cfg!(target_os = "windows")
}

/// Lets macOS ask the person for that. Call it when they allow the first app, not before.
pub fn ask_to_read() {
    #[cfg(target_os = "macos")]
    macos::is_trusted(true);
}

/// Whether the system lets it take pictures of windows. That is another thing to allow on macOS.
pub fn may_see() -> bool {
    #[cfg(target_os = "macos")]
    return macos::may_see();
    #[cfg(not(target_os = "macos"))]
    cfg!(target_os = "windows")
}

/// Lets macOS ask the person for that. Call it when there is someone who can tell what is on them, not before.
pub fn ask_to_see() {
    #[cfg(target_os = "macos")]
    macos::ask_to_see();
}

#[cfg(all(test, any(target_os = "macos", target_os = "windows")))]
mod tests {
    use crate::{
        eyes::{Clear, Eyes, WindowRef},
        tree,
    };
    use anone_mind::model::Stop;
    use std::{
        path::PathBuf,
        process::{Child, Command},
        thread::sleep,
        time::{Duration, Instant},
    };

    pub fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("anone-sense-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    struct Ends(Child);

    impl Drop for Ends {
        fn drop(&mut self) {
            let _ = self.0.kill();
        }
    }

    fn opened(eyes: &mut dyn Eyes, process: u32) -> WindowRef {
        let began = Instant::now();
        loop {
            sleep(Duration::from_millis(500));
            let windows = eyes.windows();
            if let Some(window) = windows.into_iter().find(|window| window.process == process) {
                // Until all of it is there.
                sleep(Duration::from_secs(2));
                return window;
            }
            assert!(began.elapsed() < Duration::from_secs(40), "no window has come up");
        }
    }

    /// Opens a window that has all kinds of things in it, and of which the lower half is red. Reads it, and looks at it.
    pub fn check(mut eyes: impl Eyes, mut command: Command, seen: &[&str]) {
        let child = Ends(command.spawn().unwrap());
        let window = opened(&mut eyes, child.0.id());
        assert!(window.started > 0 && window.frame.width > 100.0);

        let now = eyes.now();
        let is_front = now.front.is_some_and(|front| front.is_same(&window));
        println!("front: {is_front}, locked: {:?}, secret: {:?}", now.is_locked, now.types_secret);
        assert!(now.is_locked.is_some());

        assert_eq!(eyes.title(Clear::new(window.clone())).unwrap().as_deref(), Some("青い海"));
        let began = Instant::now();
        let text = tree::read(&*eyes.content(Clear::new(window.clone())).unwrap(), false, &Stop::default()).unwrap();
        println!("{} ms: {text:?}", began.elapsed().as_millis());
        for seen in seen {
            assert!(text.contains(seen), "{seen}");
        }
        for unseen in ["打った字", "合言葉", "隠れた字"] {
            assert!(!text.contains(unseen), "{unseen}");
        }
        let text = tree::read(&*eyes.content(Clear::new(window.clone())).unwrap(), true, &Stop::default()).unwrap();
        assert!(text.contains("打った字") && !text.contains("合言葉"), "{text:?}");

        let began = Instant::now();
        let picture = eyes.picture(Clear::new(window)).map_err(|why| why.to_string()).expect("it can be seen");
        println!("{} ms", began.elapsed().as_millis());
        let [red, green, blue] = picture.colour_at(0.5, 0.75);
        // Each screen has colours of its own.
        assert!(red > 180 && green < 110 && blue < 110, "the lower half is red, not {red} {green} {blue}");
    }
}
