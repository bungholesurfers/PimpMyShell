//! How the Media Pimper's window looks: where everything on it goes, and the drawing of it, with GDI, as its day's windows were
//! drawn, to the pixel. It's the card's look (pms-tap's pimper.rs), with the card's measures, at the display's scale; the art, the
//! colors and the sizes are the same there and here.

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, ETO_OPAQUE, ExtTextOutW, FONT_QUALITY, FW_BOLD, FW_NORMAL,
    GRADIENT_FILL_RECT_H, GRADIENT_RECT, GetTextExtentPoint32W, GradientFill, HDC, HFONT, NONANTIALIASED_QUALITY, OUT_DEFAULT_PRECIS, SelectObject, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT, TRIVERTEX,
};
use windows_core::HSTRING;

/// A color, as `0xRRGGBB`.
pub type Color = u32;

pub const FACE: Color = 0xC0C0C0;
pub const LIGHT: Color = 0xFFFFFF;
pub const SHADE: Color = 0x808080;
pub const DARK: Color = 0x000000;
pub const TITLE: Color = 0x000080;
const TITLE_END: Color = 0x1084D0;
/// The title bar of a window that isn't the one in use.
const IDLE: Color = 0x808080;
const IDLE_END: Color = 0xB5B5B5;
const NOTE: Color = 0x40FF60;

const PLAY: [&str; 9] = ["#....", "##...", "###..", "####.", "#####", "####.", "###..", "##...", "#...."];
const PAUSE: [&str; 9] = ["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##"];
const STOP: [&str; 7] = ["#######", "#######", "#######", "#######", "#######", "#######", "#######"];
const SKIP_BACK: [&str; 7] = ["#...#...#", "#..##..##", "#.###.###", "#########", "#.###.###", "#..##..##", "#...#...#"];
const REWIND: [&str; 7] = ["...#...#", "..##..##", ".###.###", "########", ".###.###", "..##..##", "...#...#"];
const FORWARD: [&str; 7] = ["#...#...", "##..##..", "###.###.", "########", "###.###.", "##..##..", "#...#..."];
const SKIP_ON: [&str; 7] = ["#...#...#", "##..##..#", "###.###.#", "#########", "###.###.#", "##..##..#", "#...#...#"];
const SPEAKER: [&str; 7] = ["...#....", "..##..#.", "####...#", "####.#.#", "####...#", "..##..#.", "...#...."];
/// The pushpin, as the card has it, lying down; and pushed in, seen from over it, while the window's kept on top.
const PIN: [&str; 7] = [".....#...", ".....####", ".....#..#", "######..#", ".....####", ".....####", ".....#..."];
const PINNED: [&str; 9] = ["...###...", "..#...#..", ".#.ww..#.", ".#.w...#.", ".#.....##", "..#...###", "..######.", ".#.####..", "#........"];
const MINIMIZE: [&str; 7] = ["......", "......", "......", "......", "......", "######", "######"];
const MAXIMIZE: [&str; 9] = ["#########", "#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"];
const RESTORE: [&str; 9] = ["..######.", "..######.", "..#....#.", "######.#.", "######.#.", "#....###.", "#....#...", "#....#...", "######..."];
const CLOSE: [&str; 7] = ["##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##"];
const DROP: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
/// Its icon: a little TV, the sun on it.
pub const ICON: [&str; 13] = [
    "..#.....#.....",
    "...#...#......",
    "....#.#.......",
    "##############",
    "#ssssssssssss#",
    "#sbbbbbbbbbbg#",
    "#sbbbbyybbbbg#",
    "#sbbbyyyybbbg#",
    "#sbbbbyybbbbg#",
    "#sbbbbbbbbbbg#",
    "#sggggggggggg#",
    "##############",
    ".##........##.",
];

/// What a letter of a picture's is, as a color: `#` the ink, `w` white, `g` the face's gray, `s` its shadow, `b` blue, `y` yellow;
/// anything else, nothing.
pub fn ink(b: u8) -> Option<Color> {
    Some(match b {
        b'#' => DARK,
        b'w' => LIGHT,
        b'g' => FACE,
        b's' => SHADE,
        b'b' => 0x1848C8,
        b'y' => 0xFFE030,
        _ => return None,
    })
}

