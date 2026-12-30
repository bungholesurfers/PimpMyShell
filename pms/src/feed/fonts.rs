//! Windows' own faces for the feeds' letters (crate::feed), drawn by DirectWrite into a channel's screen, in the daemon and never
//! in Explorer. TV's character generators of the 2000s set their words in Helvetica, Univers, Frutiger, Franklin Gothic and
//! their condensed and heavy cuts; Windows ships faces that stand in for them (Arial for Helvetica, Bahnschrift's condensed cuts
//! for a condensed grotesque, Segoe UI for Frutiger, Arial Black for the heavy faces of the shows' titles), so a channel's words
//! are set in those, as they're installed on the PC that shows them. Nothing's bundled, nothing's fetched.
//!
//! A channel picks them by what its words are for (`Cast`: its headlines, its ticker, its numbers), each with the cuts it may be
//! set in, best first, and the room between its letters. sans.rs's `Face` draws in the first of a cast's cuts that's installed;
//! in our own stroke letters where none is, or DirectWrite isn't there, and for any letter a face hasn't. Which stood in is said
//! in the log once.
//!
//! A letter's picture at a size is DirectWrite's: its outline, unhinted and antialiased to gray, as a character generator drew
//! it, placed to a quarter of a pixel across; made once and kept while the feed's playing, as how far apart two letters go is
//! (the face's own kerning, as a layout of the two has it). The factory, the faces and the pictures are the thread's: made when a
//! feed first draws in them, and let go when the pop-out's closed (`forget`, by sans.rs's). The pictures are bounded.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Mutex;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN, D2D1_FIGURE_END, D2D1_FILL_MODE, D2D1_PATH_SEGMENT, ID2D1SimplifiedGeometrySink, ID2D1SimplifiedGeometrySink_Impl,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_ISOLATED, DWRITE_FONT_METRICS, DWRITE_FONT_SIMULATIONS_NONE, DWRITE_FONT_STRETCH, DWRITE_FONT_STYLE, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT,
    DWRITE_GLYPH_METRICS, DWRITE_GLYPH_RUN, DWRITE_GRID_FIT_MODE_DISABLED, DWRITE_MATRIX, DWRITE_MEASURING_MODE_NATURAL, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
    DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE, DWRITE_TEXT_METRICS, DWRITE_TEXTURE_ALIASED_1x1, DWriteCreateFactory, IDWriteFactory2, IDWriteFontCollection,
    IDWriteFactory5, IDWriteFontFace, IDWriteFontSetBuilder1, IDWriteTextFormat,
};
use windows::core::{BOOL, HSTRING, Interface, w};
use windows_numerics::Vector2;

use super::sans::Mask;

/// A cut of a face Windows ships, as DirectWrite finds it: its family, its weight (400 regular, 600 semibold, 700 bold, 900
/// black), its width (`CONDENSED` to `NORMAL`) and whether it's the italic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Cut {
    pub family: &'static str,
    pub weight: u16,
    pub stretch: u8,
    pub italic: bool,
}

/// Widths, as DirectWrite numbers them.
pub(crate) const CONDENSED: u8 = 3;
pub(crate) const NORMAL: u8 = 5;

impl Cut {
    pub(crate) const fn new(family: &'static str, weight: u16, stretch: u8) -> Cut {
        Cut { family, weight, stretch, italic: false }
    }

    /// The same, its italic.
    pub(crate) const fn italic(self) -> Cut {
        Cut { italic: true, ..self }
    }

    /// Its style, as DirectWrite has it.
    fn style(&self) -> DWRITE_FONT_STYLE {
        if self.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL }
    }
}

impl std::fmt::Display for Cut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}", self.family, self.weight)?;
        if self.stretch != NORMAL {
            write!(f, " width {}", self.stretch)?;
        }
        if self.italic {
            write!(f, " italic")?;
        }
        Ok(())
    }
}

/// What a run of a channel's words is for (its role, as the log names it: "P&D's ticker"), the cuts it may be set in, best first,
/// and the room between its letters, in parts of its size (an em).
#[derive(Debug)]
pub(crate) struct Cast {
    pub role: &'static str,
    pub cuts: &'static [Cut],
    pub track: f32,
}

/// The face a cast's set in on this thread: which of its loaded faces, and how tall its capitals are, in parts of its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Font {
    slot: usize,
    pub cap: f32,
}

