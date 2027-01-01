//! `ambit_renderer.h`, version 1.

use std::ffi::c_char;

#[repr(C)]
pub struct Context {
    _private: [u8; 0],
}

#[repr(C)]
pub struct Surface {
    _private: [u8; 0],
}

pub const VERSION: u32 = 1;

pub const OK: i32 = 0;
pub const UNSUPPORTED: i32 = 3;
pub const BLOCKED: i32 = 4;
pub const GPU_ERROR: i32 = 5;
pub const NO_TARGET: i32 = 6;

pub const ACTIVITY: u32 = 1;
pub const PLAY: u32 = 2;
pub const EQUIP: u32 = 3;
pub const REMOVE: u32 = 4;
pub const REDUCED_MOTION: u32 = 5;
pub const GESTURES: u32 = 6;

#[repr(C)]
pub struct Str {
    pub ptr: *const c_char,
    pub len: usize,
}

impl From<&str> for Str {
    fn from(s: &str) -> Self {
        Self { ptr: s.as_ptr().cast(), len: s.len() }
    }
}

#[repr(C)]
pub struct Placement {
    pub actor: u64,
    pub generation: u64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[repr(C)]
pub struct Shadow {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub opacity: f64,
    pub ground_x: f64,
    pub ground_y: f64,
    pub ground_w: f64,
    pub ground_h: f64,
    pub ground_opacity: f64,
}

unsafe extern "C" {
    pub fn anr_version() -> u32;
    pub fn anr_get_error(out: *mut c_char, capacity: usize, required: *mut usize) -> i32;

    #[cfg(target_os = "macos")]
    pub fn anr_surface_metal(layer: *mut std::ffi::c_void, width: i32, height: i32, out: *mut *mut Surface) -> i32;
    #[cfg(target_os = "windows")]
    pub fn anr_surface_window(hwnd: *mut std::ffi::c_void, width: i32, height: i32, out: *mut *mut Surface) -> i32;
    #[cfg(target_os = "linux")]
    pub fn anr_surface_wayland(
        display: *mut std::ffi::c_void,
        surface: *mut std::ffi::c_void,
        width: i32,
        height: i32,
        out: *mut *mut Surface,
    ) -> i32;
    pub fn anr_surface_offscreen(width: i32, height: i32, out: *mut *mut Surface) -> i32;
    pub fn anr_surface_resize(surface: *mut Surface, width: i32, height: i32) -> i32;
    pub fn anr_surface_read(surface: *mut Surface, out: *mut u8, size: usize) -> i32;
    pub fn anr_surface_destroy(surface: *mut *mut Surface) -> i32;

    pub fn anr_create(surface: *mut Surface, catalog: Str, out: *mut *mut Context) -> i32;
    pub fn anr_load(ctx: *mut Context, actor: u64, generation: u64, key: Str) -> i32;
    pub fn anr_dress(ctx: *mut Context, actor: u64, generation: u64, preset: Str) -> i32;
    pub fn anr_apply(ctx: *mut Context, actor: u64, generation: u64, kind: u32, key: Str, slot: Str) -> i32;
    pub fn anr_face(ctx: *mut Context, actor: u64, generation: u64, yaw: f64, pitch: f64) -> i32;
    pub fn anr_bend(ctx: *mut Context, actor: u64, generation: u64, roll: f64, stretch: f64) -> i32;
    pub fn anr_cast(ctx: *mut Context, actor: u64, generation: u64, shadow: *const Shadow) -> i32;
    pub fn anr_express(ctx: *mut Context, actor: u64, generation: u64, key: Str, weight: f64) -> i32;
    pub fn anr_react(ctx: *mut Context, actor: u64, generation: u64, reaction: u32, strength: f64) -> i32;
    pub fn anr_frame(ctx: *mut Context, placements: *const Placement, count: usize, dt: f64) -> i32;
    pub fn anr_unload(ctx: *mut Context, actor: u64, generation: u64);
    pub fn anr_destroy(ctx: *mut *mut Context);
}

// What the C compiler makes of the same structs on every system the app runs on.
const _: () = {
    assert!(size_of::<Str>() == 16);
    assert!(size_of::<Placement>() == 32);
    assert!(size_of::<Shadow>() == 72);
    assert!(std::mem::offset_of!(Placement, x) == 16 && std::mem::offset_of!(Placement, h) == 28);
};