/// A box of the window's, in its pixels.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }

    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }

    /// Smaller all round by `by`.
    pub fn less(&self, by: i32) -> Area {
        Area { x: self.x + by, y: self.y + by, w: (self.w - by * 2).max(0), h: (self.h - by * 2).max(0) }
    }

    fn rect(&self) -> RECT {
        RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

/// How much of the window isn't the picture, across, above and below, in DIPs: the card's measures (pms-tap's pimper.rs).
const ACROSS: f32 = 16.0;
const ABOVE: f32 = 69.0;
const BELOW: f32 = 75.0;
/// The picture's size at first, the card's; and the smallest it goes.
const USUAL: (f32, f32) = (640.0, 480.0);
const LEAST: (f32, f32) = (320.0, 240.0);

/// `v` DIPs at scale `s`, in whole pixels.
pub fn px(v: f32, s: f32) -> i32 {
    (v * s).round() as i32
}

/// The room the window needs besides the picture, at scale `s`, in pixels.
fn chrome(s: f32) -> (i32, i32) {
    (px(ACROSS, s), px(ABOVE, s) + px(BELOW, s))
}

/// How big the window is with the picture its usual size, and at its smallest.
pub fn usual(s: f32) -> (i32, i32) {
    let c = chrome(s);
    (px(USUAL.0, s) + c.0, px(USUAL.1, s) + c.1)
}

pub fn least(s: f32) -> (i32, i32) {
    let c = chrome(s);
    (px(LEAST.0, s) + c.0, px(LEAST.1, s) + c.1)
}

/// The window's size nearest `w` by `h` that has the picture whole, 4:3 with nothing round it: as wide as it's asked to be
/// (`by_width`: it's pulled by a side or a corner), or as tall.
pub fn whole(w: i32, h: i32, by_width: bool, s: f32) -> (i32, i32) {
    let (c, least) = (chrome(s), least(s));
    if by_width {
        let w = w.max(least.0);
        (w, (w - c.0) * 3 / 4 + c.1)
    } else {
        let h = h.max(least.1);
        ((h - c.1) * 4 / 3 + c.0, h)
    }
}

/// The biggest 4:3 picture in `room`, in the middle of it.
pub fn picture_in(room: Area) -> Area {
    let (w, h) = if room.w * 3 > room.h * 4 { (room.h * 4 / 3, room.h) } else { (room.w, room.w * 3 / 4) };
    Area { x: room.x + (room.w - w) / 2, y: room.y + (room.h - h) / 2, w, h }
}

/// A key, or anything else on the window that a press is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Pin,
    Minimize,
    Maximize,
    Close,
    /// A menu's title, by its place.
    Menu(usize),
    Picture,
    Play,
    Pause,
    Stop,
}

/// Where everything is, at a size and a scale.
pub struct Places {
    s: f32,
    whole: Area,
    pub bar: Area,
    pub icon: Area,
    title: Area,
    caption: [(Part, Area); 4],
    menus: Vec<Area>,
    address_name: Area,
    address: Area,
    /// The picture's room, in its sunken edge.
    pub room: Area,
    seek: Area,
    keys: [Area; 7],
    speaker: Area,
    volume: Area,
    status: [Area; 3],
}

