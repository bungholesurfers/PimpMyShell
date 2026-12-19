//! What can go in the console on channel 304 (the PIMPBOX), and which does: each of Doom's games POOM plays (an IWAD in
//! wads.rs's folder), and ROCK, once its data's here (rock.rs). The console's own pms-pimpbox/src/games.rs says how each is
//! played; this is the daemon's and the settings' side of it.
//!
//! Which is chosen is kept where the console's choice of WAD always was, `chosen.txt` in its WADs folder: a WAD's name, as it
//! was; or `rock`, and under it the WAD POOM plays when ROCK isn't in (a version from before ROCK finds no WAD called that, and
//! plays the one it would anyway). With the console's home put somewhere else (PMS_POOM_HOME, PGO training), so is the choice.
//!
//! ATTRACT (`Attract`) is here too: the console going round its games by itself while nobody plays.

use std::path::PathBuf;

/// A game, and for POOM which of Doom's games: what's in the console.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cartridge {
    /// POOM, playing the IWAD at this path.
    Poom(PathBuf),
    Rock,
}

/// How ROCK is written: in the choice, and on the console's command line and screen.
const ROCK: &str = "rock";

/// A program the console runs its games with: the PIMPBOX card's PROGRAM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Program {
    /// POOM on room, for Doom's games.
    Poom,
    /// ROCK, for its one.
    Rock,
}

impl Program {
    /// As the PIMPBOX's card says it.
    pub fn name(self) -> &'static str {
        match self {
            Program::Poom => "POOM (ROOM)",
            Program::Rock => "ROCK",
        }
    }
}

impl Cartridge {
    /// The one `said` says (as `said` has it).
    pub fn from_said(said: &str) -> Cartridge {
        if said == ROCK { Cartridge::Rock } else { Cartridge::Poom(PathBuf::from(said)) }
    }

    /// As the console's told it: the IWAD's path, or `rock`.
    pub fn said(&self) -> std::ffi::OsString {
        match self {
            Cartridge::Poom(iwad) => iwad.clone().into_os_string(),
            Cartridge::Rock => ROCK.into(),
        }
    }

    /// What it's called, for the TVs and the settings.
    pub fn title(&self) -> String {
        match self {
            Cartridge::Poom(iwad) => crate::wads::title(&iwad.file_name().unwrap_or_default().to_string_lossy()),
            Cartridge::Rock => "ROCK".into(),
        }
    }

    /// The program that plays it, as the PIMPBOX's card says: POOM on room, or ROCK.
    pub fn program(&self) -> &'static str {
        self.runs().name()
    }

    /// The program that plays it.
    pub fn runs(&self) -> Program {
        match self {
            Cartridge::Poom(_) => Program::Poom,
            Cartridge::Rock => Program::Rock,
        }
    }

    /// The game it is, as the PIMPBOX card's GAME list says: the WAD's title, or for ROCK its own name again. The game's real
    /// name is Pangea Software's trademark, which its licence doesn't grant, so it's ROCK wherever we name it;
    /// the credits say what it is.
    pub fn game_name(&self) -> String {
        match self {
            Cartridge::Poom(_) => self.title(),
            Cartridge::Rock => self.title(),
        }
    }

    /// Its program's file, beside the daemon's (parts.rs).
    pub fn part(&self) -> &'static str {
        match self {
            Cartridge::Poom(_) => crate::parts::POOM,
            Cartridge::Rock => crate::parts::ROCK,
        }
    }

    /// Its sandbox.
    pub fn helper(&self) -> crate::sandbox::Helper {
        match self {
            Cartridge::Poom(_) => crate::sandbox::Helper::Poom,
            Cartridge::Rock => crate::sandbox::Helper::Rock,
        }
    }

    /// For the record: the WAD's file name, or ROCK.
    pub fn name(&self) -> String {
        match self {
            Cartridge::Poom(iwad) => iwad.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Cartridge::Rock => "ROCK".into(),
        }
    }

    /// The game's id, as the settings know it (config's `PIMPBOX_GAMES`): "poom", whichever of Doom's games, or "rock".
    pub fn id(&self) -> &'static str {
        match self {
            Cartridge::Poom(_) => "poom",
            Cartridge::Rock => ROCK,
        }
    }

    /// What the console calls its game when it says what's happened to it: `POOM played`, `ROCK showed race 2`.
    pub fn word(&self) -> &'static str {
        match self {
            Cartridge::Poom(_) => "POOM",
            Cartridge::Rock => "ROCK",
        }
    }
}