/// A face loaded: DirectWrite's face, its size in its own units, its capitals' height (in ems); each letter's glyph and how far
/// the pen goes for it (in ems), or that it hasn't one; how far apart two of its letters go besides (in ems); and a format for
/// laying two out, to learn that.
struct Loaded {
    face: IDWriteFontFace,
    units: f32,
    cap: f32,
    glyphs: HashMap<char, Option<(u16, f32)>>,
    kerns: HashMap<(char, char), f32>,
    format: Option<IDWriteTextFormat>,
    /// The collection it's from: Windows' own, or ours.
    collection: IDWriteFontCollection,
}

/// A letter's picture: which face, the letter, its size (in 16ths of a pixel an em), its lean and its edge (in 100ths, 16ths of a
/// pixel), and where it starts across, in quarters of a pixel.
type Key = (u8, char, u32, i32, u32, u8);

/// The thread's faces: DirectWrite's factory and the PC's faces, each cut asked for (and whether it's installed), which each
/// cast is set in, and the letters' pictures, with how many bytes they hold.
struct Fonts {
    factory: IDWriteFactory2,
    collection: IDWriteFontCollection,
    /// The faces we bring (`BUNDLED`), from memory, if DirectWrite could make a collection of them.
    bundled: Option<IDWriteFontCollection>,
    loaded: Vec<(Cut, Option<Loaded>)>,
    picked: HashMap<&'static str, Option<usize>>,
    masks: HashMap<Key, Rc<Mask>>,
    bytes: usize,
}

/// The most the letters' pictures may hold, all told, before they're all let go of and made again as they're drawn: a channel's
/// letters at the sizes it draws them every frame come to under half of this (P&D's, a whole loop of them, 0.46 MB).
const MOST_BYTES: usize = 1 << 20;

thread_local! {
    static FONTS: RefCell<Option<Fonts>> = const { RefCell::new(None) };
    /// DirectWrite couldn't be had on this thread: our own letters, until the feed's closed.
    static FAILED: Cell<bool> = const { Cell::new(false) };
    /// Whether the letters' pictures made now are kept: not while drawing into a picture that's kept itself (`passing`).
    static KEEP: Cell<bool> = const { Cell::new(true) };
}

/// What the log's been told, once each: which role stood in with what.
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn say_once(what: String) {
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !said.contains(&what) {
        crate::log(format!("TV: {what}"));
        said.push(what);
    }
}

