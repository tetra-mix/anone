//! Builds the renderer from vendor/ambit. Without it, this crate can be checked but not linked, which is enough for
//! `cargo clippy` where the private repository cannot be read.

use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ambit)");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/ambit");
    println!("cargo:rustc-env=AMBIT_CATALOG={}", source.join("3Dmodels/catalog.json").display());
    let runtime = source.join("runtime/cpp");
    println!("cargo:rerun-if-changed={}", runtime.display());
    if !runtime.exists() {
        println!(
            "cargo:warning=vendor/ambit is missing, so nothing that draws with it can be linked. Run `pnpm ambit`."
        );
        return;
    }
    println!("cargo:rustc-cfg=ambit");

    // Always optimized: a debug build of the app would otherwise use far more of the CPU.
    let built = cmake::Config::new(runtime)
        .profile("Release")
        .define("AMBIT_SHARED", "OFF")
        .define("AMBIT_RENDERER", "ON")
        .build_target("ambit_renderer")
        .build()
        .join("build");
    println!("cargo:rustc-link-search=native={}", built.display());
    // Where Visual Studio puts it.
    println!("cargo:rustc-link-search=native={}", built.join("Release").display());
    println!("cargo:rustc-link-lib=static=ambit_renderer");

    let (libraries, frameworks): (&[&str], &[&str]) = match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => (&["c++"], &["Metal", "QuartzCore", "CoreGraphics", "Foundation"]),
        Ok("windows") => (&["d3d11", "dxgi", "dxguid", "dcomp", "d3dcompiler"], &[]),
        _ => (&["stdc++", "GL", "EGL"], &[]),
    };
    for library in libraries {
        println!("cargo:rustc-link-lib={library}");
    }
    for framework in frameworks {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
