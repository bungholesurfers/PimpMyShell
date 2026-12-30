//! Twaterama: every TV on the taskbar flown out into a dark void that fills the displays, to watch them big, one at a time or
//! all together. The desktop fades to black behind them as they go, and they fly back down onto their sets when it's left.
//!
//! All of it is Windows' compositor's: a window over every display with nothing of its own drawn in it, the scene hung on it as
//! visuals, and every move an animation the compositor plays by itself. The streams' pictures are their players' own surfaces,
//! shown as they are: nothing of a stream's goes through this process.
//!
//! `pms-twaterama --film <out.mp4>` films it on stand-ins for streams, off screen, for seeing how it moves (film.rs); and
//! `pms-twaterama --live --film-to <out.mp4> --stand-ins` films the window itself, its bar and all, as it's told by lines typed in
//! on its stdin, on stand-ins (window.rs).
//!
//! `pms-twaterama --pimper` is another window of the TVs': the Media Pimper in one of its own (pimper.rs).
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod about;
mod bar;
mod button;
mod film;
mod ink;
mod layout;
mod pimper;
mod stage;
mod window;

use windows::System::DispatcherQueueController;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions, RO_INIT_SINGLETHREADED, RoInitialize};

pub type R<T> = Result<T, String>;

pub fn w(e: windows_core::Error) -> String {
    e.message().to_string()
}

/// The compositor wants a dispatcher queue on the thread it's made on: this thread's, for as long as it's kept.
pub fn queue() -> R<DispatcherQueueController> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.map_err(w)?;
    let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
    unsafe { CreateDispatcherQueueController(options) }.map_err(w)
}

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(path) = args.iter().position(|a| a == "--ffmpeg").and_then(|i| args.get(i + 1)) {
        let _ = film::FFMPEG.set(path.clone());
    }
    let done = match args.first().map(String::as_str) {
        Some("--film") => film::run(&args[1..]),
        Some("--live") => {
            let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
            window::run(after("--film-to").cloned(), args.iter().any(|a| a == "--stand-ins"), after("--hold").and_then(|h| h.parse().ok()), args.iter().position(|a| a == "--away").and_then(|i| Some((args.get(i + 1)?.parse().ok()?, args.get(i + 2)?.parse().ok()?))))
        }
        Some("--pimper") => pimper::run().inspect_err(|e| window::say(&format!("note {e}"))),
        _ => Err("Twaterama is started by PimpMyShell".into()),
    };
    if let Err(e) = done {
        eprintln!("Twaterama: {e}");
        std::process::exit(1);
    }
}
