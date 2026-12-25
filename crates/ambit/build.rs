//! Builds the renderer from vendor/ambit. Without it, this crate can be checked but not linked, which is enough for
//! `cargo clippy` where the private repository cannot be read.

use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ambit)");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/ambit");
    println!("cargo:rustc-env=AMBIT_CATALOG={}", source.join("3Dmodels/catalog.json").display());
    let library = source.join("runtime/crates/ambit-native/Cargo.toml");
    println!("cargo:rerun-if-changed={}", source.join("runtime/Cargo.lock").display());
    println!("cargo:rerun-if-changed={}", source.join("runtime/crates").display());
    if !library.exists() {
        println!(
            "cargo:warning=vendor/ambit is missing, so nothing that draws with it can be linked. Run `pnpm ambit`."
        );
        return;
    }
    println!("cargo:rustc-cfg=ambit");

    // Always optimized: a debug build of the app would otherwise use far more of the CPU. It is a build of its own and not a
    // dependency, because Cargo would then need vendor/ambit even to check the rest of the workspace.
    let target = env::var("TARGET").unwrap();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("ambit");
    let built = Command::new(env::var("CARGO").unwrap())
        .args(["rustc", "--release", "--locked", "--crate-type", "staticlib", "--target", &target, "--manifest-path"])
        .arg(library)
        .arg("--target-dir")
        .arg(&out)
        // Otherwise `cargo clippy` would check it instead of building it.
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        // Keeps the standard library in objects of its own. They are the same as those of the app, so the linker leaves them
        // out. Mixed into the others, they would be there twice.
        .env("CARGO_PROFILE_RELEASE_LTO", "off")
        .status()
        .unwrap();
    assert!(built.success(), "vendor/ambit could not be built");
    println!("cargo:rustc-link-search=native={}", out.join(target).join("release").display());
    println!("cargo:rustc-link-lib=static=ambit_native");

    // What wgpu needs from the system. The standard library is already there.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        for framework in ["Metal", "QuartzCore", "CoreGraphics", "CoreFoundation", "Foundation"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rustc-link-lib=objc");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        for library in ["user32", "gdi32", "ole32", "oleaut32", "opengl32"] {
            println!("cargo:rustc-link-lib={library}");
        }
    }
}