impl Places {
    /// Everything's place in a window `w` by `h` pixels at scale `s`, whose menus' titles are `menus` pixels wide and the address bar's
    /// name `address`.
    pub fn new(w: i32, h: i32, s: f32, menus: &[i32], address: i32) -> Places {
        let d = |v: f32| px(v, s);
        let whole = Area::new(0, 0, w, h);
        let bar = Area::new(d(4.0), d(4.0), w - d(8.0), d(18.0));
        // The title bar's keys, from the right: close, then two pixels, maximize and minimize together, two more, and the pin.
        let (key, tall, y) = (d(16.0), d(14.0), bar.y + d(2.0));
        let right = bar.x + bar.w - d(2.0);
        let close = Area::new(right - key, y, key, tall);
        let largest = Area::new(close.x - d(2.0) - key, y, key, tall);
        let least = Area::new(largest.x - key, y, key, tall);
        let pin = Area::new(least.x - d(2.0) - key, y, key, tall);
        let icon = Area::new(bar.x + d(2.0), bar.y + (bar.h - d(13.0)) / 2, d(14.0), d(13.0));
        let title = Area::new(icon.x + icon.w + d(4.0), bar.y, pin.x - icon.x - icon.w - d(8.0), bar.h);
        let mut x = d(4.0);
        let menus = menus
            .iter()
            .map(|wide| {
                let m = Area::new(x, d(23.0), wide + d(12.0), d(18.0));
                x += m.w;
                m
            })
            .collect();
        let line = Area::new(d(6.0), d(42.0), w - d(12.0), d(21.0));
        let address_name = Area::new(line.x + d(2.0), line.y, address, line.h);
        let from = address_name.x + address + d(5.0);
        let address = Area::new(from, line.y, line.x + line.w - from, line.h);
        let room = Area::new(px(ACROSS, s) / 2, d(ABOVE), w - px(ACROSS, s), (h - d(ABOVE) - d(BELOW)).max(1));
        let seek = Area::new(d(6.0), room.y + room.h + d(2.0), w - d(12.0), d(22.0));
        let at = seek.y + seek.h;
        let keys = std::array::from_fn(|i| Area::new(d(6.0) + d(27.0) * i as i32 + if i > 2 { d(8.0) } else { 0 }, at, d(26.0), d(22.0)));
        let volume = Area::new(w - d(6.0) - d(78.0), at + d(8.0), d(74.0), d(6.0));
        let speaker = Area::new(volume.x - d(15.0), at + d(7.0), d(9.0), d(8.0));
        let (at, inside) = (at + d(26.0), w - d(12.0));
        // The state, the bit rate, and that it's live: the card's shares of the room.
        let (state, rate, gap) = (inside * 256 / 644, inside * 136 / 644, d(2.0));
        let status = [Area::new(d(6.0), at, state, d(19.0)), Area::new(d(6.0) + state + gap, at, rate, d(19.0)), Area::new(d(6.0) + state + rate + gap * 2, at, inside - state - rate - gap * 2, d(19.0))];
        Places { s, whole, bar, icon, title, caption: [(Part::Pin, pin), (Part::Minimize, least), (Part::Maximize, largest), (Part::Close, close)], menus, address_name, address, room, seek, keys, speaker, volume, status }
    }

    /// What's at `at`, if a press there does anything.
    pub fn at(&self, at: (i32, i32)) -> Option<Part> {
        if let Some((part, _)) = self.caption.iter().find(|(_, a)| a.has(at)) {
            return Some(*part);
        }
        if let Some(i) = self.menus.iter().position(|m| m.has(at)) {
            return Some(Part::Menu(i));
        }
        if let Some(i) = self.keys[..3].iter().position(|k| k.has(at)) {
            return Some([Part::Play, Part::Pause, Part::Stop][i]);
        }
        self.room.has(at).then_some(Part::Picture)
    }

    /// Where menu `i`'s list opens: under its title.
    pub fn under(&self, i: usize) -> Option<(i32, i32)> {
        self.menus.get(i).map(|m| (m.x, m.y + m.h))
    }
}

/// The letters it's in, at a scale.
pub struct Fonts {
    plain: HFONT,
    bold: HFONT,
    note: HFONT,
}

impl Fonts {
    pub fn new(s: f32) -> Fonts {
        // Not smoothed at 100%, as nothing was then: Tahoma's made for it. Bigger, there's room for smoothing to do some good.
        let quality = if s < 1.2 { NONANTIALIASED_QUALITY } else { CLEARTYPE_QUALITY };
        let font = |face: &str, size: f32, bold: bool, quality: FONT_QUALITY| unsafe {
            CreateFontW(-px(size, s), 0, 0, 0, if bold { FW_BOLD.0 } else { FW_NORMAL.0 } as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, quality, 0, &HSTRING::from(face))
        };
        Fonts { plain: font("Tahoma", 11.0, false, quality), bold: font("Tahoma", 11.0, true, quality), note: font("Consolas", 13.0, false, ANTIALIASED_QUALITY) }
    }

