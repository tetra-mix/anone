//! Characters of Ambit, drawn natively. Everything belongs to one thread, on macOS the main thread, which the types see to:
//! none of them can be sent.

mod ffi;

use std::{collections::HashMap, fmt, path::Path, ptr, time::Duration};

/// The catalog in vendor/ambit, for running the app from its sources.
pub const DEV_CATALOG: &str = env!("AMBIT_CATALOG");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The motion cannot start now. Try again later.
    Blocked,
    /// The system has no buffer to draw to right now. Try again with the next frame.
    NoTarget,
    /// The character cannot do or show this. Another one may.
    Unsupported(String),
    /// Drop the renderer and make a new one.
    Gpu(String),
    /// Something was asked that cannot be done.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Blocked => f.write_str("the motion cannot start now"),
            Self::NoTarget => f.write_str("there is nothing to draw to right now"),
            Self::Unsupported(why) | Self::Gpu(why) | Self::Refused(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T = ()> = std::result::Result<T, Error>;

fn check(status: i32) -> Result {
    match status {
        ffi::OK => Ok(()),
        ffi::UNSUPPORTED => Err(Error::Unsupported(last_error())),
        ffi::BLOCKED => Err(Error::Blocked),
        ffi::NO_TARGET => Err(Error::NoTarget),
        ffi::GPU_ERROR => Err(Error::Gpu(last_error())),
        _ => Err(Error::Refused(last_error())),
    }
}

fn last_error() -> String {
    let mut size = 0;
    unsafe { ffi::anr_get_error(ptr::null_mut(), 0, &mut size) };
    let mut text = vec![0u8; size];
    unsafe { ffi::anr_get_error(text.as_mut_ptr().cast(), size, &mut size) };
    text.pop();
    String::from_utf8_lossy(&text).into_owned()
}

/// What an actor feels about something that happens to it. The numbers are those of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Reaction {
    Enjoy = 1,
    Notice = 2,
    Dislike = 3,
    /// It wants more of what has just ended.
    Ask = 4,
    /// It does not know where something has gone, or why.
    Wonder = 5,
    /// It is over, and it takes a breath.
    Relax = 6,
}

/// In physical pixels, from the top left of the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// What an actor casts behind everyone, in physical pixels. With an opacity of 0 there is none of that kind.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shadow {
    /// How far its outline is moved to the right and down, and the standard deviation of its blur.
    pub shift: (f64, f64),
    pub blur: f64,
    pub opacity: f64,
    pub ground: Ground,
}

/// An ellipse without an edge, where an actor stands. It fades by itself while a motion lets the actor jump.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ground {
    /// From the top left of the surface.
    pub middle: (f64, f64),
    /// Half of its width and of its height.
    pub half: (f64, f64),
    pub opacity: f64,
}

/// What is drawn to. Sizes are physical pixels.
pub struct Surface {
    raw: *mut ffi::Surface,
    size: (i32, i32),
}

impl Surface {
    /// No window. The picture is read with [`Renderer::read`].
    pub fn offscreen(width: i32, height: i32) -> Result<Self> {
        let mut raw = ptr::null_mut();
        check(unsafe { ffi::anr_surface_offscreen(width, height, &mut raw) })?;
        Ok(Self { raw, size: (width, height) })
    }

    /// # Safety
    /// `layer` must point to a CAMetalLayer, and this must be the main thread. The surface keeps the layer alive.
    #[cfg(target_os = "macos")]
    pub unsafe fn metal(layer: *mut std::ffi::c_void, width: i32, height: i32) -> Result<Self> {
        let mut raw = ptr::null_mut();
        check(unsafe { ffi::anr_surface_metal(layer, width, height, &mut raw) })?;
        Ok(Self { raw, size: (width, height) })
    }

    /// # Safety
    /// `window` must be an HWND with the style WS_EX_NOREDIRECTIONBITMAP that lives longer than the surface.
    #[cfg(target_os = "windows")]
    pub unsafe fn window(window: *mut std::ffi::c_void, width: i32, height: i32) -> Result<Self> {
        let mut raw = ptr::null_mut();
        check(unsafe { ffi::anr_surface_window(window, width, height, &mut raw) })?;
        Ok(Self { raw, size: (width, height) })
    }

