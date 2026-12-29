//! Gives the program its icon, version and manifest.

use std::{env, process::Command};

/// The window "About the program" is painted by the same hand as the installers. A copy: it comes from the common part of all the programs.
const CARD: &str = "src/dash";

fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed={CARD}");
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let out = format!("{}/res.o", env::var("OUT_DIR").unwrap());
    let tool = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let done = Command::new(tool).current_dir("res").args(["--codepage=65001", "-O", "coff", "synq.rc", "-o", &out]).status();
    assert!(done.is_ok_and(|s| s.success()), "windres is needed to build the program");
    println!("cargo:rustc-link-arg-bins={out}");

    let card = format!("{}/about.o", env::var("OUT_DIR").unwrap());
    let tool = env::var("CXX_WIN64").unwrap_or_else(|_| "x86_64-w64-mingw32-g++".into());
    let how = [
        "-std=c++17", "-Os", "-ffast-math", "-fno-exceptions", "-fno-rtti", "-fno-threadsafe-statics", "-fno-asynchronous-unwind-tables",
        "-ffunction-sections", "-fdata-sections", "-Wno-mismatched-new-delete", "-c",
    ];
    let done = Command::new(tool).args(how).args([&format!("{CARD}/about.cpp"), "-o", &card]).status();
    assert!(done.is_ok_and(|s| s.success()), "a C++ compiler is needed to build the program");
    println!("cargo:rustc-link-arg-bins={card}");
    println!("cargo:rustc-link-arg-bins=-Wl,--gc-sections");
    for lib in ["gdi32", "shell32", "user32", "kernel32", "mingwex", "msvcrt"] {
        println!("cargo:rustc-link-arg-bins=-l{lib}");
    }
}
