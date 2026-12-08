//! The PC inside the PimpStar box, on the pop-out: its own screen, in VGA text mode, 80 letters by 25 rows of the console's font
//! (vga.rs) in the sixteen colors a card had, as the box put it out when it crashed: the BIOS's POST, PimpBSD's loader, its menu
//! with the PIMPBOX's hat where PimpBSD had its daemon, and the kernel's lines and rc's scrolling by. The set draws the same as
//! lines of dots (pimpcast.rs), from the same clock: the same lines come out at the same moments (`told`, `post_shown`), only
//! here they can be read. Like the set's, they're the machine's own output, in English.
//!
//! It's the PC's own screen, not a channel's graphics: 640 by 400, the box's screen's whole width and black above and below, as a
//! VGA card's text mode was, each letter's cell eight pixels wide; so a TV's overscan takes its first and last columns, as it took
//! a PC's, where the channel's own words keep to its safe areas (safe.rs). A screen's drawn as letters in cells, and only the cells
//! that changed since the last are drawn again.

use super::pic::{Pic, Rect, Rgb};
use super::sans::{Face, cursive};
use super::vga::VGA;
use super::{DMESG, KERNEL, LOADER, LOADER_LINES, MENU, PROBES, hash2, post_shown, told};

pub(super) const COLS: usize = 80;
pub(super) const ROWS: usize = 25;
const CW: usize = 8;
const CH: usize = 16;
/// Where the console's top left corner is on the box's screen: 640 by 400 across all of its 640 by 480, in the middle of its height.
pub(super) const AT: (usize, usize) = (0, 40);
const _: () = assert!(AT.0 + COLS * CW <= super::FEED_W && AT.1 + ROWS * CH <= super::FEED_H && 2 * AT.1 + ROWS * CH == super::FEED_H);

/// The card's sixteen colors.
const PALETTE: [Rgb; 16] = [
    [0, 0, 0],
    [0, 0, 170],
    [0, 170, 0],
    [0, 170, 170],
    [170, 0, 0],
    [170, 0, 170],
    [170, 85, 0],
    [170, 170, 170],
    [85, 85, 85],
    [85, 85, 255],
    [85, 255, 85],
    [85, 255, 255],
    [255, 85, 85],
    [255, 85, 255],
    [255, 255, 85],
    [255, 255, 255],
];
const GRAY: u8 = 7;
const WHITE: u8 = 15;
const CYAN: u8 = 11;
const YELLOW: u8 = 14;
const PINK: u8 = 13;
const MAGENTA: u8 = 5;
const LIGHT_RED: u8 = 12;
const BLUE: u8 = 1;
const RED: u8 = 4;
const BROWN: u8 = 6;

/// How long the cursor's on, then off, in ms: as a card blinked it, every sixteen frames of its sixty.
const BLINK: i64 = 267;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Cell {
    ch: char,
    fg: u8,
    bg: u8,
    /// The cursor's under it, showing.
    cursor: bool,
}

const BLANK: Cell = Cell { ch: ' ', fg: GRAY, bg: 0, cursor: false };

/// Which of the box's pictures the screen has on it besides its letters: the BIOS's two logos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    None,
    Bios,
}

/// A screen of the console: its letters, and its pictures.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Screen {
    cells: Vec<Cell>,
    art: Art,
}

impl Screen {
    fn new() -> Screen {
        Screen { cells: vec![BLANK; COLS * ROWS], art: Art::None }
    }

    fn put(&mut self, col: usize, row: usize, text: &str, fg: u8) {
        if row >= ROWS {
            return;
        }
        for (i, ch) in text.chars().enumerate() {
            if col + i < COLS {
                self.cells[row * COLS + col + i] = Cell { ch, fg, bg: 0, cursor: false };
            }
        }
    }

    /// The cursor at (`col`, `row`), showing or not as the blink has it `ms` in.
    fn cursor(&mut self, col: usize, row: usize, ms: i64) {
        if col < COLS && row < ROWS && (ms / BLINK) % 2 == 0 {
            self.cells[row * COLS + col].cursor = true;
        }
    }