    /// # Safety
    /// `surface` must be a wl_surface of the wl_display `display`, and both must live longer than this.
    #[cfg(target_os = "linux")]
    pub unsafe fn wayland(
        display: *mut std::ffi::c_void,
        surface: *mut std::ffi::c_void,
        width: i32,
        height: i32,
    ) -> Result<Self> {
        let mut raw = ptr::null_mut();
        check(unsafe { ffi::anr_surface_wayland(display, surface, width, height, &mut raw) })?;
        Ok(Self { raw, size: (width, height) })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { ffi::anr_surface_destroy(&mut self.raw) };
    }
}

pub struct Renderer {
    context: *mut ffi::Context,
    // After the context, which has to go first. See `drop`.
    surface: Surface,
    /// The generation of each actor on show.
    actors: HashMap<u64, u64>,
    loads: u64,
}

impl Renderer {
    pub fn new(surface: Surface, catalog: &Path) -> Result<Self> {
        let version = unsafe { ffi::anr_version() };
        if version != ffi::VERSION {
            return Err(Error::Refused(format!("this is version {version} of the interface")));
        }
        let catalog = catalog.to_str().ok_or_else(|| Error::Refused("the path of the catalog is not UTF-8".into()))?;
        let mut context = ptr::null_mut();
        check(unsafe { ffi::anr_create(surface.raw, catalog.into(), &mut context) })?;
        Ok(Self { context, surface, actors: HashMap::new(), loads: 0 })
    }

    /// The size of the surface, in physical pixels.
    pub fn size(&self) -> (i32, i32) {
        self.surface.size
    }

    pub fn resize(&mut self, width: i32, height: i32) -> Result {
        if self.surface.size != (width, height) {
            check(unsafe { ffi::anr_surface_resize(self.surface.raw, width, height) })?;
            self.surface.size = (width, height);
        }
        Ok(())
    }

    /// Shows `character` as `actor`, a number the caller picks. It starts anew, also when the actor was there before.
    pub fn load(&mut self, actor: u64, character: &str) -> Result {
        self.loads += 1;
        check(unsafe { ffi::anr_load(self.context, actor, self.loads, character.into()) })?;
        self.actors.insert(actor, self.loads);
        Ok(())
    }

    pub fn unload(&mut self, actor: u64) {
        if let Some(generation) = self.actors.remove(&actor) {
            unsafe { ffi::anr_unload(self.context, actor, generation) };
        }
    }

    pub fn set_activity(&mut self, actor: u64, activity: &str) -> Result {
        self.apply(actor, ffi::ACTIVITY, activity, "")
    }

    pub fn play(&mut self, actor: u64, motion: &str) -> Result {
        self.apply(actor, ffi::PLAY, motion, "")
    }

    /// Shows a feeling once, from 0 to 1 strong, with a motion that Ambit picks. Under reduced motion there may be nothing to
    /// be seen of it.
    pub fn react(&mut self, actor: u64, reaction: Reaction, strength: f64) -> Result {
        let generation = self.generation(actor)?;
        check(unsafe { ffi::anr_react(self.context, actor, generation, reaction as u32, strength) })
    }

    /// Turns an actor, in degrees to the right of the picture (up to 45) and down (up to 15). It stays so whatever it plays.
    pub fn face(&mut self, actor: u64, yaw: f64, pitch: f64) -> Result {
        let generation = self.generation(actor)?;
        // Ambit refuses more, and it is better to look a little less far than not to be there.
        let (yaw, pitch) = (yaw.clamp(-45.0, 45.0), pitch.clamp(-15.0, 15.0));
        check(unsafe { ffi::anr_face(self.context, actor, generation, yaw, pitch) })
    }

    /// Tilts an actor about its middle, in degrees and clockwise (up to 45), and stretches its height (0.5 to 1.3). It is
    /// there at once and stays, on top of whatever it plays, but not under reduced motion.
    pub fn bend(&mut self, actor: u64, roll: f64, stretch: f64) -> Result {
        let generation = self.generation(actor)?;
        let (roll, stretch) = (roll.clamp(-45.0, 45.0), stretch.clamp(0.5, 1.3));
        check(unsafe { ffi::anr_bend(self.context, actor, generation, roll, stretch) })
    }