impl Fonts {
    fn new() -> windows::core::Result<Fonts> {
        // An isolated factory, so that what it holds goes when it does.
        let factory: IDWriteFactory2 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)? };
        let mut collection = None;
        unsafe { factory.GetSystemFontCollection(&mut collection, false)? };
        let collection = collection.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        let bundled = bundled(&factory).map_err(|e| say_once(format!("the faces PimpMyShell brings can't be had ({e}): Windows' own stand in"))).ok();
        Ok(Fonts { factory, collection, bundled, loaded: Vec::new(), picked: HashMap::new(), masks: HashMap::new(), bytes: 0 })
    }

    /// `cut`, loaded if it's installed as it is (its weight and width, not made up from another's): its slot.
    fn load(&mut self, cut: Cut) -> Option<usize> {
        if let Some(i) = self.loaded.iter().position(|(c, _)| *c == cut) {
            return self.loaded[i].1.is_some().then_some(i);
        }
        let face = self.find(cut).ok().flatten();
        self.loaded.push((cut, face));
        let i = self.loaded.len() - 1;
        self.loaded[i].1.is_some().then_some(i)
    }

    /// `cut` among Windows' faces, or failing that among those we bring.
    fn find(&self, cut: Cut) -> windows::core::Result<Option<Loaded>> {
        for collection in std::iter::once(&self.collection).chain(self.bundled.as_ref()) {
            if let Some(loaded) = Self::find_in(collection, cut)? {
                return Ok(Some(loaded));
            }
        }
        Ok(None)
    }

    fn find_in(collection: &IDWriteFontCollection, cut: Cut) -> windows::core::Result<Option<Loaded>> {
        let (mut index, mut exists) = (0u32, BOOL(0));
        unsafe { collection.FindFamilyName(&HSTRING::from(cut.family), &mut index, &mut exists)? };
        if !exists.as_bool() {
            return Ok(None);
        }
        let family = unsafe { collection.GetFontFamily(index)? };
        let font = unsafe { family.GetFirstMatchingFont(DWRITE_FONT_WEIGHT(i32::from(cut.weight)), DWRITE_FONT_STRETCH(i32::from(cut.stretch)), cut.style())? };
        // The nearest it has isn't this cut: a bold made up by thickening the regular, an italic by slanting it, or another width.
        let (weight, stretch, style) = unsafe { (font.GetWeight().0, font.GetStretch().0, font.GetStyle()) };
        if unsafe { font.GetSimulations() } != DWRITE_FONT_SIMULATIONS_NONE || (weight - i32::from(cut.weight)).abs() > 50 || stretch != i32::from(cut.stretch) || style != cut.style() {
            return Ok(None);
        }
        let face = unsafe { font.CreateFontFace()? };
        let mut m = DWRITE_FONT_METRICS::default();
        unsafe { face.GetMetrics(&mut m) };
        if m.designUnitsPerEm == 0 || m.capHeight == 0 {
            return Ok(None);
        }
        let units = f32::from(m.designUnitsPerEm);
        Ok(Some(Loaded { face, units, cap: f32::from(m.capHeight) / units, glyphs: HashMap::new(), kerns: HashMap::new(), format: None, collection: collection.clone() }))
    }

    /// The face `cast` is set in: its first cut that's installed. The log's told once if that isn't its first.
    fn pick(&mut self, cast: &'static Cast) -> Option<usize> {
        if let Some(p) = self.picked.get(cast.role) {
            return *p;
        }
        let found = cast.cuts.iter().find_map(|c| self.load(*c));
        let first = cast.cuts.first().copied();
        match (found, first) {
            (Some(i), Some(first)) if self.loaded[i].0 != first => say_once(format!("{first} isn't installed, so {} stands in for {}", self.loaded[i].0, cast.role)),
            (None, Some(first)) => say_once(format!("{first} isn't installed, nor anything to stand in, so {} is in the feeds' own letters", cast.role)),
            _ => {}
        }
        self.picked.insert(cast.role, found);
        found
    }

    /// Letter `c`'s glyph in the face in `slot`, and how far the pen goes for it, in ems; none if it hasn't one.
    fn glyph(&mut self, slot: usize, c: char) -> Option<(u16, f32)> {
        let f = self.loaded[slot].1.as_mut()?;
        if let Some(g) = f.glyphs.get(&c) {
            return *g;
        }
        let mut g = 0u16;
        let found = unsafe { f.face.GetGlyphIndices(&(c as u32), 1, &mut g) }.is_ok() && g != 0;
        let mut m = DWRITE_GLYPH_METRICS::default();
        let got = found && unsafe { f.face.GetDesignGlyphMetrics(&g, 1, &mut m, false) }.is_ok();
        let out = got.then_some((g, m.advanceWidth as f32 / f.units));
        f.glyphs.insert(c, out);
        out
    }

    /// How much nearer (less than none) or further apart `a` and `b` go than their widths, in ems: the face's kerning, as a layout
    /// of the two sets them.
    fn kern(&mut self, slot: usize, a: char, b: char) -> f32 {
        if let Some(k) = self.loaded[slot].1.as_ref().and_then(|f| f.kerns.get(&(a, b))) {
            return *k;
        }
        let (Some((_, wa)), Some((_, wb))) = (self.glyph(slot, a), self.glyph(slot, b)) else { return 0.0 };
        let Fonts { factory, loaded, .. } = self;
        let (cut, Some(f)) = &mut loaded[slot] else { return 0.0 };
        if f.format.is_none() {
            // Set at its own units an em, so that a width comes out in them.
            f.format = unsafe {
                factory.CreateTextFormat(
                    &HSTRING::from(cut.family),
                    &f.collection,
                    DWRITE_FONT_WEIGHT(i32::from(cut.weight)),
                    cut.style(),
                    DWRITE_FONT_STRETCH(i32::from(cut.stretch)),
                    f.units,
                    w!("en-us"),
                )
            }
            .ok();
        }
        let both: Vec<u16> = [a, b].iter().collect::<String>().encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        let laid = f.format.as_ref().and_then(|format| unsafe { factory.CreateTextLayout(&both, format, 1e6, 1e6) }.ok()).is_some_and(|l| unsafe { l.GetMetrics(&mut m) }.is_ok());
        let k = if laid { m.widthIncludingTrailingWhitespace / f.units - wa - wb } else { 0.0 };
        // Only a real pair's: not a rounding's, nor anything wild (a letter it made up from another face).
        let k = if k.abs() < 0.002 || k.abs() > 0.5 { 0.0 } else { k };
        f.kerns.insert((a, b), k);
        k
    }

    /// Letter `c`'s picture in the face in `slot`, `em` pixels an em, leaning `lean` right for each pixel up, laid `grow` pixels
    /// thicker each side, starting `phase` quarters of a pixel right of a whole one.
    fn mask(&mut self, slot: usize, c: char, em: f32, lean: f32, grow: f32, phase: u8) -> Option<Rc<Mask>> {
        let key = (slot as u8, c, (em * 16.0).round() as u32, (lean * 100.0).round() as i32, (grow * 16.0).round() as u32, phase);
        if let Some(m) = self.masks.get(&key) {
            return Some(m.clone());
        }
        let (g, _) = self.glyph(slot, c)?;
        let f = self.loaded[slot].1.as_ref()?;
        // Its baseline as far down as its capitals are tall, so that its corner's from their top, as the stroke letters' is.
        let mut m = draw_glyph(&self.factory, &f.face, g, em, lean, (f32::from(phase) / 4.0, f.cap * em)).unwrap_or(Mask { x: 0, y: 0, w: 0, h: 0, a: Vec::new() });
        if grow > 0.0 && m.w > 0 {
            m = grown(&m, grow);
        }
        let m = Rc::new(m);
        if !KEEP.get() {
            return Some(m);
        }
        if self.bytes + m.a.len() > MOST_BYTES {
            self.masks.clear();
            self.bytes = 0;
        }
        self.bytes += m.a.len();
        self.masks.insert(key, m.clone());
        Some(m)
    }
}