/// ATTRACT: the console going round its games by itself while nobody plays, a round of each, in the settings' order
/// (`[pimpbox] attract_games`), from the one that's in it. A round is so many of what the game shows by itself, as the settings
/// say (`[pimpbox] attract_round`, two of each unless they say): POOM's demos, its speed demos or the game's own, and ROCK's
/// self-running races, each counted as the console says it's over (`POOM showed demo <n>`, `ROCK showed race <n>`, or the
/// console's clock's, for a game that's said nothing of one for too long). What it puts in the console isn't chosen
/// (chosen.txt): that waits, as it was.
///
/// It stops when somebody plays (a key or a mouse button at the game: the console's `<GAME> played`) or picks a game (on a
/// remote, or in the settings), and when its key on the PIMPBOX card is pressed; and it's on again only by that key, or at the
/// next start if the settings say (`[pimpbox] attract`). Stopped by playing or by its key, the game it was showing stays in the
/// console, and is chosen, so that the remote and the settings say what's in it. A game that falls over while it's shown is
/// passed by until ATTRACT's next switched on. With nobody watching, the game rests and its round doesn't go on, so nothing's
/// switched for nobody. With one game, that one's rounds go on and on, as it would without.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attract {
    going: Going,
    /// The game it's put in the console, while it's on.
    showing: Option<Cartridge>,
    /// How many of its demos or races that game's shown since its round began: once they're a round, on to the next.
    seen: u32,
    /// The games, by id, that fell over while it showed them.
    broken: Vec<&'static str>,
    /// How many times it's been switched on or off: the console's told each time, and says so over its picture.
    pub changes: u32,
    /// Stopped by somebody's playing or picking a game: to be said on a card.
    news: Option<Going>,
    /// Stopped with this in the console, which stays: to be chosen.
    left: Option<Cartridge>,
}

/// Whether ATTRACT's on, and if it isn't, why.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Going {
    /// Off by its key, or by the settings at the start.
    #[default]
    Off,
    On,
    /// Off: somebody played.
    Played,
    /// Off: somebody picked a game.
    Picked,
}

impl Going {
    /// As the console and the PIMPBOX card are told it: `on`, `off`, `played`, `picked`.
    pub fn said(self) -> &'static str {
        match self {
            Going::Off => "off",
            Going::On => "on",
            Going::Played => "played",
            Going::Picked => "picked",
        }
    }
}

impl Attract {
    /// As it is when PimpMyShell starts: on, if the settings say.
    pub fn new(on: bool) -> Attract {
        Attract { going: if on { Going::On } else { Going::Off }, ..Attract::default() }
    }

    pub fn going(&self) -> Going {
        self.going
    }

    pub fn is_on(&self) -> bool {
        self.going == Going::On
    }

    /// While it's on, the game it's put in the console.
    pub fn showing(&self) -> Option<&Cartridge> {
        self.showing.as_ref().filter(|_| self.is_on())
    }

    /// Its key on the PIMPBOX card: off if it's on, and on if it isn't, from `in_console` (what's in the console now, if that's
    /// known; else what it left there, or what's chosen), with every game in it again.
    pub fn press(&mut self, in_console: Option<&Cartridge>) {
        if self.is_on() {
            self.stop(Going::Off);
        } else {
            let showing = in_console.cloned().or_else(|| self.left.take());
            *self = Attract { going: Going::On, showing, changes: self.changes + 1, ..Attract::default() };
        }
    }

    fn stop(&mut self, why: Going) {
        if !self.is_on() {
            return;
        }
        // A game picked is the one that goes in; otherwise what's in stays.
        self.left = self.showing.take().filter(|_| why != Going::Picked);
        (self.going, self.seen) = (why, 0);
        self.changes += 1;
        if why != Going::Off {
            self.news = Some(why);
        }
    }

    /// Somebody pressed a key or a button at the game.
    pub fn played(&mut self) {
        self.stop(Going::Played);
    }