    /// How wide `text` is in the plain ones, in pixels.
    pub fn wide(&self, dc: HDC, text: &str) -> i32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let was = SelectObject(dc, self.plain.into());
            let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
            SelectObject(dc, was);
        }
        size.cx
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.plain, self.bold, self.note] {
            let _ = unsafe { DeleteObject(f.into()) };
        }
    }
}

fn gdi(c: Color) -> COLORREF {
    COLORREF((c & 0xFF) << 16 | (c & 0xFF00) | c >> 16)
}

/// Draws on `dc` in `fonts` at scale `s`.
pub struct Pen<'a> {
    pub dc: HDC,
    pub fonts: &'a Fonts,
    pub s: f32,
}

impl Pen<'_> {
    pub fn fill(&self, a: Area, c: Color) {
        unsafe {
            SetBkColor(self.dc, gdi(c));
            let _ = ExtTextOutW(self.dc, 0, 0, ETO_OPAQUE, Some(&a.rect()), windows_core::PCWSTR::null(), 0, None);
        }
    }

    /// A line's thickness: a pixel, or more where they're small.
    fn thin(&self) -> i32 {
        (self.s as i32).max(1)
    }

    /// One line of a bevel inside `a`: `first` above and left, `second` below and right. What's left inside it.
    fn edge(&self, a: Area, first: Color, second: Color) -> Area {
        let t = self.thin();
        self.fill(Area::new(a.x, a.y, a.w, t), first);
        self.fill(Area::new(a.x, a.y, t, a.h), first);
        self.fill(Area::new(a.x, a.y + a.h - t, a.w, t), second);
        self.fill(Area::new(a.x + a.w - t, a.y, t, a.h), second);
        a.less(t)
    }

    /// A raised panel, or a key: pushed in, the other way.
    pub fn raised(&self, a: Area, pushed: bool) -> Area {
        let [o, t, s, l] = if pushed { [LIGHT, DARK, FACE, SHADE] } else { [DARK, FACE, SHADE, LIGHT] };
        let inner = self.edge(a, t, o);
        let face = self.edge(inner, l, s);
        self.fill(face, FACE);
        face
    }

    /// A thing set into the panel, `ground` inside it.
    fn sunken(&self, a: Area, ground: Color) -> Area {
        let inner = self.edge(a, SHADE, LIGHT);
        let inside = self.edge(inner, DARK, FACE);
        self.fill(inside, ground);
        inside
    }

    /// A picture's letters as pixels, in the middle of `a`: as many of the display's to each as go whole. `dim`: grayed out, its shadow over
    /// a white copy of itself a pixel down and right.
    fn art(&self, a: Area, rows: &[&str], dim: bool) {
        let k = (self.s + 0.25).floor().max(1.0) as i32;
        let (x, y) = (a.x + (a.w - rows[0].len() as i32 * k) / 2, a.y + (a.h - rows.len() as i32 * k) / 2);
        let draw = |off: i32, as_is: Option<Color>| {
            for (r, row) in rows.iter().enumerate() {
                for (c, b) in row.bytes().enumerate() {
                    if let Some(color) = ink(b) {
                        self.fill(Area::new(x + (c as i32 + off) * k, y + (r as i32 + off) * k, k, k), as_is.unwrap_or(color));
                    }
                }
            }
        };
        if dim {
            draw(1, Some(LIGHT));
            draw(0, Some(SHADE));
        } else {
            draw(0, None);
        }
    }

    fn key(&self, a: Area, picture: &[&str], dim: bool, pushed: bool) {
        let mut face = self.raised(a, pushed);
        if pushed {
            (face.x, face.y) = (face.x + self.thin(), face.y + self.thin());
        }
        self.art(face, picture, dim);
    }

    fn text_in(&self, font: HFONT, a: Area, text: &str, c: Color, how: DRAW_TEXT_FORMAT) {
        if text.is_empty() {
            return;
        }
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let was = SelectObject(self.dc, font.into());
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, gdi(c));
            DrawTextW(self.dc, &mut wide, &mut a.rect(), how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(self.dc, was);
        }
    }

    /// Words from the left of `a`, cut short with an ellipsis where they don't fit.
    pub fn text(&self, a: Area, text: &str, c: Color) {
        self.text_in(self.fonts.plain, a, text, c, DT_LEFT);
    }

    pub fn text_right(&self, a: Area, text: &str, c: Color) {
        self.text_in(self.fonts.plain, a, text, c, DT_RIGHT);
    }

    pub fn text_middle(&self, a: Area, text: &str, c: Color) {
        self.text_in(self.fonts.plain, a, text, c, DT_CENTER);
    }

    fn caption(&self, a: Area, active: bool) {
        let (from, to) = if active { (TITLE, TITLE_END) } else { (IDLE, IDLE_END) };
        let at = |x: i32, y: i32, c: Color| TRIVERTEX { x, y, Red: ((c >> 16 & 0xFF) << 8) as u16, Green: ((c >> 8 & 0xFF) << 8) as u16, Blue: ((c & 0xFF) << 8) as u16, Alpha: 0 };
        let ends = [at(a.x, a.y, from), at(a.x + a.w, a.y + a.h, to)];
        let mesh = GRADIENT_RECT { UpperLeft: 0, LowerRight: 1 };
        if !unsafe { GradientFill(self.dc, &ends, (&raw const mesh).cast(), 1, GRADIENT_FILL_RECT_H) }.as_bool() {
            self.fill(a, from);
        }
    }
}