    /// Draws what's different from `was` (everything, if there's none) onto `p`, the feed; and returns the part of it that
    /// changed, if any did.
    pub fn paint(&self, p: &mut Pic, was: Option<&Screen>) -> Option<Rect> {
        if was.is_none_or(|w| w.art != self.art) {
            p.rect(0, 0, p.w as i32, p.h as i32, PALETTE[0]);
            for (i, cell) in self.cells.iter().enumerate() {
                letter(p, i % COLS, i / COLS, *cell);
            }
            if self.art == Art::Bios {
                bios_art(p);
            }
            return Some(Rect::new(0, 0, p.w, p.h));
        }
        let was = was?;
        let (mut c0, mut r0, mut c1, mut r1) = (COLS, ROWS, 0, 0);
        for (i, (now, then)) in self.cells.iter().zip(&was.cells).enumerate() {
            if now != then {
                let (c, r) = (i % COLS, i / COLS);
                letter(p, c, r, *now);
                (c0, r0, c1, r1) = (c0.min(c), r0.min(r), c1.max(c + 1), r1.max(r + 1));
            }
        }
        (c1 > c0).then(|| Rect::new(AT.0 + c0 * CW, AT.1 + r0 * CH, (c1 - c0) * CW, (r1 - r0) * CH))
    }

    /// The text of row `row`, without its trailing spaces.
    #[cfg(test)]
    pub fn row(&self, row: usize) -> String {
        self.cells[row * COLS..(row + 1) * COLS].iter().map(|c| c.ch).collect::<String>().trim_end().to_string()
    }