/// Glyph `g` of `face` drawn by DirectWrite, `em` pixels an em, its baseline's left at `(x, y)` and leaning `lean`: its outline,
/// unhinted, antialiased to gray. Where its picture's corner is, and each pixel's cover.
fn draw_glyph(factory: &IDWriteFactory2, face: &IDWriteFontFace, g: u16, em: f32, lean: f32, (x, y): (f32, f32)) -> windows::core::Result<Mask> {
    let advance = 0.0f32;
    let mut run = DWRITE_GLYPH_RUN {
        fontFace: ManuallyDrop::new(Some(face.clone())),
        fontEmSize: em,
        glyphCount: 1,
        glyphIndices: &g,
        glyphAdvances: &advance,
        glyphOffsets: std::ptr::null(),
        isSideways: BOOL(0),
        bidiLevel: 0,
    };
    // The run's origin is its baseline's left, moved to `(x, y)`; leaning, a point above the baseline (y is down) goes right
    // by `lean` times its height.
    let place = DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: -lean, m22: 1.0, dx: x, dy: y };
    let analysis = unsafe {
        factory.CreateGlyphRunAnalysis(&run, Some(&place), DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, DWRITE_GRID_FIT_MODE_DISABLED, DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE, 0.0, 0.0)
    };
    unsafe { ManuallyDrop::drop(&mut run.fontFace) };
    let analysis = analysis?;
    // Antialiased to gray, it's a byte a pixel, each pixel's cover.
    let bounds = unsafe { analysis.GetAlphaTextureBounds(DWRITE_TEXTURE_ALIASED_1x1)? };
    let (w, h) = ((bounds.right - bounds.left).max(0) as usize, (bounds.bottom - bounds.top).max(0) as usize);
    if w == 0 || h == 0 {
        return Ok(Mask { x: 0, y: 0, w: 0, h: 0, a: Vec::new() });
    }
    let mut a = vec![0u8; w * h];
    unsafe { analysis.CreateAlphaTexture(DWRITE_TEXTURE_ALIASED_1x1, &bounds, &mut a)? };
    Ok(Mask { x: bounds.left, y: bounds.top, w, h, a })
}