/// What the window says and how it is, for drawing it.
pub struct Words<'a> {
    pub title: &'a str,
    pub menus: &'a [String],
    /// Which menu's open.
    pub open: Option<usize>,
    pub address_name: &'a str,
    pub address: &'a str,
    pub state: &'a str,
    pub rate: &'a str,
    pub live: &'a str,
    /// Over the picture's room while there's no picture.
    pub note: &'a str,
    /// The key that's pushed in now.
    pub pushed: Option<Part>,
    pub active: bool,
    pub largest: bool,
    pub on_top: bool,
}

/// Draws the window, all but the picture.
pub fn draw(pen: &Pen, at: &Places, says: &Words) {
    let d = |v: f32| px(v, at.s);
    pen.raised(at.whole, false);
    pen.caption(at.bar, says.active);
    pen.art(at.icon, &ICON, false);
    pen.text_in(pen.fonts.bold, at.title, says.title, if says.active { LIGHT } else { FACE }, DT_LEFT);
    for (part, a) in at.caption {
        let picture: &[&str] = match part {
            Part::Pin if says.on_top => &PINNED,
            Part::Pin => &PIN,
            Part::Minimize => &MINIMIZE,
            Part::Maximize if says.largest => &RESTORE,
            Part::Maximize => &MAXIMIZE,
            _ => &CLOSE,
        };
        pen.key(a, picture, false, says.pushed == Some(part) || (part == Part::Pin && says.on_top));
    }
    for (i, (a, words)) in at.menus.iter().zip(says.menus).enumerate() {
        if says.open == Some(i) {
            pen.edge(*a, SHADE, LIGHT);
        }
        pen.text_middle(*a, words, DARK);
    }
    pen.text(at.address_name, says.address_name, DARK);
    let field = pen.sunken(at.address, LIGHT);
    let arrow = Area::new(field.x + field.w - d(16.0), field.y, d(16.0), field.h);
    pen.key(arrow, &DROP, false, false);
    pen.text(Area::new(field.x + d(3.0), field.y, arrow.x - field.x - d(6.0), field.h), says.address, DARK);

    let edge = pen.thin() * 2;
    pen.sunken(at.room.less(-edge), DARK);
    pen.text_in(pen.fonts.note, at.room, says.note, NOTE, DT_CENTER);

    // The seek bar: a live feed's, its thumb at the end, where now is.
    let groove = Area::new(at.seek.x + d(6.0), at.seek.y + (at.seek.h - d(6.0)) / 2, at.seek.w - d(12.0), d(6.0));
    pen.sunken(groove, FACE);
    pen.raised(Area::new(at.seek.x + at.seek.w - d(15.0), at.seek.y + (at.seek.h - d(20.0)) / 2, d(11.0), d(20.0)), false);
    let pictures: [(&[&str], Option<Part>); 7] = [(&PLAY, Some(Part::Play)), (&PAUSE, Some(Part::Pause)), (&STOP, Some(Part::Stop)), (&SKIP_BACK, None), (&REWIND, None), (&FORWARD, None), (&SKIP_ON, None)];
    for (a, (picture, part)) in at.keys.iter().zip(pictures) {
        pen.key(*a, picture, part.is_none(), part.is_some() && says.pushed == part);
    }
    pen.art(at.speaker, &SPEAKER, true);
    pen.sunken(at.volume, FACE);
    for (i, (a, words)) in at.status.iter().zip([says.state, says.rate, says.live]).enumerate() {
        let inside = pen.sunken(*a, FACE);
        let inside = Area::new(inside.x + d(3.0), inside.y, inside.w - d(6.0), inside.h);
        if i == 2 { pen.text_right(inside, words, DARK) } else { pen.text(inside, words, DARK) }
    }
}