    /// Has an actor cast a shadow until the next call. A new one casts none.
    pub fn cast(&mut self, actor: u64, shadow: &Shadow) -> Result {
        let generation = self.generation(actor)?;
        let Shadow { shift, blur, opacity, ground } = *shadow;
        let shadow = ffi::Shadow {
            x: shift.0,
            y: shift.1,
            blur: blur.clamp(0.0, 64.0),
            opacity,
            ground_x: ground.middle.0,
            ground_y: ground.middle.1,
            ground_w: ground.half.0,
            ground_h: ground.half.1,
            ground_opacity: ground.opacity,
        };
        check(unsafe { ffi::anr_cast(self.context, actor, generation, &shadow) })
    }

    /// Holds an expression that the character names, or `eyelids`, from 0 to 1. None lets go of it.
    pub fn express(&mut self, actor: u64, expression: &str, weight: Option<f64>) -> Result {
        let generation = self.generation(actor)?;
        let weight = weight.unwrap_or(-1.0);
        check(unsafe { ffi::anr_express(self.context, actor, generation, expression.into(), weight) })
    }

    /// Gives an actor the whole look of `preset`, the JSON of an appearance of version 2. What the preset leaves out is as
    /// it was after [`Self::load`]. When something in it is not in the catalog, nothing changes. This reads files.
    pub fn dress(&mut self, actor: u64, preset: &str) -> Result {
        let generation = self.generation(actor)?;
        check(unsafe { ffi::anr_dress(self.context, actor, generation, preset.into()) })
    }

    /// Puts on an accessory of the catalog, in the slot that it names itself.
    pub fn equip(&mut self, actor: u64, accessory: &str) -> Result {
        self.apply(actor, ffi::EQUIP, accessory, "")
    }

    pub fn take_off(&mut self, actor: u64, slot: &str) -> Result {
        self.apply(actor, ffi::REMOVE, "", slot)
    }

    /// Whether it does something of its own while nothing is played.
    pub fn set_gestures(&mut self, actor: u64, gestures: bool) -> Result {
        self.apply(actor, ffi::GESTURES, if gestures { "on" } else { "off" }, "")
    }

    pub fn set_reduced_motion(&mut self, actor: u64, reduced: bool) -> Result {
        self.apply(actor, ffi::REDUCED_MOTION, if reduced { "on" } else { "off" }, "")
    }

    fn apply(&mut self, actor: u64, kind: u32, key: &str, slot: &str) -> Result {
        let generation = self.generation(actor)?;
        check(unsafe { ffi::anr_apply(self.context, actor, generation, kind, key.into(), slot.into()) })
    }

    fn generation(&self, actor: u64) -> Result<u64> {
        self.actors.get(&actor).copied().ok_or_else(|| Error::Refused(format!("there is no actor {actor}")))
    }

    /// Moves the placed actors on by `step` and draws them, the last one in front.
    pub fn frame(&mut self, placements: &[(u64, Rect)], step: Duration) -> Result {
        let placements = placements
            .iter()
            .map(|&(actor, Rect { x, y, width: w, height: h })| {
                Ok(ffi::Placement { actor, generation: self.generation(actor)?, x, y, w, h })
            })
            .collect::<Result<Vec<_>>>()?;
        check(unsafe { ffi::anr_frame(self.context, placements.as_ptr(), placements.len(), step.as_secs_f64()) })
    }

    /// The last picture of an offscreen surface: RGBA with premultiplied alpha, top row first.
    pub fn read(&self) -> Result<Vec<u8>> {
        let (width, height) = self.surface.size;
        let mut picture = vec![0; width as usize * height as usize * 4];
        check(unsafe { ffi::anr_surface_read(self.surface.raw, picture.as_mut_ptr(), picture.len()) })?;
        Ok(picture)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { ffi::anr_destroy(&mut self.context) };
    }
}