/// `m` laid `r` pixels thicker each side: each pixel takes the most cover there is within `r` of it, softening over the last
/// pixel, so that its edge is as smooth as the letter's. Only the pixels at the letter's edge spread: one inside it, wholly
/// covered and among others that are, only reaches where they do.
fn grown(m: &Mask, r: f32) -> Mask {
    let pad = r.ceil() as i32 + 1;
    let (w, h) = (m.w + 2 * pad as usize, m.h + 2 * pad as usize);
    let mut a = vec![0u8; w * h];
    // The offsets within reach, and how much of a pixel's cover each passes on.
    let reach: Vec<(i32, i32, f32)> = (-pad..=pad).flat_map(|dy| (-pad..=pad).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| {
        let k = (r + 0.5 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
        (k > 0.0).then_some((dx, dy, k))
    }).collect();
    let full = |x: i32, y: i32| x >= 0 && y >= 0 && x < m.w as i32 && y < m.h as i32 && m.a[y as usize * m.w + x as usize] == 255;
    for y in 0..m.h as i32 {
        for x in 0..m.w as i32 {
            let c = f32::from(m.a[y as usize * m.w + x as usize]);
            if c == 0.0 {
                continue;
            }
            if full(x, y) && full(x - 1, y) && full(x + 1, y) && full(x, y - 1) && full(x, y + 1) {
                a[(y + pad) as usize * w + (x + pad) as usize] = 255;
                continue;
            }
            for (dx, dy, k) in &reach {
                let (ox, oy) = ((x + pad + dx) as usize, (y + pad + dy) as usize);
                let v = (c * k) as u8;
                let at = &mut a[oy * w + ox];
                *at = (*at).max(v);
            }
        }
    }
    Mask { x: m.x - pad, y: m.y - pad, w, h, a }
}

/// The faces PimpMyShell brings, compiled in: Shrikhand (Jonny Pinhorn, 2015, SIL Open Font License 1.1; assets/fonts/, with its
/// licence and where it's from), for PTV's makeover show's title as its logo had a face like it. Only ever read from memory, by
/// the feeds' own factory: never installed, never written anywhere.
const BUNDLED: [&[u8]; 1] = [include_bytes!("../../../assets/fonts/Shrikhand-Regular.ttf")];

/// A collection of `BUNDLED`, from memory, for `factory`: its in-memory loader registered with it (and gone with it).
fn bundled(factory: &IDWriteFactory2) -> windows::core::Result<IDWriteFontCollection> {
    let f5: IDWriteFactory5 = factory.cast()?;
    let loader = unsafe { f5.CreateInMemoryFontFileLoader()? };
    unsafe { f5.RegisterFontFileLoader(&loader)? };
    let builder: IDWriteFontSetBuilder1 = unsafe { f5.CreateFontSetBuilder()? }.cast()?;
    for data in BUNDLED {
        // Its bytes are the program's own, there for as long as it runs: nothing to own them.
        let file = unsafe { loader.CreateInMemoryFontFileReference(&f5, data.as_ptr().cast(), data.len() as u32, None)? };
        unsafe { builder.AddFontFile(&file)? };
    }
    let set = unsafe { builder.CreateFontSet()? };
    unsafe { f5.CreateFontCollectionFromFontSet(&set)? }.cast()
}

/// Runs `f` on this thread's faces, made first if they aren't; none if DirectWrite can't be had.
fn with<T>(f: impl FnOnce(&mut Fonts) -> Option<T>) -> Option<T> {
    if FAILED.get() {
        return None;
    }
    FONTS.with_borrow_mut(|fonts| {
        if fonts.is_none() {
            match Fonts::new() {
                Ok(made) => *fonts = Some(made),
                Err(e) => {
                    say_once(format!("the feeds' letters are their own, as DirectWrite can't be had ({e})"));
                    FAILED.set(true);
                    return None;
                }
            }
        }
        f(fonts.as_mut()?)
    })
}

/// The face `cast`'s set in on this thread, if one of its cuts is installed.
pub(super) fn pick(cast: &'static Cast) -> Option<Font> {
    with(|f| {
        let slot = f.pick(cast)?;
        let cap = f.loaded[slot].1.as_ref()?.cap;
        Some(Font { slot, cap })
    })
}

/// How far the pen goes for `c` in `font`, in ems; none if it hasn't the letter.
pub(super) fn advance(font: Font, c: char) -> Option<f32> {
    with(|f| f.glyph(font.slot, c).map(|(_, a)| a))
}

/// Letter `c`'s outline, in ems: runs of points from its pen's place on the line it stands on, down as y goes, and how far the pen goes for it.
/// None if the face hasn't the letter.
pub(super) fn outline(font: Font, c: char) -> Option<(Runs, f32)> {
    with(|f| {
        let (g, wide) = f.glyph(font.slot, c)?;
        let face = &f.loaded[font.slot].1.as_ref()?.face;
        let runs = Rc::new(RefCell::new(Vec::new()));
        let pen: ID2D1SimplifiedGeometrySink = Pen { runs: runs.clone(), at: Cell::new((0.0, 0.0)) }.into();
        let (g, still) = (g, 0.0f32);
        unsafe { face.GetGlyphRunOutline(1.0, &g, Some(&still), None, 1, false, false, &pen) }.ok()?;
        drop(pen);
        Some((runs.take(), wide))
    })
}

/// An outline: runs of points, each back to its own first.
type Runs = Vec<Vec<(f32, f32)>>;

/// What DirectWrite draws an outline with: it writes down where it's been, a curve as a few lines.
#[windows_core::implement(ID2D1SimplifiedGeometrySink)]
struct Pen {
    runs: Rc<RefCell<Runs>>,
    at: Cell<(f32, f32)>,
}

/// How many lines a curve of a letter's is: a letter as tall as the screen's still round.
const BENDS: usize = 8;

impl ID2D1SimplifiedGeometrySink_Impl for Pen_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}

    fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}

    fn BeginFigure(&self, from: &Vector2, _: D2D1_FIGURE_BEGIN) {
        self.at.set((from.X, from.Y));
        self.runs.borrow_mut().push(vec![(from.X, from.Y)]);
    }

    fn AddLines(&self, points: *const Vector2, many: u32) {
        let points = unsafe { std::slice::from_raw_parts(points, many as usize) };
        if let (Some(run), Some(last)) = (self.runs.borrow_mut().last_mut(), points.last()) {
            run.extend(points.iter().map(|p| (p.X, p.Y)));
            self.at.set((last.X, last.Y));
        }
    }

    fn AddBeziers(&self, curves: *const D2D1_BEZIER_SEGMENT, many: u32) {
        for c in unsafe { std::slice::from_raw_parts(curves, many as usize) } {
            let (p, a, b, q) = (self.at.get(), (c.point1.X, c.point1.Y), (c.point2.X, c.point2.Y), (c.point3.X, c.point3.Y));
            if let Some(run) = self.runs.borrow_mut().last_mut() {
                run.extend((1..=BENDS).map(|i| i as f32 / BENDS as f32).map(|t| {
                    let u = 1.0 - t;
                    let of = |p: f32, a: f32, b: f32, q: f32| u * u * u * p + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * q;
                    (of(p.0, a.0, b.0, q.0), of(p.1, a.1, b.1, q.1))
                }));
            }
            self.at.set(q);
        }
    }

    fn EndFigure(&self, _: D2D1_FIGURE_END) {}

    fn Close(&self) -> windows_core::Result<()> {
        Ok(())
    }
}