/// A line of a menu's list.
#[derive(Clone, PartialEq, Debug)]
pub enum Item {
    /// Words, marked if it's the one that's on, which can be picked if `enabled`, and what else does the same, at the right.
    Line { words: String, mark: &'static str, enabled: bool, keys: &'static str },
    /// A line across, between two kinds.
    Rule,
}

/// A menu's list: how big it is, and each line's place in it.
pub fn list(dc: HDC, fonts: &Fonts, s: f32, items: &[Item]) -> ((i32, i32), Vec<Area>) {
    let d = |v: f32| px(v, s);
    let wide = items.iter().map(|i| if let Item::Line { words, keys, .. } = i { fonts.wide(dc, words) + if keys.is_empty() { 0 } else { fonts.wide(dc, keys) + d(24.0) } } else { 0 }).max().unwrap_or(0) + d(38.0);
    let (edge, wide) = (d(3.0), wide.max(d(144.0)));
    let mut y = edge;
    let places = items
        .iter()
        .map(|i| {
            let a = Area::new(edge, y, wide, d(if *i == Item::Rule { 8.0 } else { 18.0 }));
            y += a.h;
            a
        })
        .collect();
    ((wide + edge * 2, y + edge), places)
}

/// Draws a menu's list, line `hot` lit.
pub fn draw_list(pen: &Pen, size: (i32, i32), items: &[Item], places: &[Area], hot: Option<usize>) {
    let d = |v: f32| px(v, pen.s);
    pen.raised(Area::new(0, 0, size.0, size.1), false);
    for (i, (item, a)) in items.iter().zip(places).enumerate() {
        match item {
            Item::Rule => {
                let y = a.y + a.h / 2;
                pen.fill(Area::new(a.x + d(1.0), y - pen.thin(), a.w - d(2.0), pen.thin()), SHADE);
                pen.fill(Area::new(a.x + d(1.0), y, a.w - d(2.0), pen.thin()), LIGHT);
            }
            Item::Line { words, mark, enabled, keys } => {
                let lit = hot == Some(i) && *enabled;
                if lit {
                    pen.fill(*a, TITLE);
                }
                let (left, right) = (Area::new(a.x, a.y, d(18.0), a.h), Area::new(a.x + d(18.0), a.y, a.w - d(30.0), a.h));
                let say = |by: i32, c: Color| {
                    let off = |r: Area| Area::new(r.x + by, r.y + by, r.w, r.h);
                    pen.text_middle(off(left), mark, c);
                    pen.text(off(right), words, c);
                    pen.text_right(off(right), keys, c);
                };
                if !enabled {
                    say(pen.thin(), LIGHT);
                }
                say(0, if lit { LIGHT } else if *enabled { DARK } else { SHADE });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_the_cards_size_with_the_picture_a_pixel_to_a_line() {
        assert_eq!(usual(1.0), (656, 624));
        let at = Places::new(656, 624, 1.0, &[20, 24, 20, 48, 14, 22], 40);
        assert_eq!(at.room, Area::new(8, 69, 640, 480));
        assert_eq!(picture_in(at.room), at.room, "nothing round it");
    }

    #[test]
    fn pulled_to_any_size_the_picture_stays_whole_and_4_to_3() {
        for s in [1.0, 1.25, 1.5, 2.0, 3.5] {
            for (w, h, by_width) in [(900, 100, true), (100, 900, false), (1300, 1300, true), (1300, 1300, false), (10, 10, true), (10, 10, false)] {
                let (w, h) = whole(w, h, by_width, s);
                let (least_w, least_h) = least(s);
                assert!(w >= least_w && h >= least_h - 1, "{w}x{h} at {s}");
                let room = Places::new(w, h, s, &[], 0).room;
                let picture = picture_in(room);
                assert!((room.w - picture.w).abs() <= 2 && (room.h - picture.h).abs() <= 2, "{room:?} {picture:?} at {s}");
            }
        }
        // The largest it can be, there's black round it, the same either side.
        let wide = picture_in(Area::new(0, 0, 1920, 1080));
        assert_eq!(wide, Area::new(240, 0, 1440, 1080));
        assert_eq!(picture_in(Area::new(0, 0, 600, 1000)), Area::new(0, 275, 600, 450));
    }

    #[test]
    fn everythings_on_the_window_and_clear_of_the_rest_down_to_its_smallest() {
        for s in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            for (w, h) in [least(s), usual(s), (2000, 1200)] {
                let at = Places::new(w, h, s, &[px(22.0, s); 6], px(42.0, s));
                let mut all: Vec<Area> = at.caption.iter().map(|c| c.1).collect();
                all.extend(at.menus.iter().copied());
                all.extend(at.keys);
                all.extend(at.status);
                all.extend([at.icon, at.title, at.address, at.room, at.seek, at.speaker, at.volume]);
                for (i, a) in all.iter().enumerate() {
                    assert!(a.w > 0 && a.h > 0 && a.x >= 0 && a.y >= 0 && a.x + a.w <= w && a.y + a.h <= h, "{a:?} off {w}x{h} at {s}");
                    for b in &all[i + 1..] {
                        let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                        assert!(apart, "{a:?} over {b:?} in {w}x{h} at {s}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_press_finds_what_its_on() {
        let at = Places::new(656, 624, 1.0, &[20, 24, 20, 48, 14, 22], 40);
        let mid = |a: Area| (a.x + a.w / 2, a.y + a.h / 2);
        for (part, a) in at.caption {
            assert_eq!(at.at(mid(a)), Some(part));
        }
        assert_eq!(at.at(mid(at.menus[3])), Some(Part::Menu(3)));
        assert_eq!([0, 1, 2, 3].map(|i| at.at(mid(at.keys[i]))), [Some(Part::Play), Some(Part::Pause), Some(Part::Stop), None], "the ones a live feed can't use do nothing");
        assert_eq!(at.at(mid(at.room)), Some(Part::Picture));
        assert_eq!(at.at((at.title.x + 5, at.bar.y + 5)), None);
    }

    #[test]
    fn every_picture_is_one_width_and_fits_its_key() {
        for rows in [&PLAY[..], &PAUSE, &STOP, &SKIP_BACK, &REWIND, &FORWARD, &SKIP_ON, &SPEAKER, &PIN, &PINNED, &MINIMIZE, &MAXIMIZE, &RESTORE, &CLOSE, &DROP, &ICON] {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
        for rows in [&PIN[..], &PINNED, &MINIMIZE, &MAXIMIZE, &RESTORE, &CLOSE] {
            assert!(rows[0].len() <= 12 && rows.len() <= 10, "{rows:?}");
        }
    }
}
