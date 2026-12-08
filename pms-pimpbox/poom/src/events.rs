//! What POOM says of a game somebody's playing, for the PIMPBOX's achievements (the daemon's achievements.rs): `pms-poom: event
//! <what> [key=value ...]`, a line each on its stderr, which the console passes on (LINK.md,
//! section 5a, has them all). Looked for after every tic, in the engine's own state and in three counts we added to it
//! (engine/NOTICE.md): the monsters killed and by what, the cheats entered, and the games begun.
//!
//! Only a game somebody's playing says anything: never a demo, whether the title loop's own or a speed demo, and never a game
//! over a network. And a game somebody's cheated in says nothing more but its cheats, from the cheat until a new game's begun
//! (from the menu: warping to a level is a cheat itself, and so is being in god mode or walking through walls at all).

use room::doom::d_player::PlayerT;

/// What the engine's `gamestate` is.
const LEVEL: i32 = 0;
const INTERMISSION: i32 = 1;
const FINALE: i32 = 2;

/// The engine, as it is after a tic: as much of it as what's said goes by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// A game somebody's playing: not a demo, nor over a network.
    pub playing: bool,
    pub state: i32,
    /// Doom II's kind of game, whose levels are MAP01 and on, and whose end is MAP30's.
    pub commercial: bool,
    pub episode: i32,
    pub map: i32,
    /// From 1, the easiest, to 5, nightmare.
    pub skill: i32,
    /// How long the level's gone on, in tics (35 a second).
    pub time: i32,
    pub alive: bool,
    pub dead: bool,
    pub health: i32,
    /// It's been hurt in the last tics: the red the screen goes.
    pub hurting: bool,
    /// Which of the nine weapons it has, in the engine's order (`WEAPONS`).
    pub weapons: [bool; 9],
    pub kills: (i32, i32),
    pub items: (i32, i32),
    pub secrets: (i32, i32),
    /// The level's par time, in seconds; 0 for none.
    pub par: i32,
    /// The level's being left by its secret exit.
    pub secret_exit: bool,
    /// In god mode, or walking through walls: cheating, however it came about.
    pub cheating: bool,
    /// What killed it, if it's dead: a monster (`monster`'s name), `self` (its own rocket, a barrel it shot), or `world` (slime, a
    /// crusher, nothing at all).
    pub killer: Option<String>,
    /// The engine's counts: games begun, cheats entered (and the last one's name), monsters killed.
    pub games: u32,
    pub cheats: u32,
    pub cheat: &'static str,
    pub killed: u32,
}

/// The weapons, as said, in the engine's order (`weapontype_t`).
pub const WEAPONS: [&str; 9] = ["fist", "pistol", "shotgun", "chaingun", "rocket", "plasma", "bfg", "chainsaw", "supershotgun"];

/// A monster's name, as said, by its `mobjtype`: the engine's own name for it (info.h's `MT_`), which is what it is in any game,
/// whatever that game calls it and however it looks there.
pub fn monster(mobjtype: i32) -> String {
    use room::doom::info::*;
    let name = match mobjtype {
        MT_PLAYER => "player",
        MT_POSSESSED => "possessed",
        MT_SHOTGUY => "shotguy",
        MT_VILE => "vile",
        MT_UNDEAD => "undead",
        MT_FATSO => "fatso",
        MT_CHAINGUY => "chainguy",
        MT_TROOP => "troop",
        MT_SERGEANT => "sergeant",
        MT_SHADOWS => "shadows",
        MT_HEAD => "head",
        MT_BRUISER => "bruiser",
        MT_KNIGHT => "knight",
        MT_SKULL => "skull",
        MT_SPIDER => "spider",
        MT_BABY => "baby",
        MT_CYBORG => "cyborg",
        MT_PAIN => "pain",
        MT_WOLFSS => "wolfss",
        MT_KEEN => "keen",
        MT_BOSSBRAIN => "bossbrain",
        MT_BARREL => "barrel",
        n => return format!("thing{n}"),
    };
    name.to_string()
}

fn weapon(n: i32) -> &'static str {
    usize::try_from(n).ok().and_then(|n| WEAPONS.get(n)).copied().unwrap_or("none")
}

/// A cheat's name, as said, by the letters that make it: and whether it's cheating (choosing the music, asking where you are or
/// how to get the powers aren't).
pub fn cheat(letters: &str) -> (&'static str, bool) {
    match letters {
        "iddqd" => ("god", true),
        "idkfa" => ("keys", true),
        "idfa" => ("ammo", true),
        "idspispopd" | "idclip" => ("noclip", true),
        "idchoppers" => ("chainsaw", true),
        "idclev" => ("warp", true),
        "iddt" => ("map", true),
        "idbehold" => ("help", false),
        "idmus" => ("music", false),
        "idmypos" => ("where", false),
        l if l.starts_with("idbehold") => ("power", true),
        _ => ("other", true),
    }
}