    /// Every color its letters are in, but blank ones'.
    #[cfg(test)]
    pub fn colors(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.cells.iter().filter(|c| c.ch != ' ').map(|c| c.fg).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

fn letter(p: &mut Pic, col: usize, row: usize, cell: Cell) {
    let (x, y) = ((AT.0 + col * CW) as i32, (AT.1 + row * CH) as i32);
    p.rect(x, y, CW as i32, CH as i32, PALETTE[cell.bg as usize & 15]);
    let color = PALETTE[cell.fg as usize & 15];
    VGA.letter(p, cell.ch, x, y, color);
    if cell.cursor {
        // An underline cursor, as the card's was: the cell's last two rows but one.
        p.rect(x, y + 13, CW as i32, 2, color);
    }
}

/// The BIOS's own badge, top left (a rosette with its tails), and the PimpStar, top right, as the BIOS drew them: in the card's
/// colors, a pixel at a time, with no edges smoothed.
fn bios_art(p: &mut Pic) {
    let (x0, y0) = (AT.0 as i32, AT.1 as i32);
    // The rosette, in the first three cells of the first three rows.
    for py in 0..46 {
        for px in 0..24 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let r = ((fx - 12.0).powi(2) + (fy - 13.0).powi(2)).sqrt();
            let tail = fy > 20.0 && ((fx - 8.0 + (fy - 20.0) * 0.32).abs() < 2.6 || (fx - 16.0 - (fy - 20.0) * 0.32).abs() < 2.6) && fy < 45.0 - (fx - 12.0).abs() * 0.15;
            let color = if r < 4.2 {
                Some(PALETTE[WHITE as usize])
            } else if r < 11.5 {
                // The rosette's petals: its edge scalloped.
                let a = (fy - 13.0).atan2(fx - 12.0);
                if r < 10.0 + (a * 8.0).cos() * 1.4 { Some(PALETTE[if r < 6.0 { CYAN } else { BLUE } as usize]) } else { None }
            } else if tail {
                Some(PALETTE[RED as usize])
            } else {
                None
            };
            if let Some(c) = color {
                p.set(x0 + px, y0 + py, c);
            }
        }
    }
    // The PimpStar: an arc swooping over its cursive to a star, as the logo of a certain program for saving energy did; in the
    // last eighteen cells of the first five rows.
    let (lx, ly, lw, lh) = (x0 + 62 * CW as i32, y0, 18 * CW as i32, 5 * CH as i32);
    let mut cover = vec![0f32; (lw * lh) as usize];
    let mut plot = |x: i32, y: i32, a: f32| {
        if x >= 0 && y >= 0 && x < lw && y < lh {
            let c = &mut cover[(y * lw + x) as usize];
            *c = c.max(a);
        }
    };
    // The arc: from under the start of the word up and over to the star, thick at its top.
    for i in 0..=200 {
        let t = i as f32 / 200.0;
        let a = std::f32::consts::PI * (1.05 - 0.78 * t);
        let (cx, cy, rx, ry) = (72.0, 60.0, 66.0, 54.0);
        let (x, y) = (cx + rx * a.cos(), cy - ry * a.sin());
        let half = 1.0 + 2.6 * (t * std::f32::consts::PI).sin();
        for dy in -4..=4 {
            for dx in -4..=4 {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d <= half {
                    plot(x.round() as i32 + dx, y.round() as i32 + dy, 1.0);
                }
            }
        }
    }
    let word = Face::new(26.0, 3.2).tracked(0.6).leaning(0.22);
    word.each(&cursive("pimpstar"), 10, 26, &mut plot);
    // The swash under it, joining the letters at their feet.
    for x in 8..122 {
        for t in 0..3 {
            plot(x, 54 + t, 1.0);
        }
    }
    for y in 0..lh {
        for x in 0..lw {
            if cover[(y * lw + x) as usize] >= 0.5 {
                p.set(lx + x, ly + y, PALETTE[CYAN as usize]);
            }
        }
    }
    // The star, five points, one up, at the end of the arc.
    let (sx, sy) = (128.0f32, 16.0f32);
    for y in 0..lh {
        for x in 0..lw {
            let (dx, dy) = (x as f32 + 0.5 - sx, sy - (y as f32 + 0.5));
            let k = ((dy.atan2(dx).to_degrees() - 90.0).rem_euclid(72.0) - 36.0).abs() / 36.0;
            if (dx * dx + dy * dy).sqrt() < 5.0 + 9.0 * k * k {
                p.set(lx + x, ly + y, PALETTE[YELLOW as usize]);
            }
        }
    }
}

/// The POST, `ms` into it: what the set's says (`post_shown`), as a BIOS of the day laid it out, with what else such a screen
/// said around it.
pub(super) fn post(ms: i64) -> Screen {
    let mut s = Screen::new();
    s.art = Art::Bios;
    let shown = post_shown(ms);
    s.put(4, 0, "PIMPWARD Modular BIOS v4.20PG, A PimpStar Ally", GRAY);
    s.put(4, 1, "Copyright (C) 1984-99, Pimpward Software, Inc.", GRAY);
    s.put(0, 3, "PIMPSTAR PS-69 BIOS Revision 0420 (The Hood)", GRAY);
    if shown.cpu {
        s.put(0, 5, "PIMP-II CPU at 420MHz", GRAY);
    }
    if let Some((found, ok)) = shown.memory {
        s.put(0, 6, &format!("Memory Test : {found:>6}K{}", if ok { " OK" } else { "" }), GRAY);
    }
    if shown.hdd {
        s.put(0, 8, "Pimpward Plug and Play BIOS Extension  v1.0A", GRAY);
        s.put(0, 9, "Copyright (C) 1999, Pimpward Software, Inc.", GRAY);
        s.put(3, 10, "Detecting HDD Primary Master   ... MACKDADDY 6.9G", GRAY);
        s.put(3, 11, "Detecting HDD Primary Slave    ... None", GRAY);
    }
    if shown.cd {
        s.put(3, 12, "Detecting HDD Secondary Master ... BLING-BLING 52X", GRAY);
        s.put(3, 13, "Detecting HDD Secondary Slave  ... None", GRAY);
    }
    s.put(0, 23, "Press DEL to PIMP IT, ALT+F2 to enter PIMPFLASH", GRAY);
    s.put(0, 24, "11/24/99-i69PX-PIMP-2A69KM4EC-00", GRAY);
    s
}

/// The loader's lines, before its menu: as many as the set's are out (`told`), the spinner turning on the last while it loads
/// the kernel.
const LOADER_SAYS: [&str; LOADER_LINES as usize] = [
    "Consoles: internal video/keyboard",
    "BIOS drive A: is disk0",
    "BIOS drive C: is disk1",
    "BIOS 639kB/65472kB available memory",
    "",
    "PimpBSD/i386 bootstrap loader, Revision 1.1",
    "(root@pimpstar.thehood, Fri Apr 20 04:20:00 PDT 2005)",
    "Loading /boot/defaults/loader.conf",
    "/boot/kernel/kernel text=0x24f1db data=0x3ad00+0x6c0c8 syms=[0x4+0x3a2f0]",
];

pub(super) fn loader(ms: i64) -> Screen {
    let mut s = Screen::new();
    let out = told(LOADER, ms * 3 / 2, LOADER_LINES) as usize;
    for (row, line) in LOADER_SAYS.iter().take(out).enumerate() {
        s.put(0, row, line, GRAY);
    }
    if out == LOADER_SAYS.len() {
        let spin = ['|', '/', '-', '\\'][(ms / 90) as usize % 4];
        let end = LOADER_SAYS[out - 1].len() + 1;
        s.put(end, out - 1, &spin.to_string(), GRAY);
    } else {
        s.cursor(0, out, ms);
    }
    s
}

/// The menu's box, its words and its countdown, where PimpBSD's loader put them; and the hat, in letters, where it had its daemon.
const MENU_SAYS: [(usize, usize, &str); 10] = [
    (13, 5, "Welcome to PimpBSD!"),
    (6, 8, "1. Boot PimpBSD [default]"),
    (6, 9, "2. Boot PimpBSD with ACPI disabled"),
    (6, 10, "3. Boot PimpBSD in Safe Mode"),
    (6, 11, "4. Boot PimpBSD in single user mode"),
    (6, 12, "5. Boot PimpBSD with verbose logging"),
    (6, 13, "6. Escape to loader prompt"),
    (6, 14, "7. Reboot"),
    (6, 18, "Select option, [Enter] for default"),
    (6, 19, "or [Space] to pause timer"),
];

/// The PIMPBOX's hat (the set has it in dots, `HAT_DOTS`), where PimpBSD's loader had its daemon: drawn in the console's half
/// blocks, a cell two of its dots tall, its top dot in the cell's color and its bottom one in the cell's background, as ANSI art
/// was. Its crown with its pinch and a glint (p, w), its band (g, b), the brim and its underside (p, d), and the feather tucked
/// in the band (f, F).
const HAT: [&str; 16] = [
    "..........................fff.",
    ".........................ffffF",
    "........................fffF..",
    ".......................ffF....",
    "......................ffF.....",
    "..........ppp...ppp..ffF......",
    ".........pppppwpppppfF........",
    "........ppppppppppppF.........",
    "........ppppppppppppF.........",
    "........pppppppppppFp.........",
    "........ggggggggggggbg........",
    "........bbbbbbbbbbbbbb........",
    "...pppppppppppppppppppppppp...",
    ".ppppwwpppppppppppppppppppppp.",
    "..dddddddddddddddddddddddddd..",
    "......dddddddddddddddddd......",
];
const HAT_AT: (usize, usize) = (46, 5);

/// The color a dot of the hat is, from the card's sixteen: None, no hat there.
fn hat_color(dot: u8) -> Option<u8> {
    Some(match dot {
        b'p' => PINK,
        b'w' => WHITE,
        b'd' => MAGENTA,
        b'g' => YELLOW,
        b'b' => BROWN,
        b'f' => LIGHT_RED,
        b'F' => RED,
        _ => return None,
    })
}

pub(super) fn menu(ms: i64) -> Screen {
    let mut s = Screen::new();
    // The box, in the card's lines.
    let (c0, r0, c1, r1) = (2, 2, 43, 22);
    for c in c0 + 1..c1 {
        s.put(c, r0, "─", GRAY);
        s.put(c, r1, "─", GRAY);
    }
    for r in r0 + 1..r1 {
        s.put(c0, r, "│", GRAY);
        s.put(c1, r, "│", GRAY);
    }
    s.put(c0, r0, "┌", GRAY);
    s.put(c1, r0, "┐", GRAY);
    s.put(c0, r1, "└", GRAY);
    s.put(c1, r1, "┘", GRAY);
    for (col, row, text) in MENU_SAYS {
        s.put(col, row, text, GRAY);
    }
    // The box is in a hurry: its whole countdown in the time the set shows its menu.
    let left = (3 - (ms - MENU).max(0) * 3 / (KERNEL - MENU)).max(1);
    s.put(32, 19, &left.to_string(), GRAY);
    s.cursor(33, 19, ms);
    for (row, pair) in HAT.chunks(2).enumerate() {
        for col in 0..pair[0].len() {
            let (top, foot) = (hat_color(pair[0].as_bytes()[col]), hat_color(pair[1].as_bytes()[col]));
            let (ch, fg, bg) = match (top, foot) {
                (None, None) => continue,
                (Some(t), Some(f)) if t == f => ('█', t, 0),
                (Some(t), f) => ('▀', t, f.unwrap_or(0)),
                (None, Some(f)) => ('▄', f, 0),
            };
            let at = (HAT_AT.1 + row) * COLS + HAT_AT.0 + col;
            s.cells[at] = Cell { ch, fg, bg, cursor: false };
        }
    }
    s
}

/// The kernel's own lines, as PimpBSD (FreeBSD 5.4 by a name of the box's own) put them out while it found the box's parts:
/// bright, as its console showed the kernel's.
const PROBED: [&str; PROBES as usize] = [
    "Copyright (c) 1992-2005 The PimpBSD Project.",
    "Copyright (c) 1979, 1980, 1983, 1986, 1988, 1989, 1991, 1992, 1993, 1994",
    "        The Regents of the University of California. All rights reserved.",
    "PimpBSD 5.4-RELEASE #0: Fri Apr 20 04:20:00 PDT 2005",
    "    root@pimpstar.thehood:/usr/obj/usr/src/sys/PIMPSTAR",
    "Timecounter \"i8254\" frequency 1193182 Hz quality 0",
    "CPU: Pimp-II (420.69-MHz 686-class CPU)",
    "  Origin = \"GenuinePimp\"  Id = 0x652  Stepping = 2",
    "  Features=0x183f9ff<FPU,VME,DE,PSE,TSC,MSR,PAE,MCE,CX8,SEP,MTRR,PGE,CMOV,MMX>",
    "real memory  = 67108864 (64 MB)",
    "avail memory = 59768832 (57 MB)",
    "npx0: [FAST]",
    "npx0: <math processor> on motherboard",
    "npx0: INT 16 interface",
    "acpi0: <PIMPWD PS-69> on motherboard",
    "acpi0: Power Button (fixed)",
    "Timecounter \"ACPI-safe\" frequency 3579545 Hz quality 1000",
    "acpi_timer0: <24-bit timer at 3.579545MHz> port 0x4008-0x400b on acpi0",
    "cpu0: <ACPI CPU> on acpi0",
    "pcib0: <ACPI Host-PCI bridge> port 0xcf8-0xcff on acpi0",
    "pci0: <ACPI PCI bus> on pcib0",
    "agp0: <Pimp 69BX host to PCI bridge> mem 0xe0000000-0xe3ffffff on pci0",
    "pcib1: <PCI-PCI bridge> at device 1.0 on pci0",
    "pci1: <PCI bus> on pcib1",
    "drm0: <PimpForce2 MX/400> port 0xc000-0xc07f mem 0xe4000000-0xe7ffffff on pci1",
    "isab0: <PCI-ISA bridge> at device 7.0 on pci0",
    "isa0: <ISA bus> on isab0",
    "atapci0: <Pimp PIIX4 UDMA33 controller> port 0xf000-0xf00f at device 7.1 on pci0",
    "ata0: channel #0 on atapci0",
    "ata1: channel #1 on atapci0",
    "uhci0: <Pimp PIIX4 USB> port 0xd000-0xd01f irq 9 at device 7.2 on pci0",
    "usb0: <Pimp PIIX4 USB> on uhci0",
    "usb0: USB revision 1.0",
    "uhub0: Pimp UHCI root hub, class 9/0, rev 1.00/1.00, addr 1",
    "uhub0: 2 ports with 2 removable, self powered",
    "pci0: <bridge, PCI-unknown> at device 7.3 (no driver attached)",
    "ed0: <NE2000 PCI Ethernet> port 0xd400-0xd41f irq 11 at device 9.0 on pci0",
    "ed0: Ethernet address: 00:40:05:69:04:20",
    "pimpcap0: <PimpStar NTSC video out> mem 0xe8000000-0xe8ffffff irq 10 on pci0",
    "pimpcap0: 720x480 at 29.97 Hz, title safe 80%, action safe 90%",
    "atkbdc0: <Keyboard controller (i8042)> port 0x64,0x60 irq 1 on acpi0",
    "atkbd0: <AT Keyboard> irq 1 on atkbdc0",
    "kbd0 at atkbd0",
    "sio0: <16550A-compatible COM port> port 0x3f8-0x3ff irq 4 flags 0x10 on acpi0",
    "sio0: type 16550A",
    "ppc0: <ECP parallel printer port> port 0x378-0x37f irq 7 on acpi0",
    "orm0: <ISA Option ROM> at iomem 0xc0000-0xc7fff on isa0",
    "sc0: <System console> at flags 0x100 on isa0",
    "sc0: VGA <16 virtual consoles, flags=0x300>",
    "vga0: <Generic ISA VGA> at port 0x3c0-0x3df iomem 0xa0000-0xbffff on isa0",
    "Timecounter \"TSC\" frequency 420690000 Hz quality 800",
    "Timecounters tick every 10.000 msec",
    "ad0: 6600MB <MACKDADDY 6.9G 69.420> [13410/16/63] at ata0-master UDMA33",
    "acd0: CDROM <BLING-BLING 52X/6.9> at ata1-master PIO4",
    "Mounting root from ufs:/dev/ad0s1a",
    "WARNING: / was not properly dismounted",
];

/// rc's lines, after the kernel's, in the console's gray.
const RC: [&str; 24] = [
    "Loading configuration files.",
    "Entropy harvesting: interrupts ethernet point_to_point kickstart.",
    "swapon: adding /dev/ad0s1b as swap device",
    "Starting file system checks:",
    "/dev/ad0s1a: 1069 files, 69420 used, 42069 free (0.1% fragmentation)",
    "/dev/ad0s1e: FILE SYSTEM CLEAN; SKIPPING CHECKS",
    "/dev/ad0s1e: clean, 2069420 free (420 frags, 258662 blocks, 0.0% fragmentation)",
    "Setting hostname: pimpstar.thehood.",
    "ed0: flags=8843<UP,BROADCAST,RUNNING,SIMPLEX,MULTICAST> mtu 1500",
    "        inet 10.69.4.20 netmask 0xffffff00 broadcast 10.69.4.255",
    "        ether 00:40:05:69:04:20",
    "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384",
    "        inet 127.0.0.1 netmask 0xff000000",
    "add net default: gateway 10.69.4.1",
    "Additional routing options: ignore ICMP redirect=YES TCP keepalive=YES.",
    "Mounting NFS file systems:.",
    "Starting syslogd.",
    "Starting ntpd.",
    "30 Nov 04:20:00 ntpdate[269]: step time server 10.69.4.1 offset 0.069 sec",
    "Starting pimpd.",
    "Starting datad.",
    "Starting hustled.",
    "Starting local daemons: umbrella (not found).",
    "Starting X server: xinit.",
];

/// What the kernel still has to say now and then once rc's going: bright, as its own lines are.
const LATER: [&str; 6] = [
    "ed0: link state changed to UP",
    "pimpcap0: genlock acquired, NTSC 525/59.94",
    "ad0: WARNING - READ_DMA interrupt timeout - retrying (2 retries left)",
    "pimpcap0: drippin' detected on line 21, ignoring",
    "acd0: TIMEOUT - READ_BIG retrying (69 retries left)",
    "pid 269 (ntpdate), uid 0: exited on signal 6",
];

/// Whether the `n`th of the boot's lines is the kernel's (bright) rather than rc's: as the set has them.
pub(super) fn bright(n: u32) -> bool {
    n < PROBES || hash2(DMESG + 1, n).is_multiple_of(9)
}

/// The `n`th of the boot's lines, and whether it's bright.
fn said(n: u32) -> (&'static str, bool) {
    if n < PROBES {
        return (PROBED[n as usize], true);
    }
    if bright(n) {
        return (LATER[(n as usize) % LATER.len()], true);
    }
    let rc = (PROBES..n).filter(|k| !bright(*k)).count();
    (RC[rc % RC.len()], false)
}

/// The kernel's lines and rc's, `ms` into the kernel: as many as the set has out (`told`), the last of them at the bottom once
/// the screen's full, with the cursor on the line after.
pub(super) fn kernel(ms: i64) -> Screen {
    let mut s = Screen::new();
    let out = told(DMESG, ms, 400);
    let first = out.saturating_sub(ROWS as u32 - 1);
    for n in first..out {
        let (line, lit) = said(n);
        s.put(0, (n - first) as usize, line, if lit { WHITE } else { GRAY });
    }
    s.cursor(0, (out - first) as usize, ms);
    s
}

/// The console's screen in the crash's boot, `ms` into PimpBSD's part of it: the loader, its menu, or the kernel's.
pub(super) fn unix(ms: i64) -> Screen {
    if ms < MENU {
        loader(ms)
    } else if ms < KERNEL {
        menu(ms)
    } else {
        kernel(ms - KERNEL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits_the_screen_and_has_its_letters() {
        let all = LOADER_SAYS.iter().chain(&PROBED).chain(&RC).chain(&LATER).chain(MENU_SAYS.iter().map(|(_, _, t)| t));
        for line in all {
            assert!(line.chars().count() <= COLS, "{line}");
            assert!(line.chars().all(|c| VGA.has(c)), "{line}");
        }
        for row in HAT {
            assert_eq!(row.len(), HAT[0].len(), "{row}");
            assert!(row.bytes().all(|b| b == b'.' || hat_color(b).is_some()), "{row}");
        }
        assert!(HAT_AT.0 + HAT[0].len() <= COLS && HAT_AT.1 + HAT.len() / 2 <= ROWS);
    }

    #[test]
    fn the_post_says_what_the_sets_does_when_it_does() {
        let at = |ms| post(ms);
        assert!(at(0).row(5).is_empty() && at(super::super::POST_CPU).row(5).contains("420MHz"));
        assert!(at(1000).row(6).starts_with("Memory Test :") && !at(1000).row(6).ends_with("OK"));
        assert!(at(super::super::POST_OK).row(6).ends_with("65536K OK"));
        assert!(at(super::super::POST_HDD - 1).row(10).is_empty() && at(super::super::POST_HDD).row(10).contains("MACKDADDY"));
        assert!(at(super::super::POST_CD).row(12).contains("BLING-BLING"));
    }

    #[test]
    fn the_kernel_scrolls_its_lines_out_bright_then_rc_gray() {
        let early = kernel(200);
        assert_eq!(early.row(0), PROBED[0]);
        let late = kernel(super::super::UNIX - KERNEL - 1);
        assert!(late.colors().contains(&GRAY) && late.colors().contains(&WHITE));
        // The screen's full and the newest line's at the bottom, above the cursor.
        let out = told(DMESG, super::super::UNIX - KERNEL - 1, 400);
        assert_eq!(late.row(ROWS - 2), said(out - 1).0.trim_end());
        // The loader's lines and its menu, with the hat's colors.
        assert!(unix(400).row(5).starts_with("PimpBSD/i386 bootstrap loader"));
        assert!(unix(MENU + 100).colors().contains(&PINK) && unix(MENU + 100).row(5).contains("Welcome to PimpBSD!"));
    }

    #[test]
    fn only_what_changed_is_drawn_again() {
        let mut p = Pic::new(super::super::FEED_W, super::super::FEED_H);
        let a = post(1000);
        assert_eq!(a.paint(&mut p, None), Some(Rect::new(0, 0, super::super::FEED_W, super::super::FEED_H)));
        assert_eq!(a.paint(&mut p, Some(&a)), None);
        let b = post(1100);
        let changed = b.paint(&mut p, Some(&a)).expect("the memory's counted on");
        assert_eq!((changed.y, changed.h), (AT.1 + 6 * CH, CH), "only the memory's row");
        // The console's the screen's whole width, in the middle of its height.
        assert_eq!((AT.0, COLS * CW, 2 * AT.1 + ROWS * CH), (0, super::super::FEED_W, super::super::FEED_H));
    }
}
