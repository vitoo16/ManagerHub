//! Build script for `managerhub-desktop-native`:
//! 1. Publishes `MANAGERHUB_GIT_SHA` for the in-app About & Diagnostic Export dialogs.
//! 2. On Windows MSVC, compiles `assets/brand/app.rc` via Windows SDK `rc.exe` and links
//!    the multi-resolution Tactical Crest icon (`icon.ico`) + `VS_VERSION_INFO` into the `.exe`.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/brand/app.rc");
    println!("cargo:rerun-if-changed=assets/brand/icon.ico");
    println!("cargo:rerun-if-changed=../../.git/HEAD");

    let git_sha = Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "dev".to_owned());
    println!("cargo:rustc-env=MANAGERHUB_GIT_SHA={git_sha}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Reserve an 8 MiB main-thread stack on Windows (matching macOS/Linux & Zed/GPUI)
        // so deep GPUI element trees + taffy layout never overflow Windows' 1 MiB default.
        println!("cargo:rustc-link-arg-bin=managerhub-desktop-native=/STACK:8388608");
        embed_windows_resources();
    }
}

fn embed_windows_resources() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = manifest_dir.join("assets").join("brand").join("app.rc");
    let res_file = out_dir.join("managerhub_brand.res");

    let Some(rc_exe) = find_rc_exe() else {
        println!(
            "cargo:warning=Windows SDK rc.exe not found; managerhub-desktop-native.exe will build without embedded icon/version resource"
        );
        return;
    };

    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    match status {
        Ok(s) if s.success() && res_file.exists() => {
            println!(
                "cargo:rustc-link-arg-bin=managerhub-desktop-native={}",
                res_file.display()
            );
        }
        Ok(s) => {
            panic!(
                "rc.exe failed with exit status {s} compiling {}",
                rc_file.display()
            );
        }
        Err(err) => {
            panic!("Failed to execute {}: {err}", rc_exe.display());
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(explicit) = env::var("RC") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