/// A level's name, as the game has it: `E1M1`, or `MAP01`.
fn level(look: &Look) -> String {
    if look.commercial { format!("MAP{:02}", look.map) } else { format!("E{}M{}", look.episode, look.map) }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// What it's seen so far, to say what's new after each tic.
#[derive(Default)]
pub struct Events {
    before: Option<Look>,
    /// The engine's counts as they were last looked at.
    games: u32,
    cheats: u32,
    killed: u32,
    /// This game's been cheated in: nothing of it counts.
    cheated: bool,
    /// It's been hurt since the level began.
    hurt: bool,
}

impl Events {
    /// Takes what the engine's counted so far as already seen: what happened before this was made isn't said.
    pub fn new(now: &Look) -> Events {
        Events { games: now.games, cheats: now.cheats, killed: now.killed, ..Events::default() }
    }

    /// The engine's count of monsters killed, as last looked at: those since are new.
    pub fn killed(&self) -> u32 {
        self.killed
    }

    /// What's new since the last tic, as the lines to say (without `pms-poom: event `): `now`, the engine as it is, and `kills`, the
    /// monsters killed since (`mobjtype`, and what killed it: the weapon of a player, -1 a monster, -2 nothing).
    pub fn after(&mut self, now: Look, kills: &[(i32, i32)]) -> Vec<String> {
        let mut said = Vec::new();
        let before = self.before.take().unwrap_or_else(|| now.clone());
        // A new game: nothing's been cheated in it yet. A cheat in the same tic (a warp) is, below.
        if now.games != self.games {
            self.games = now.games;
            self.cheated = false;
        }
        if now.cheats != self.cheats {
            self.cheats = now.cheats;
            let (name, cheating) = cheat(now.cheat);
            if cheating {
                self.cheated = true;
                if now.playing {
                    said.push(format!("cheat code={name}"));
                }
            }
        }
        self.cheated |= now.cheating;
        self.killed = now.killed;
        // A level begun, or begun again (after dying, its start comes back): nothing's hurt in it yet.
        let begun = now.state == LEVEL && (before.state != LEVEL || (before.episode, before.map) != (now.episode, now.map) || now.time < before.time);
        if begun {
            self.hurt = false;
        }
        if now.state == LEVEL && (now.hurting || (!begun && now.health < before.health)) {
            self.hurt = true;
        }
        if now.playing && !self.cheated {
            if now.state == LEVEL {
                for (mobjtype, by) in kills {
                    match *by {
                        by if by >= 0 => said.push(format!("kill monster={} weapon={}", monster(*mobjtype), weapon(by))),
                        -1 => said.push(format!("infight monster={}", monster(*mobjtype))),
                        _ => {}
                    }
                }
            }
            if !begun && now.state == LEVEL && before.state == LEVEL {
                if now.secrets.0 > before.secrets.0 {
                    said.push(format!("secret found={} of={}", now.secrets.0, now.secrets.1));
                }
                if now.alive {
                    for (name, _) in WEAPONS.iter().zip(now.weapons.iter().zip(before.weapons)).filter(|(_, (now, before))| **now && !before) {
                        said.push(format!("weapon got={name}"));
                    }
                }
            }
            if before.alive && now.dead {
                said.push(format!("died by={} map={} time={}", now.killer.as_deref().unwrap_or("world"), level(&now), now.time / 35));
            }
            // The level's left, alive: to the tally between levels, or straight to the end (an episode's last).
            if before.state == LEVEL && (now.state == INTERMISSION || now.state == FINALE) && !now.dead {
                said.push(format!(
                    "done map={} skill={} time={} par={} kills={}/{} items={}/{} secrets={}/{} health={} hurt={} exit={}",
                    level(&now),
                    now.skill,
                    now.time / 35,
                    now.par,
                    now.kills.0,
                    now.kills.1,
                    now.items.0,
                    now.items.1,
                    now.secrets.0,
                    now.secrets.1,
                    now.health,
                    yes(self.hurt),
                    if now.secret_exit { "secret" } else { "normal" }
                ));
            }
            // The end: an episode's (its finale follows its last level, and nothing else), or a Doom II game's, after MAP30 (its
            // other finales are only words between levels).
            if now.state == FINALE && before.state != FINALE && (!now.commercial || now.map == 30) {
                said.push(format!("ended episode={} map={} skill={}", now.episode, level(&now), now.skill));
            }
        }
        self.before = Some(now);
        said
    }
}

/// The par time of a level, in seconds, as the engine works it out for its tally (G_DoCompleted).
fn par(commercial: bool, episode: i32, map: i32) -> i32 {
    use room::doom::g_game::{cpars, pars};
    unsafe {
        if commercial {
            usize::try_from(map - 1).ok().and_then(|m| (*std::ptr::addr_of!(cpars)).get(m)).copied().unwrap_or(0)
        } else if (1..4).contains(&episode) {
            (*std::ptr::addr_of!(pars)).get(episode as usize).and_then(|e| e.get(usize::try_from(map).ok()?)).copied().unwrap_or(0)
        } else {
            usize::try_from(map).ok().and_then(|m| (*std::ptr::addr_of!(cpars)).get(m)).copied().unwrap_or(0)
        }
    }
}

/// The engine, as it is now.
///
/// # Safety
/// The engine's globals are read: only from the thread that runs it, between its tics.
pub unsafe fn look() -> Look {
    use room::doom::g_game as g;
    unsafe {
        let me = (*std::ptr::addr_of!(g::consoleplayer)).clamp(0, 3) as usize;
        let player: &PlayerT = &(*std::ptr::addr_of!(g::players))[me];
        let commercial = room::doom::doomstat::gamemode == room::doom::d_mode::commercial;
        let (episode, map) = (g::gameepisode, g::gamemap);
        let killer = (player.playerstate == 1).then(|| {
            let by = player.attacker as *const room::doom::p_telept::mobj_t;
            if by.is_null() {
                "world".to_string()
            } else if std::ptr::eq(by.cast::<u8>(), player.mo.cast::<u8>()) {
                "self".to_string()
            } else {
                monster((*by).mobjtype)
            }
        });
        let cheat = room::doom::m_cheat::PMS_LAST_CHEAT;
        let cheat = if cheat.is_null() {
            ""
        } else {
            match std::ffi::CStr::from_ptr((*cheat).sequence.as_ptr()).to_str() {
                Ok(letters) => cheat_letters(letters),
                Err(_) => "",
            }
        };
        Look {
            playing: g::usergame != 0 && g::demoplayback == 0 && g::netgame == 0,
            state: g::gamestate,
            commercial,
            episode,
            map,
            skill: g::gameskill + 1,
            time: room::doom::p_tick::leveltime,
            alive: player.playerstate == 0,
            dead: player.playerstate == 1,
            health: player.health,
            hurting: player.damagecount > 0,
            weapons: std::array::from_fn(|i| player.weaponowned[i] != 0),
            kills: (player.killcount, g::totalkills),
            items: (player.itemcount, g::totalitems),
            secrets: (player.secretcount, g::totalsecret),
            par: par(commercial, episode, map),
            secret_exit: g::secretexit != 0,
            cheating: player.cheats & (room::doom::d_player::CF_GODMODE | room::doom::d_player::CF_NOCLIP) != 0,
            killer,
            games: g::pms_new_games,
            cheats: room::doom::m_cheat::PMS_CHEATS,
            cheat,
            killed: room::doom::p_inter::pms_kills_n,
        }
    }
}

/// The cheat's letters, as one of the few there are (the engine's own strings), so that what's said is never anything else.
fn cheat_letters(letters: &str) -> &'static str {
    const KNOWN: [&str; 17] = ["iddqd", "idkfa", "idfa", "idspispopd", "idclip", "idchoppers", "idclev", "iddt", "idbehold", "idmus", "idmypos", "idbeholdv", "idbeholds", "idbeholdi", "idbeholdr", "idbeholda", "idbeholdl"];
    KNOWN.iter().find(|k| **k == letters).copied().unwrap_or("?")
}