/// How much nearer (less than none) `b` goes to `a` before it in `font` than their widths say, in ems.
pub(super) fn kern(font: Font, a: char, b: char) -> f32 {
    with(|f| Some(f.kern(font.slot, a, b))).unwrap_or(0.0)
}

/// `c`'s picture in `font`, `em` pixels an em, leaning `lean`, `grow` pixels thicker each side, `phase` quarters of a pixel in:
/// its corner from the pen's place on the capitals' top, and its cover.
pub(super) fn mask(font: Font, c: char, em: f32, lean: f32, grow: f32, phase: u8) -> Option<Rc<Mask>> {
    with(|f| f.mask(font.slot, c, em, lean, grow, phase))
}

/// Our own letters on this thread, whatever's installed, until the feed's closed: for a picture of the feeds as they were before
/// they had Windows' faces (a preview's, with `PMS_FONTS_OFF`).
#[cfg(test)]
pub(crate) fn off() {
    FAILED.set(true);
}

/// How many bytes the letters' pictures on this thread hold now, for measuring.
#[cfg(test)]
pub(crate) fn held() -> usize {
    FONTS.with_borrow(|f| f.as_ref().map_or(0, |f| f.bytes))
}

/// Runs `draw` without keeping the letters' pictures it makes: for a picture that's kept itself, drawn once (a title in chrome),
/// whose letters needn't be.
pub(crate) fn passing<T>(draw: impl FnOnce() -> T) -> T {
    let was = KEEP.replace(false);
    let out = draw();
    KEEP.set(was);
    out
}