    /// Somebody picked a game.
    pub fn picked(&mut self) {
        self.stop(Going::Picked);
    }

    /// The console said its game (`word`: POOM, ROCK) has shown a demo or a race to its end: if that's the one it's showing, one
    /// more of its round.
    pub fn shown(&mut self, word: &str) {
        if self.is_on() && self.showing.as_ref().is_none_or(|c| c.word() == word) {
            self.seen += 1;
        }
    }

    /// The console said its game (`word`) fell over, or couldn't be started: passed by from now on, while it's on.
    pub fn fell_over(&mut self, word: &str) {
        let id = match word {
            "POOM" => "poom",
            "ROCK" => ROCK,
            _ => return,
        };
        if self.is_on() && !self.broken.contains(&id) {
            self.broken.push(id);
        }
    }

    /// What goes in the console. While it's on, the game it's showing, of those in `here` (the games there are, in the console's
    /// order, POOM with the WAD it plays) that `wanted` names (the settings' ids, in their order) and that haven't fallen over: the
    /// chosen one first, if it's one of them, and the next of them each time a round's over, a round of each being as many demos
    /// or races as `round` says. Off, or with none of them, the one that's `chosen`.
    pub fn game(&mut self, here: &[Cartridge], wanted: &[String], round: &crate::config::AttractRound, chosen: Option<&Cartridge>) -> Option<Cartridge> {
        if !self.is_on() {
            return chosen.cloned();
        }
        let games: Vec<&Cartridge> = wanted.iter().filter_map(|id| here.iter().find(|c| c.id() == id)).filter(|c| !self.broken.contains(&c.id())).collect();
        if games.is_empty() {
            (self.showing, self.seen) = (None, 0);
            return chosen.cloned();
        }
        let at = self.showing.as_ref().and_then(|s| games.iter().position(|c| c.id() == s.id()));
        let over = self.showing.as_ref().is_some_and(|s| self.seen >= round.of(s.id()));
        let to = match at {
            Some(i) if over => (i + 1) % games.len(),
            Some(i) => i,
            // Not one of them, yet or any more: the chosen one, if it is, and else the first.
            None => chosen.and_then(|c| games.iter().position(|r| r.id() == c.id())).unwrap_or(0),
        };
        // A round begins: of the next game, or of the same one again, with no other to go to.
        if over || at != Some(to) {
            self.seen = 0;
        }
        self.showing = Some(games[to].clone());
        self.showing.clone()
    }

    /// What it's been stopped by since this was last asked, for a card to say: somebody playing, or picking a game.
    pub fn take_news(&mut self) -> Option<Going> {
        self.news.take()
    }

    /// The game it left in the console when it stopped, if it hasn't been asked for since: to be chosen, so that it stays.
    pub fn take_left(&mut self) -> Option<Cartridge> {
        self.left.take()
    }
}

/// The PIMPBOX's mark, as its program file's icon is drawn (the boot animation's, in pms-pimpbox's boot crate): from the same dots
/// and colors, for the cards its notices are on.
#[path = "../../pms-pimpbox/boot/src/icon.rs"]
#[allow(dead_code)]
mod mark;

/// The mark as a PNG, `side` pixels square.
fn logo_png(side: u32) -> Result<Vec<u8>, String> {
    let pixels: Vec<u8> = mark::pixels(side, mark::colors(mark::Look::Mark), mark::shape()).into_iter().flatten().collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut w| w.write_image_data(&pixels)).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The mark as a file (`pimpbox-128.png` in %LOCALAPPDATA%\PimpMyShell): the logo on the PIMPBOX's notices in the taskbar, as
/// PTV's have PTV's.
pub fn logo_file() -> Result<PathBuf, String> {
    let dir = pms_tap::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let logo = dir.join("pimpbox-128.png");
    let png = logo_png(128)?;
    if std::fs::read(&logo).ok().as_deref() != Some(png.as_slice()) {
        std::fs::write(&logo, png).map_err(|e| format!("{}: {e}", logo.display()))?;
    }
    Ok(logo)
}