/// The monsters killed since `seen` (the engine's count of them when last looked), oldest first: at most the ring's worth.
///
/// # Safety
/// As `look`.
pub unsafe fn kills_since(seen: u32) -> Vec<(i32, i32)> {
    use room::doom::p_inter::{PMS_KILLS, pms_kills, pms_kills_n};
    unsafe {
        let n = pms_kills_n;
        let new = n.wrapping_sub(seen).min(PMS_KILLS as u32);
        let ring = &*std::ptr::addr_of!(pms_kills);
        (0..new).map(|i| ring[(n.wrapping_sub(new).wrapping_add(i) % PMS_KILLS as u32) as usize]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(map: i32) -> Look {
        Look { playing: true, state: LEVEL, episode: 1, map, skill: 3, time: 35, alive: true, health: 100, weapons: [true, true, false, false, false, false, false, false, false], kills: (0, 20), items: (0, 10), secrets: (0, 3), par: 30, ..Look::default() }
    }

    #[test]
    fn a_game_somebody_plays_says_what_happens_in_it() {
        let mut look = playing(1);
        let mut e = Events::new(&look);
        assert!(e.after(look.clone(), &[]).is_empty());
        look.time = 70;
        assert_eq!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 1), (room::doom::info::MT_POSSESSED, -1), (room::doom::info::MT_SHOTGUY, -2)]), ["kill monster=troop weapon=pistol", "infight monster=possessed"]);
        look.secrets.0 = 1;
        look.weapons[2] = true;
        look.time = 105;
        assert_eq!(e.after(look.clone(), &[]), ["secret found=1 of=3", "weapon got=shotgun"]);
        // Left, under par, hurt on the way.
        look.time = 140;
        look.health = 60;
        e.after(look.clone(), &[]);
        look.state = INTERMISSION;
        look.kills.0 = 20;
        assert_eq!(e.after(look.clone(), &[]), ["done map=E1M1 skill=3 time=4 par=30 kills=20/20 items=0/10 secrets=1/3 health=60 hurt=yes exit=normal"]);
        // The next level: nothing's hurt yet, and its weapons as it starts aren't picked up.
        let mut next = playing(2);
        next.weapons = [true; 9];
        assert!(e.after(next.clone(), &[]).is_empty());
        next.time = 700;
        next.state = FINALE;
        assert_eq!(e.after(next.clone(), &[]), ["done map=E1M2 skill=3 time=20 par=30 kills=0/20 items=0/10 secrets=0/3 health=100 hurt=no exit=normal", "ended episode=1 map=E1M2 skill=3"]);
    }

    #[test]
    fn dying_says_what_did_it() {
        let mut look = playing(1);
        let mut e = Events::new(&look);
        e.after(look.clone(), &[]);
        look.time = 350;
        look.alive = false;
        look.dead = true;
        look.killer = Some("self".into());
        assert_eq!(e.after(look.clone(), &[]), ["died by=self map=E1M1 time=10"]);
        // Dead, nothing more; and the level begun again isn't a level left.
        assert!(e.after(look.clone(), &[]).is_empty());
        assert!(e.after(playing(1), &[]).is_empty());
    }

    #[test]
    fn nothing_counts_but_a_game_somebody_plays_without_cheating() {
        let mut look = playing(1);
        look.playing = false;
        let mut e = Events::new(&look);
        assert!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 1)]).is_empty(), "a demo");
        look.playing = true;
        e.after(look.clone(), &[]);
        // A cheat: said, and nothing after it, until a new game.
        look.cheats += 1;
        look.cheat = "idkfa";
        assert_eq!(e.after(look.clone(), &[]), ["cheat code=keys"]);
        look.weapons = [true; 9];
        assert!(e.after(look.clone(), &[(room::doom::info::MT_CYBORG, 0)]).is_empty());
        // The music isn't cheating; a warp is, though it begins a game.
        look.games += 1;
        look.cheats += 1;
        look.cheat = "idclev";
        assert_eq!(e.after(look.clone(), &[]), ["cheat code=warp"]);
        assert!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 1)]).is_empty());
        look.games += 1;
        assert_eq!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 1)]), ["kill monster=troop weapon=pistol"], "a new game from the menu");
        look.cheats += 1;
        look.cheat = "idmus";
        assert!(e.after(look.clone(), &[]).is_empty());
        assert_eq!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 0)]), ["kill monster=troop weapon=fist"]);
        // God mode, however it came about.
        look.cheating = true;
        assert!(e.after(look.clone(), &[(room::doom::info::MT_TROOP, 0)]).is_empty());
    }

    #[test]
    fn doom_ii_ends_only_after_map30() {
        let mut look = playing(6);
        look.commercial = true;
        let mut e = Events::new(&look);
        e.after(look.clone(), &[]);
        look.state = INTERMISSION;
        assert!(e.after(look.clone(), &[])[0].starts_with("done map=MAP06 "));
        look.state = FINALE;
        assert!(e.after(look.clone(), &[]).is_empty(), "words between levels");
        let mut last = playing(30);
        last.commercial = true;
        e.after(last.clone(), &[]);
        last.state = INTERMISSION;
        e.after(last.clone(), &[]);
        last.state = FINALE;
        assert_eq!(e.after(last, &[]), ["ended episode=1 map=MAP30 skill=3"]);
    }

    #[test]
    fn cheats_and_monsters_have_their_names() {
        assert_eq!(cheat("iddqd"), ("god", true));
        assert_eq!(cheat("idbeholdv"), ("power", true));
        assert_eq!(cheat("idbehold"), ("help", false));
        assert_eq!(cheat("idmus"), ("music", false));
        assert_eq!(monster(room::doom::info::MT_CYBORG), "cyborg");
        assert_eq!(monster(99), "thing99");
        assert_eq!(cheat_letters("idfa"), "idfa");
        assert_eq!(cheat_letters("something else"), "?");
    }
}
