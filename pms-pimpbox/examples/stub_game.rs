//! A stand-in for a game, for the console's tests (main.rs's): it speaks the link as LINK.md
//! writes it down, and does nothing else. Built with the tests (`cargo test` builds examples), never shipped. Started as ROCK is:
//!
//!   stub_game --data <folder> --save <folder> --pictures <handle> --attract --seed <n>
//!
//! it puts up pictures of one color, a new one each, 30 a second while it's awake, at 640x400, or at 320x200 if its data
//! folder holds a file `software` or it's told `--gl software` (as ROCK on GDI Generic); says the words ROCK says; writes
//! `stub.txt` in its saves folder; falls over when it's sent a `q` going down, saying so first; falls over as it starts with
//! "the card" (exit code 0xC0000005, as a driver's crash) if its data folder holds a file `falls-on-card`, and isn't told
//! software; and ends when its stdin closes. Started as POOM is
//! (`stub_game <iwad> <pictures> [demo...]`), it puts up POOM's 640x400 and says which of its demos it's showing.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use poom::link::{Pictures, Said};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|at| args.get(at + 1)).cloned();
    let rock = args.get(1).is_some_and(|a| a.starts_with("--"));
    let (handle, size) = if rock {
        let (Some(data), Some(save), Some(handle)) = (value("--data"), value("--save"), value("--pictures")) else {
            eprintln!("pms-rock: no --data, --save or --pictures");
            std::process::exit(2);
        };
        if !Path::new(&data).is_dir() || value("--seed").and_then(|s| s.parse::<u32>().ok()).is_none() || !args.iter().any(|a| a == "--attract") {
            eprintln!("pms-rock: not started as the interface says");
            std::process::exit(2);
        }
        if std::fs::write(Path::new(&save).join("stub.txt"), "saved").is_err() {
            eprintln!("pms-rock: its saves folder can't be written");
            std::process::exit(4);
        }
        let told = value("--gl").is_some_and(|gl| gl == "software");
        let software = told || Path::new(&data).join("software").is_file();
        if software {
            eprintln!("pms-rock: software, because {}", if told { "it was told to (--gl software)" } else { "there's no graphics card's OpenGL to be had here" });
        } else {
            eprintln!("pms-rock: trying gpu");
        }
        let size = if software { (320, 200) } else { (640, 400) };
        eprintln!("pms-rock: drawing {} {}x{}", if software { "software" } else { "gpu" }, size.0, size.1);
        eprintln!("pms-rock: OpenGL {}", if software { "1.1, from Microsoft: Windows' own" } else { "4.6, from a stub: into a framebuffer object" });
        if !software && Path::new(&data).join("falls-on-card").is_file() {
            // Its words are out before it goes, as a driver that falls over at the first frame leaves them.
            std::thread::sleep(Duration::from_millis(100));
            std::process::exit(0xC000_0005_u32 as i32);
        }
        (handle, size)
    } else {
        let (Some(iwad), Some(handle)) = (args.get(1), args.get(2)) else { std::process::exit(2) };
        if !Path::new(iwad).is_file() {
            std::process::exit(2);
        }
        (handle.clone(), (640, 400))
    };
    let Some(pictures) = handle.parse().ok().and_then(|h| Pictures::from_handle(h).ok()) else {
        eprintln!("pms-rock: no pictures");
        std::process::exit(5);
    };
    eprintln!("something it says that's no word of the console's");
    let (to, said) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut from = std::io::stdin().lock();
        let mut bytes = [0u8; 8];
        while from.read_exact(&mut bytes).is_ok() {
            if let Some(said) = Said::unpack(bytes)
                && to.send(said).is_err()
            {
                break;
            }
        }
        if rock {
            eprintln!("pms-rock: stdin closed: the game ends");
        }
        std::process::exit(0);
    });
    let (mut resting, mut frame, mut racing) = (true, 0u32, false);
    loop {
        if resting {
            match said.recv() {
                Ok(Said::Wake) => resting = false,
                Ok(_) => {}
                Err(_) => std::process::exit(0),
            }
            continue;
        }
        for s in said.try_iter() {
            match s {
                Said::Rest => resting = true,
                Said::Key { down: true, key: b'q' } => {
                    eprintln!("pms-rock: falling over on purpose");
                    std::process::exit(3);
                }
                _ => {}
            }
        }
        if resting {
            continue;
        }
        frame += 1;
        pictures.put_sized(&vec![frame; size.0 * size.1], size);
        if rock && !racing {
            racing = true;
            eprintln!("pms-rock: racing");
        }
        if !rock && frame == 1 {
            eprintln!("pms-poom: showing demo 0");
        }
        if rock && frame % 30 == 0 {
            eprintln!("pms-rock: attract: shown {}", frame / 30);
        }
        std::thread::sleep(Duration::from_millis(33));
    }
}