/// Everything that can go in: the WADs, by name, and then ROCK if it's here. The order the remote goes round them in.
pub fn list() -> Vec<Cartridge> {
    let dir = crate::wads::dir();
    let mut all: Vec<Cartridge> = crate::wads::list().into_iter().map(|w| Cartridge::Poom(dir.join(w))).collect();
    if crate::rock::installed() {
        all.push(Cartridge::Rock);
    }
    all
}

/// `list`, as it was found no more than a second ago: for the daemon, which says what's in the PIMPBOX card's lists every turn of
/// its loop (as wads::chosen_lately says, why).
pub fn list_lately() -> Vec<Cartridge> {
    static LAST: std::sync::Mutex<Option<(std::time::Instant, Vec<Cartridge>)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, found)) = last.as_ref().filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)) {
        return found.clone();
    }
    let found = list();
    *last = Some((std::time::Instant::now(), found.clone()));
    found
}

/// The programs that have a game in `all` (as `list` has them), in the PIMPBOX card's order: POOM, with a WAD; ROCK, with its
/// data.
pub fn programs(all: &[Cartridge]) -> Vec<Program> {
    let mut found = Vec::new();
    for program in all.iter().map(Cartridge::runs) {
        if !found.contains(&program) {
            found.push(program);
        }
    }
    found
}

/// The games of `all` that `program` plays: POOM's WADs, in their order; ROCK's one.
pub fn games_of(all: &[Cartridge], program: Program) -> Vec<&Cartridge> {
    all.iter().filter(|c| c.runs() == program).collect()
}

/// What the PIMPBOX card's drop-downs list, as the TV's info says it for the card: a line for each, `programs` and `games`, with
/// where in it the one that's `in_console` is (nothing, if it isn't), and then what's in it, each after a tab. The programs that
/// have games in `all`; and the games of the one that's in. A pick from them comes back by where it is (`picked`).
pub fn lists(all: &[Cartridge], in_console: Option<&Cartridge>) -> String {
    let programs = programs(all);
    let program = in_console.map(Cartridge::runs);
    let games = program.map(|p| games_of(all, p)).unwrap_or_default();
    let at = |i: Option<usize>| i.map(|i| i.to_string()).unwrap_or_default();
    let mut text = format!("programs\t{}", at(program.and_then(|p| programs.iter().position(|q| *q == p))));
    for p in &programs {
        text.push('\t');
        text.push_str(p.name());
    }
    text.push_str(&format!("\ngames\t{}", at(in_console.and_then(|c| games.iter().position(|g| *g == c)))));
    for g in &games {
        text.push('\t');
        text.push_str(&g.game_name());
    }
    text.push('\n');
    text
}

/// What's been picked from the PIMPBOX card's drop-downs (`pick`, by where it is in what `lists` said of `all`): a program, the game
/// it plays: what's in, if it's that program's; else, for POOM, the WAD it plays (`poom_plays`), or its first; ROCK, its one. A
/// game, that game. None for one that isn't there (any more).
pub fn picked(all: &[Cartridge], in_console: Option<&Cartridge>, poom_plays: Option<&Cartridge>, pick: pms_screen::Pick) -> Option<Cartridge> {
    let programs = programs(all);
    match pick {
        pms_screen::Pick::Program(at) => {
            let program = *programs.get(at as usize)?;
            let games = games_of(all, program);
            let now = [in_console, poom_plays].into_iter().flatten().find(|c| games.contains(c));
            now.or_else(|| games.first().copied()).cloned()
        }
        pms_screen::Pick::Game { program, game } => games_of(all, *programs.get(program as usize)?).get(game as usize).map(|c| (*c).clone()),
    }
}

/// Whether the choice says ROCK.
fn says_rock(choice: &str) -> bool {
    choice.lines().next().is_some_and(|l| l.trim().eq_ignore_ascii_case(ROCK))
}

/// What's in the console: what was chosen, while it's here; else the WAD POOM would play (wads::chosen), and else ROCK, if
/// that's all there is.
pub fn chosen() -> Option<Cartridge> {
    chosen_by(&choice().unwrap_or_default())
}

