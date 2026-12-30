#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod clips;
mod codex;
mod dock;
mod spaces;
mod dot;
mod drop;
mod guard;
mod icons;
mod input;
mod jobs;
mod language;
mod layout;
mod native_banners;
mod overlay;
mod pick;
mod preview;
mod render;
mod search;
mod state;
mod surface;
mod take;
mod tools;
mod transfer;
mod background;
mod updates;
mod ui;
mod uia;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "Vela Shell [--preview [live] [light] | --shell | --quit | --restore | --check-update | --export-settings FILE.vela | --version]";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version" | "--check-update" | "--export-settings") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language());
    match first {
        "" | "--preview" | "--try" | "--bench" => {
            let live = first == "--preview" && args.iter().any(|a| a == "live");
            if let Err(e) = preview::run(first == "--bench", args.iter().any(|a| a == "light"), live) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--shell" => {
            guard::require_free_shell();
            run(updates::after_install(arg(1)));
        }
        "--check-shell" => guard::require_free_shell(),
        "--export-settings" => {
            if let Err(e) = transfer::export_saved(std::path::Path::new(arg(1))) {
                eprintln!("{e}");
                std::process::exit(8);
            }
        }
        "--check-update" => match updates::check(true) {
            Ok(()) => println!("Release verified"),
            Err(e) => { eprintln!("{e}"); std::process::exit(7); }
        },
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        taskbar::PLACE => taskbar::place(&args[1..]),
        "--restore" => {
            guard::require_free_shell();
            if !guard::alone() { std::process::exit(4); }
            native_banners::sync(&[]);
            taskbar::restore();
            if taskbar::hidden() { std::process::exit(5); }
        }
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                if !guard::ended(pid, Duration::from_secs(10)) { std::process::exit(4); }
            }
        }
        "--version" => println!("{} {}", smooth_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn run(updated: bool) {
    let since = Instant::now();
    while !guard::alone() {
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let how = app::Run { updated, ..Default::default() };
    taskbar::give_back(PATIENCE);
    if !guard::start() { std::process::exit(6); }
    native_banners::sync(&[]);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            eprintln!("{e}");
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