/// Lets go of the thread's faces, its factory and every letter's picture: the pop-out's closed.
pub(super) fn forget() {
    FONTS.with_borrow_mut(|f| *f = None);
    FAILED.set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARIAL: Cast = Cast { role: "a test's words", cuts: &[Cut::new("No Such Face At All", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
    const NONE: Cast = Cast { role: "a test's lost words", cuts: &[Cut::new("No Such Face At All", 700, NORMAL)], track: 0.0 };

    /// The face we bring is the one its SOURCE.txt says, and it's set from memory, whatever's installed.
    #[test]
    fn the_bundled_face_is_the_one_fetched_and_is_set_from_memory() {
        use sha2::Digest;
        let hash: String = sha2::Sha256::digest(BUNDLED[0]).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hash, "8ba32f6d6a96fb8dbc92fc1acfbc4d2123d5348063d89b2c3dd784e7afcb81af");
        const SHRIKHAND: Cast = Cast { role: "a test's bundled words", cuts: &[Cut::new("Shrikhand", 400, NORMAL)], track: 0.0 };
        let font = pick(&SHRIKHAND).expect("Shrikhand, from memory");
        assert!(advance(font, 'P').is_some_and(|a| a > 0.2) && mask(font, 'P', 40.0, 0.0, 0.0, 0).is_some_and(|m| m.w > 10));
        forget();
    }

    #[test]
    fn a_cast_is_set_in_its_first_installed_cut_and_a_lost_one_in_none() {
        let Some(font) = pick(&ARIAL) else { return };
        assert!(font.cap > 0.6 && font.cap < 0.8, "Arial's capitals are about 0.72 of its size: {}", font.cap);
        assert_eq!(pick(&NONE), None);
        // Its figures all as wide as each other, as a ticker's want; and A and V nearer than their widths.
        let zero = advance(font, '0').unwrap();
        assert!(('1'..='9').all(|d| advance(font, d) == Some(zero)));
        assert!(kern(font, 'A', 'V') < 0.0, "{}", kern(font, 'A', 'V'));
        assert_eq!(kern(font, 'H', 'H'), 0.0);
        // A capital's picture is as tall as its capitals, from their top.
        let em = 40.0;
        let m = mask(font, 'H', em, 0.0, 0.0, 0).unwrap();
        let rows: Vec<usize> = (0..m.h).filter(|y| (0..m.w).any(|x| m.a[y * m.w + x] > 128)).collect();
        let (top, foot) = (m.y + rows[0] as i32, m.y + *rows.last().unwrap() as i32 + 1);
        assert!(top.abs() <= 1 && (foot - (font.cap * em).round() as i32).abs() <= 1, "{top}..{foot}");
        // Grown, it's bigger each side; and the pictures go when the feed does.
        let g = mask(font, 'H', em, 0.0, 3.0, 0).unwrap();
        assert!(g.w >= m.w + 6 && g.x <= m.x - 3);
        forget();
        assert!(FONTS.with_borrow(Option::is_none));
    }

    /// What the faces cost the feeds' thread, for measuring (built optimized, as money's `costs` says): making the factory and
    /// finding the faces; every letter of two channels' words, at the sizes their feeds draw them, the first time and again; the
    /// kerning of a ticker's worth of pairs; the bytes the pictures hold; and the process's private bytes along the way, the
    /// factory let go of at the end.
    #[test]
    #[ignore = "measures"]
    fn costs() {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let private = || {
            let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
            c.PrivateUsage as f64 / 1048576.0
        };
        static CASTS: [Cast; 4] = [
            Cast { role: "costs: ticker", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED)], track: 0.0 },
            Cast { role: "costs: words", cuts: &[Cut::new("Arial", 700, NORMAL)], track: 0.0 },
            Cast { role: "costs: titles", cuts: &[Cut::new("Arial", 900, NORMAL)], track: 0.0 },
            Cast { role: "costs: weather", cuts: &[Cut::new("Segoe UI", 600, NORMAL)], track: 0.0 },
        ];
        let letters: Vec<char> = ('A'..='Z').chain('0'..='9').chain(".,:%$&@-!?'".chars()).collect();
        let before = private();
        let t = std::time::Instant::now();
        let fonts: Vec<Font> = CASTS.iter().filter_map(pick).collect();
        println!("factory and {} faces: {:.1} ms, {:+.2} MB private", fonts.len(), t.elapsed().as_secs_f64() * 1000.0, private() - before);
        let sizes: [(usize, &[f32], f32, f32); 4] = [(0, &[16.0, 40.0], 0.0, 0.0), (1, &[16.0, 24.0], 0.0, 0.0), (2, &[50.0, 100.0], 0.12, 10.0), (3, &[8.0, 10.0, 11.0, 12.0, 14.0, 16.0, 40.0, 46.0], 0.0, 0.0)];
        for again in [false, true] {
            let t = std::time::Instant::now();
            let mut n = 0;
            for (i, caps, lean, grow) in sizes {
                for cap in caps {
                    let em = cap / fonts[i].cap;
                    for c in &letters {
                        for phase in 0..4 {
                            n += usize::from(mask(fonts[i], *c, em, lean, 0.0, phase).is_some());
                            if grow > 0.0 && phase == 0 {
                                n += usize::from(mask(fonts[i], *c, em, lean, grow, phase).is_some());
                            }
                        }
                    }
                }
            }
            let bytes = FONTS.with_borrow(|f| f.as_ref().map_or(0, |f| f.bytes));
            println!("{n} letters' pictures {}: {:.1} ms, {:.2} MB held, {:+.2} MB private", if again { "again" } else { "made" }, t.elapsed().as_secs_f64() * 1000.0, bytes as f64 / 1048576.0, private() - before);
        }
        let t = std::time::Instant::now();
        let pairs: usize = letters.iter().flat_map(|a| letters.iter().map(move |b| (*a, *b))).take(600).map(|(a, b)| usize::from(kern(fonts[0], a, b) != 0.0)).sum();
        println!("600 pairs' kerning: {:.1} ms ({pairs} kerned)", t.elapsed().as_secs_f64() * 1000.0);
        forget();
        println!("let go of: {:+.2} MB private", private() - before);
        // Opened and closed again, as a card is, ten times: what stays shouldn't grow.
        for _ in 0..10 {
            let fonts: Vec<Font> = CASTS.iter().filter_map(pick).collect();
            for (f, c) in fonts.iter().flat_map(|f| letters.iter().map(move |c| (f, c))) {
                mask(*f, *c, 30.0, 0.0, 2.0, 0);
            }
            forget();
        }
        println!("opened and let go of ten times more: {:+.2} MB private", private() - before);
    }

    /// A sheet of faces, for choosing: each of the cuts in `PMS_FONTS_CUTS` (family:weight:width, by commas, or the faces Windows
    /// 10 and 11 have that stand in for TV's) setting the same words, at the sizes the feeds draw them, as raw RGB 640 wide in
    /// `PMS_FONTS_OUT` (a file), with how tall it is in its name. Nothing without it.
    #[test]
    #[ignore = "writes a picture, for looking at"]
    fn specimen() {
        use crate::feed::pic::Pic;
        use crate::feed::sans::Face;
        let Some(out) = std::env::var_os("PMS_FONTS_OUT").map(std::path::PathBuf::from) else { return };
        let asked = std::env::var("PMS_FONTS_CUTS").unwrap_or_else(|_| "Arial:700:5,Arial Black:900:5,Bahnschrift:700:3,Bahnschrift:600:3,Bahnschrift:700:5,Franklin Gothic Medium:500:5,Impact:400:5,Segoe UI:600:5,Segoe UI:700:5,Segoe UI Black:900:5,Tahoma:700:5,Verdana:700:5,Trebuchet MS:700:5".into());
        let words = std::env::var("PMS_FONTS_WORDS").unwrap_or_else(|_| "BAD MONEY: S&PEE 5,766.12 ▲1.23 AV TO 69°F".into());
        let cuts: Vec<Cut> = asked.split(',').filter_map(|c| {
            let mut p = c.split(':');
            let family: &'static str = Box::leak(p.next()?.trim().to_string().into_boxed_str());
            Some(Cut::new(family, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        }).collect();
        let sizes = [12.0, 16.0, 24.0, 40.0];
        let row = |cap: f32| (cap * 1.5) as usize + 4;
        let tall: usize = cuts.len() * (sizes.iter().map(|c| row(*c)).sum::<usize>() + 8);
        let mut p = Pic::new(640, tall);
        p.rect(0, 0, 640, tall as i32, [12, 26, 78]);
        let mut y = 4;
        for cut in &cuts {
            let cast: &'static Cast = Box::leak(Box::new(Cast { role: Box::leak(format!("specimen {cut}").into_boxed_str()), cuts: Box::leak(vec![*cut].into_boxed_slice()), track: 0.0 }));
            for cap in sizes {
                let face = Face::new(cap, cap * 0.18).cast(cast);
                let said = if cap == sizes[0] { format!("{cut}: {words}") } else { words.clone() };
                face.draw(&mut p, &said, 8, y as i32 + (cap * 0.2) as i32, [255, 255, 255]);
                y += row(cap);
            }
            y += 8;
        }
        let rgb: Vec<u8> = (0..tall).flat_map(|yy| (0..640).map(move |x| (x, yy))).flat_map(|(x, yy)| p.get(x, yy)).collect();
        std::fs::write(out.with_file_name(format!("{}-640x{tall}.rgb", out.file_stem().unwrap().to_string_lossy())), rgb).unwrap();
    }
}