/// The choice, as it's written (chosen.txt): nothing, before there's been one; None if it couldn't be read just then.
fn choice() -> Option<String> {
    match std::fs::read(crate::wads::dir().join("chosen.txt")) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// `chosen`, by what the choice says.
fn chosen_by(choice: &str) -> Option<Cartridge> {
    let rock = crate::rock::installed();
    if rock && says_rock(choice) {
        return Some(Cartridge::Rock);
    }
    crate::wads::chosen().map(Cartridge::Poom).or_else(|| rock.then_some(Cartridge::Rock))
}

/// A game's just been chosen here: `chosen_lately` looks again at once.
static CHOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What's chosen, as `chosen_lately` finds it: the game that's in, and the choice as it's written (`choice`). Only the choice says
/// whether somebody's chosen since: the game changes by itself too, as WADs come and go (it's the one POOM would play, or ROCK,
/// when the choice names none that's here).
pub type Choice = (Option<Cartridge>, Option<String>);

/// `chosen`, with the choice as it's written, as they were found no more than a second ago, or just now if this process has
/// chosen another since: for the daemon, which asks every turn of its loop (as wads::chosen_lately says, why).
pub fn chosen_lately() -> Choice {
    static LAST: std::sync::Mutex<Option<(std::time::Instant, Choice)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let chose = CHOSE.swap(false, std::sync::atomic::Ordering::Relaxed);
    if let Some((_, found)) = last.as_ref().filter(|(at, _)| !chose && at.elapsed() < std::time::Duration::from_secs(1)) {
        return found.clone();
    }
    let words = choice();
    let found = (chosen_by(words.as_deref().unwrap_or_default()), words);
    *last = Some((std::time::Instant::now(), found.clone()));
    found
}

/// Plays `cartridge` from now on. ROCK is written above the WAD POOM plays, which stays POOM's for when ROCK's taken out.
pub fn choose(cartridge: &Cartridge) -> Result<(), String> {
    let chose = match cartridge {
        Cartridge::Poom(iwad) => crate::wads::choose(&iwad.file_name().unwrap_or_default().to_string_lossy()),
        Cartridge::Rock => {
            let dir = crate::wads::dir();
            let wad = crate::wads::chosen().and_then(|w| w.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join("chosen.txt"), format!("{ROCK}\n{wad}\n"))).map_err(|e| e.to_string())
        }
    };
    CHOSE.store(true, std::sync::atomic::Ordering::Relaxed);
    chose
}

