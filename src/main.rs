//! PixelPerch for Linux (Wayland): a pure-Rust Dynamic Island notch.

mod app;
mod config;
mod curves;
mod mpris;
mod niri;
mod painter;
mod panels;
mod shoulder;
mod spring;
mod wayland;

use std::process::Command;

use crate::config::Config;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("pixelperch {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("PixelPerch - Dynamic Island for Linux Wayland");
        println!("Config: {}", Config::config_path().display());
        println!(
            "Flags:\n  --settings      Launch GTK4 Settings app\n  -V, --version   Print version\n  -h, --help      Print help"
        );
        return;
    }

    if args.iter().any(|a| a == "--settings") {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let sibling = dir.join("pixelperch-settings");
                if sibling.exists() && Command::new(&sibling).spawn().is_ok() {
                    return;
                }
            }
        }
        if Command::new("pixelperch-settings").spawn().is_ok() {
            return;
        }
        eprintln!("pixelperch-settings binary not found. Build with: cargo build --release --workspace");
        std::process::exit(1);
    }

    let cfg = Config::load();
    if let Err(err) = wayland::run(cfg) {
        eprintln!("pixelperch error: {err}");
        std::process::exit(1);
    }
}
