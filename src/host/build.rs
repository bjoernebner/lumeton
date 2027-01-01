//! Names the Windows exe. The task manager shows this name, and without one the file name.

use std::{env, io};

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    // Not `cfg(windows)`, which asks for the system that builds.
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        winresource::WindowsResource::new()
            .set("FileDescription", "Lumeton")
            .set("ProductName", "Lumeton")
            .compile()?;
    }
    Ok(())
}