/// The one after `now` in `all`, or the one before (`back`), round and round: what the remote's keys go to. None if there's
/// nothing else to go to.
pub fn next(all: &[Cartridge], now: Option<&Cartridge>, back: bool) -> Option<Cartridge> {
    let at = all.iter().position(|c| Some(c) == now)?;
    if all.len() < 2 {
        return None;
    }
    let to = (at + if back { all.len() - 1 } else { 1 }) % all.len();
    Some(all[to].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cartridge_comes_back_as_it_was_said() {
        for c in [Cartridge::Rock, Cartridge::Poom(PathBuf::from(r"C:\games\poom\wads\freedoom1.wad"))] {
            assert_eq!(Cartridge::from_said(&c.said().to_string_lossy()), c);
        }
    }

    #[test]
    fn the_choice_says_rock_on_its_first_line_only() {
        assert!(says_rock("rock\nfreedoom1.wad\n"));
        assert!(says_rock("ROCK"));
        assert!(!says_rock("freedoom1.wad"));
        assert!(!says_rock("freedoom1.wad\nrock"));
        assert!(!says_rock(""));
    }

    #[test]
    fn the_remote_goes_round_them_all() {
        let (a, b) = (Cartridge::Poom(PathBuf::from(r"C:\w\doom2.wad")), Cartridge::Poom(PathBuf::from(r"C:\w\freedoom1.wad")));
        let all = [a.clone(), b.clone(), Cartridge::Rock];
        assert_eq!(next(&all, Some(&a), false), Some(b.clone()));
        assert_eq!(next(&all, Some(&b), false), Some(Cartridge::Rock));
        assert_eq!(next(&all, Some(&Cartridge::Rock), false), Some(a.clone()));
        assert_eq!(next(&all, Some(&a), true), Some(Cartridge::Rock));
        assert_eq!(next(&all[..1], Some(&a), false), None, "nothing else");
        assert_eq!(next(&all, None, false), None);
        assert_eq!(Cartridge::Rock.title(), "ROCK");
        assert_eq!(a.title(), "Doom II");
        assert_eq!(Cartridge::Rock.said(), "rock");
        assert_eq!(a.said(), r"C:\w\doom2.wad");
    }

    /// The PIMPBOX card's PROGRAM list has the programs, and its GAME list the games of the one that's in: not one list of
    /// everything, twice.
    #[test]
    fn the_cards_lists_are_the_programs_and_the_games_of_the_one_thats_in() {
        let (a, b) = (doom2(), Cartridge::Poom(PathBuf::from(r"C:\w\freedoom1.wad")));
        let all = [a.clone(), b.clone(), Cartridge::Rock];
        assert_eq!(programs(&all), [Program::Poom, Program::Rock]);
        assert_eq!(games_of(&all, Program::Poom), [&a, &b]);
        assert_eq!(games_of(&all, Program::Rock), [&Cartridge::Rock]);
        assert_eq!(lists(&all, Some(&b)), "programs\t0\tPOOM (ROOM)\tROCK\ngames\t1\tDoom II\tFreedoom: Phase 1\n");
        assert_eq!(lists(&all, Some(&Cartridge::Rock)), "programs\t1\tPOOM (ROOM)\tROCK\ngames\t0\tROCK\n", "ROCK's one game");
        assert_eq!(lists(&all[2..], Some(&Cartridge::Rock)), "programs\t0\tROCK\ngames\t0\tROCK\n", "only the programs that have a game here");
        assert_eq!(lists(&all[..1], Some(&a)), "programs\t0\tPOOM (ROOM)\ngames\t0\tDoom II\n");
        assert_eq!(lists(&all, None), "programs\t\tPOOM (ROOM)\tROCK\ngames\t\n", "nothing in: nothing picked, and no games");
        assert_eq!(lists(&[], None), "programs\t\ngames\t\n");
    }

    #[test]
    fn a_pick_from_the_card_is_the_program_or_the_game_it_says() {
        use pms_screen::Pick;
        let (a, b) = (doom2(), Cartridge::Poom(PathBuf::from(r"C:\w\freedoom1.wad")));
        let all = [a.clone(), b.clone(), Cartridge::Rock];
        // A program: its game that's in; else, for POOM, the WAD it plays; else its first.
        assert_eq!(picked(&all, Some(&a), None, Pick::Program(1)), Some(Cartridge::Rock));
        assert_eq!(picked(&all, Some(&b), Some(&a), Pick::Program(0)), Some(b.clone()), "POOM's in: it stays as it is");
        assert_eq!(picked(&all, Some(&Cartridge::Rock), Some(&b), Pick::Program(0)), Some(b.clone()), "the WAD POOM plays");
        assert_eq!(picked(&all, Some(&Cartridge::Rock), None, Pick::Program(0)), Some(a.clone()));
        let gone = Cartridge::Poom(PathBuf::from(r"C:\w\gone.wad"));
        assert_eq!(picked(&all, Some(&Cartridge::Rock), Some(&gone), Pick::Program(0)), Some(a.clone()), "one that's gone is no WAD to play");
        assert_eq!(picked(&all, None, None, Pick::Program(1)), Some(Cartridge::Rock));
        // A game: of the program it says, whatever's in.
        assert_eq!(picked(&all, Some(&Cartridge::Rock), None, Pick::Game { program: 0, game: 1 }), Some(b.clone()));
        assert_eq!(picked(&all, Some(&a), None, Pick::Game { program: 1, game: 0 }), Some(Cartridge::Rock));
        assert_eq!(picked(&all[2..], None, None, Pick::Game { program: 0, game: 0 }), Some(Cartridge::Rock), "ROCK alone is the first program");
        // What isn't there is nothing.
        for nothing in [Pick::Program(2), Pick::Game { program: 2, game: 0 }, Pick::Game { program: 1, game: 1 }, Pick::Game { program: 0, game: 2 }] {
            assert_eq!(picked(&all, Some(&a), Some(&a), nothing), None, "{nothing:?}");
        }
        assert_eq!(picked(&[], None, None, Pick::Program(0)), None);
    }

    fn doom2() -> Cartridge {
        Cartridge::Poom(PathBuf::from(r"C:\w\doom2.wad"))
    }

    fn both() -> Vec<String> {
        vec!["poom".into(), "rock".into()]
    }

    /// A round of one demo, or one race.
    const ONE: crate::config::AttractRound = crate::config::AttractRound { poom: 1, rock: 1 };

    /// A round is as many demos or races as the settings say, two of each unless they say: counted only of the game that's in,
    /// and afresh for each round, of the next game or of the same one again.
    #[test]
    fn a_round_is_as_many_demos_or_races_as_the_settings_say() {
        let here = [doom2(), Cartridge::Rock];
        let usual = crate::config::AttractRound::default();
        assert_eq!((usual.poom, usual.rock, usual.of("poom"), usual.of("rock"), usual.of("duke")), (2, 2, 2, 2, 1));
        let mut a = Attract::new(true);
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(doom2()), "one demo isn't a round");
        a.shown("ROCK");
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(doom2()), "nor is a race of a game that isn't in");
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(Cartridge::Rock), "two are");
        a.shown("ROCK");
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(Cartridge::Rock), "the next one's round is its own, from none");
        a.shown("ROCK");
        assert_eq!(a.game(&here, &both(), &usual, Some(&doom2())), Some(doom2()));
        // Three races of ROCK, one demo of POOM; and a round's length changed halfway through is the new one.
        let mut a = Attract::new(true);
        let mine = crate::config::AttractRound { poom: 1, rock: 3 };
        assert_eq!(a.game(&here, &both(), &mine, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        for _ in 0..2 {
            a.shown("ROCK");
            assert_eq!(a.game(&here, &both(), &mine, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        }
        a.shown("ROCK");
        assert_eq!(a.game(&here, &both(), &mine, Some(&Cartridge::Rock)), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &usual, Some(&Cartridge::Rock)), Some(doom2()), "two now");
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &usual, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        // With one game, a round's over and the next begins with nothing counted.
        let mut a = Attract::new(true);
        for _ in 0..5 {
            assert_eq!(a.game(&[doom2()], &both(), &usual, Some(&doom2())), Some(doom2()));
            a.shown("POOM");
        }
        assert_eq!(a.seen, 1, "five demos: two rounds, and one of the third");
        // Stopped and on again by its key, nothing's counted.
        a.press(None);
        a.press(Some(&doom2()));
        assert_eq!(a.seen, 0);
    }

    #[test]
    fn attract_goes_round_the_games_a_round_each_from_the_chosen_one() {
        let here = [doom2(), Cartridge::Rock];
        let mut a = Attract::new(true);
        // From the one that's chosen: ROCK, then POOM, then ROCK again.
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock), "it stays until its round's over");
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock), "a round of a game that isn't the one it's showing is nobody's");
        a.shown("ROCK");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        // In the settings' order, not the console's.
        let mut a = Attract::new(true);
        let rock_first = vec!["rock".to_string(), "poom".to_string()];
        assert_eq!(a.game(&here, &rock_first, &ONE, Some(&doom2())), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &rock_first, &ONE, Some(&doom2())), Some(Cartridge::Rock));
        a.shown("ROCK");
        assert_eq!(a.game(&here, &rock_first, &ONE, Some(&doom2())), Some(doom2()), "round again");
        // Off, it's the chosen one; and what it shows is never chosen by it.
        let mut off = Attract::new(false);
        assert_eq!(off.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        off.shown("ROCK");
        assert_eq!(off.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        assert_eq!(off.showing(), None);
        assert_eq!((off.take_left(), off.take_news()), (None, None));
    }

    #[test]
    fn attract_passes_by_what_isnt_there_or_isnt_wanted_and_one_game_goes_on_and_on() {
        // Only POOM: its rounds go on, with nothing to switch to.
        let mut a = Attract::new(true);
        for _ in 0..3 {
            assert_eq!(a.game(&[doom2()], &both(), &ONE, Some(&doom2())), Some(doom2()));
            a.shown("POOM");
        }
        // ROCK left out in the settings: the same.
        let mut a = Attract::new(true);
        let here = [doom2(), Cartridge::Rock];
        assert_eq!(a.game(&here, &["poom".to_string()], &ONE, Some(&doom2())), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &["poom".to_string()], &ONE, Some(&doom2())), Some(doom2()));
        // The chosen one left out: the first that isn't, at once.
        let mut a = Attract::new(true);
        assert_eq!(a.game(&here, &["rock".to_string()], &ONE, Some(&doom2())), Some(Cartridge::Rock));
        // No game at all: nothing; and none of those it would go round: the chosen one.
        let mut a = Attract::new(true);
        assert_eq!(a.game(&[], &both(), &ONE, None), None);
        assert_eq!(a.game(&[doom2()], &[], &ONE, Some(&doom2())), Some(doom2()));
        assert!(a.is_on(), "still on, for when there's something to go round");
        // Another WAD for POOM is POOM still: it's the WAD it plays that goes in.
        let mut a = Attract::new(true);
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(doom2()));
        let free = Cartridge::Poom(PathBuf::from(r"C:\w\freedoom1.wad"));
        assert_eq!(a.game(&[free.clone(), Cartridge::Rock], &both(), &ONE, Some(&free)), Some(free));
    }

    #[test]
    fn a_game_that_falls_over_is_passed_by_until_attract_is_switched_on_again() {
        let here = [doom2(), Cartridge::Rock];
        let mut a = Attract::new(true);
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(Cartridge::Rock));
        a.fell_over("ROCK");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(doom2()), "on to the next at once, not after a round");
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(doom2()), "and never back to it");
        // Every game broken: the chosen one, as without ATTRACT (the console tries it again, as it would).
        a.fell_over("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        // Switched off and on again by its key: every game is back.
        a.press(Some(&doom2()));
        a.press(Some(&doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(Cartridge::Rock));
        // A word from no game it knows is nothing.
        a.fell_over("DOOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(Cartridge::Rock));
    }

    #[test]
    fn attract_stops_for_playing_and_picking_and_its_key_and_only_its_key_brings_it_back() {
        let here = [doom2(), Cartridge::Rock];
        let mut a = Attract::new(true);
        a.game(&here, &both(), &ONE, Some(&doom2()));
        a.shown("POOM");
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(Cartridge::Rock));
        let changes = a.changes;
        // Played: what it was showing stays, to be chosen, and a card says so.
        a.played();
        assert_eq!((a.going(), a.going().said()), (Going::Played, "played"));
        assert_eq!(a.changes, changes + 1, "the console's to be told");
        assert_eq!(a.take_left(), Some(Cartridge::Rock));
        assert_eq!(a.take_news(), Some(Going::Played));
        assert_eq!((a.take_left(), a.take_news()), (None, None), "once");
        // Stopped, nothing brings it back but its key: not a round, not another word.
        a.shown("ROCK");
        a.played();
        a.picked();
        assert_eq!((a.going(), a.changes, a.take_news()), (Going::Played, changes + 1, None));
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
        // Its key: on, from what's in the console; and off again, with no card (whoever pressed it knows), what's in staying.
        a.press(Some(&Cartridge::Rock));
        assert!(a.is_on());
        assert_eq!(a.game(&here, &both(), &ONE, Some(&doom2())), Some(Cartridge::Rock), "from what's in the console, not what's chosen");
        a.press(None);
        assert_eq!((a.going(), a.going().said(), a.take_news(), a.take_left()), (Going::Off, "off", None, Some(Cartridge::Rock)));
        // Picked: the game picked goes in, and nothing's left to be chosen.
        a.press(Some(&doom2()));
        a.game(&here, &both(), &ONE, Some(&doom2()));
        a.picked();
        assert_eq!((a.going().said(), a.take_left(), a.take_news()), ("picked", None, Some(Going::Picked)));
        assert_eq!(a.game(&here, &both(), &ONE, Some(&Cartridge::Rock)), Some(Cartridge::Rock));
    }

    #[test]
    fn the_pimpbox_logo_is_its_mark() {
        let png = logo_png(128).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height, info.color_type), (128, 128, png::ColorType::Rgba));
        // Orange in the middle of its square, and nothing in its corners, which are round.
        assert_eq!(pixels[3], 0, "a corner's clear");
        let paper = mark::colors(mark::Look::Mark).paper;
        assert!(pixels.chunks(4).any(|p| p[..3] == paper && p[3] == 255));
    }
}
