# The PIMPBOX's games: what goes between the console and a game

The interface between the console (pms-pimpbox.exe) and a game it plays (pms-poom.exe, pms-rock.exe), written for whoever
writes a game's side. POOM's side is `pms-pimpbox/poom/src/link.rs` and `poom/src/main.rs`; the console's is
`pms-pimpbox/src/main.rs` (`Game::start`, the stderr reader) and `src/games.rs` (the kinds); ROCK's is
`pms-pimpbox/rock/PimpBox` (link.c, Boot.cpp) and its patches. Kept up to date with every change to either side.

A game is a process of its own, started by the console in the console's job, sandboxed when the settings say. It has no
window anyone sees and no console. What it draws goes to the console in shared memory; what's done at the console's window
comes down its stdin; what it says goes up its stderr.

## 1. The game's command line

### ROCK (pms-rock.exe, beside pms-pimpbox.exe)

    pms-rock.exe --data <folder> --save <folder> --pictures <handle> --attract --seed <n>

- `--data <folder>`: the game's Data folder, read only: `%LOCALAPPDATA%\PimpMyShell\vidya\rock\Data` (or
  `<PMS_ROCK_HOME>\Data` when that's set, for tests). It holds the 3.0.1 release's `Data\` exactly as the zip has it,
  songs included (271 files, `Data\Audio\*Song.aiff` among them).
- `--save <folder>`: the one folder it may write (Pomme's preferences, scores): `...\vidya\rock\saves`. It's also its
  working directory. It's there before the game starts.
- `--pictures <handle>`: the shared memory for its pictures (section 2), as a decimal number: an inherited handle to a
  section, with read and write access.
- `--attract`: start in the self-running demo, from the first second, again and again, until a key; a key ends it and
  leaves the game at its main menu. The console always passes it: it's ROCK's title loop, as Doom's demos are POOM's.
- `--seed <n>`: a seed for the attract's choices (track, car, skin), a decimal u32, new each start.
- `--gl gpu|software` (optional): which OpenGL. Without it, the graphics card's, and Microsoft's software OpenGL (GDI
  Generic) where that's all there is. The console passes `--gl software` once the card's OpenGL has fallen over as ROCK
  started on this PC (it remembers that in `vidya\rock\software.txt`: pms-pimpbox's games.rs); `--gl gpu` is for tests.
- Dev-only, never from the daemon (the console passes them when it's started with `--rock-dev "<switches>"`):
  `--dev-no-card`, `--dev-no-fbo`, `--dev-no-pbo` (as if the card had no OpenGL, no framebuffer objects, no pixel-pack
  buffers) and `--dev-fall card-start|card|any` (exit code 0xC0000005, as a driver's crash, as the card's OpenGL starts, at
  the first frame with the card, or at the first frame whatever with). Boot.cpp's head says the same.
- **An argument it doesn't know, it ignores** (with its value, if the next word doesn't start with `--`): the console may
  pass more later (a size, `--atlantis`, `--with-music`).

### POOM (pms-poom.exe), unchanged

    pms-poom.exe <iwad> <pictures' handle> [demo...]
    pms-poom.exe --check <iwad> <demo>        (the daemon's demo check; not the console's)
    pms-poom.exe --maps <iwad>                (the daemon's; not the console's)

## 2. The pictures: shared memory

One unnamed section, made by the console, 2,048,064 bytes: a 64-byte header, then two slots of 1,024,000 bytes (640 x 400
x 4). The game maps all of it (`MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, 2048064)`, or size 0).

| Offset | Size | What | Written by |
|---|---|---|---|
| 0 | 8 | **count**: u64, how many pictures have been put up; 0 for none yet. The newest is in slot `count % 2`. | the game |
| 8 | 4 | version: u32, **1** (slots carry their picture's size, below) | the console, when it makes the section |
| 12 | 4 | slot size in bytes: u32, **1,024,000**: no picture is bigger than this | the console |
| 16 | 4 | slot 0's picture: across (u32, pixels) | the game |
| 20 | 4 | slot 0's picture: down (u32, pixels) | the game |
| 24 | 4 | slot 1's picture: across | the game |
| 28 | 4 | slot 1's picture: down | the game |
| 32 | 32 | zero, kept for later | |
| 64 | 1,024,000 | slot 0 | the game |
| 1,024,064 | 1,024,000 | slot 1 | the game |

All little-endian. A slot's size of 0 x 0 means 640 x 400 (what a game that writes no size means). The console takes a
picture only when `across >= 1`, `down >= 1` and `across * down * 4 <= 1,024,000`; any other it skips.

**A picture** is `across * down` pixels of 4 bytes, **rows top first**, no padding between rows (a row is `across * 4`
bytes), each pixel **B, G, R, X** in memory (a u32 `0x00RRGGBB`; the fourth byte is ignored). OpenGL's rows come bottom
first: the game flips them as it copies.

**Putting one up**, from one thread:

    n    = count + 1                      (count as it is now in the section)
    slot = n % 2
    copy the pixels to 64 + slot * 1,024,000
    write across at 16 + slot * 8, down at 20 + slot * 8
    store count = n, with release order   (C11 atomic_store_explicit(..., memory_order_release), or a compiler
                                           barrier and a plain aligned 64-bit store: x64 keeps stores in order)

The console reads `count` (acquire), the newest slot's size, copies the picture, and reads `count` again: if it moved on,
it takes the newer one instead (the slot it copied may have begun to be drawn over). So the game never waits for the
console, and the console never shows a torn picture for long.

The console zeroes count and the four sizes before it starts each game: a game's first picture is count 1, in slot 1.

**Sizes**: POOM puts up 640 x 400 always (and writes that size). ROCK puts up 640 x 400 with the
graphics card, and **320 x 200 with GDI Generic** (the fallback), and may change size between pictures (each slot says
its own). **Shape**: the console shows POOM's picture at 4:3 (Doom's pixels weren't square), and ROCK's with square pixels
(16:10 at either size).

**Pace**: up to 30 a second for ROCK (35 for POOM); fewer is fine. Nothing's put up while resting (section 4).

## 3. Its stdin: what the console tells it

Records of **8 bytes**, back to back, until stdin closes (`link.rs`'s `Said::pack`):

| Byte | What |
|---|---|
| 0 | kind: 1 key, 2 mouse, 3 opened, 4 closed, 5 rest, 6 wake |
| 1 | key: 1 down, 0 up. mouse: the buttons that are down (bit 0 left, bit 1 right, bit 2 middle). Others: 0 |
| 2, 3 | 0 |
| 4..8 | i32, little-endian. key: the key's number (below). mouse: how far it moved across since the last mouse record. Others: 0 |

A kind it doesn't know, it skips (the record is still 8 bytes). The console sends a key's going down and coming up, never
a repeat; when its window lets go of the keyboard, an up for every key that's down.

**Key numbers** are Doom's (doomkeys.h), whatever the game: which PC key sends which:

| PC key | Number | | PC key | Number |
|---|---|---|---|---|
| Right arrow | 0xAE | | Enter | 13 |
| Left arrow | 0xAC | | Esc | 27 |
| Up arrow | 0xAD | | Tab | 9 |
| Down arrow | 0xAF | | Backspace | 0x7F |
| Ctrl (Doom's fire) | 0xA3 | | Pause | 0xFF |
| Space (Doom's use) | 0xA2 | | = | 0x3D (`=`) |
| Shift (Doom's right shift) | 0xB6 | | - | 0x2D (`-`) |
| Alt (Doom's left alt) | 0xB8 | | F1 to F10 | 0xBB to 0xC4 |
| , (Doom's strafe left) | 0xA0 | | F11, F12 | 0xD7, 0xD8 |
| . (Doom's strafe right) | 0xA1 | | 0 to 9 | `0` to `9` (0x30 to 0x39) |
| | | | A to Z | `a` to `z` (0x61 to 0x7A) |

ROCK maps these to its own (arrows steer and drive, Ctrl throws forward, Space brakes, Alt throws back,
Esc pauses and opens the menu, Enter chooses). Mouse records: ROCK ignores them.

## 4. Rest and Wake, Opened and Closed

- **It starts resting.** It loads what it needs (that may take a second, and happens behind the console's boot
  animation), and then advances nothing and draws nothing until **Wake**.
- **Rest** (5): nobody's watching (no TV on channel 304 is drawing it, and its window's closed). Stop: no frames, no game
  time passing (its clock leaves the rest out, as POOM's does), and wait on stdin rather than looking 30 times a second.
  Next to no CPU while resting.
- **Wake** (6): somebody's watching again: carry on from where it stopped.
- **Closed** (4): the console's window on the desktop was closed. A race somebody's playing is paused, with the game's own
  pause, if it isn't already. In the self-running demo, nothing.
- **Opened** (3): the window's open again: a race that Closed paused carries on. One the player paused stays paused.
- Keys come only while it's awake; but read whatever comes, in order, whenever it comes.

## 5. Its stderr: what it says

Lines of UTF-8, each ending `\n`. The console acts on these, **exactly as written here**, and keeps the last 40 lines of
everything else, which it writes to the log only if the game falls over (so: why, on the way out).

**ROCK**, each starting `pms-rock: `:

- `pms-rock: drawing gpu <across>x<down>` or `pms-rock: drawing software <across>x<down>`: once its OpenGL context is
  made: whether it got the graphics card's OpenGL (`gpu`) or Microsoft's software one, GDI Generic (`software`: what
  `GL_RENDERER` says when it's `GDI Generic`, or what an LPAC gets), and the size it'll put pictures up at (640x400 with
  the card, 320x200 with software). **Never the card's name** (no device models in anything that could be posted).
- `pms-rock: trying gpu`: as it starts the graphics card's OpenGL, before anything of the card's has run. Falling over
  after this, and before its first picture, is the card's doing (the console starts it again in software, once); falling
  over before it (its data, say) isn't.
- `pms-rock: software, because <why>`: just before `drawing software`: told to (`--gl software`), no card's OpenGL to be
  had (no driver, or an LPAC), or the card's gave nothing back. In English, a log's words; never the card's name.
- `pms-rock: OpenGL <major>.<minor>, from <vendor>: <how>`: just after `drawing`. The vendor is one of a few names (NVIDIA,
  AMD, Intel, Microsoft, Mesa, VMware, Qualcomm, ..., or `another vendor`), never what GL_VENDOR says, nor GL_RENDERER, nor
  the driver's version. How: `into a framebuffer object`, `on the hidden window's back buffer` or `Windows' own, on the
  hidden window`; `read back through pixel-pack buffers` or `read back as each frame's finished`. Lines starting
  `pms-rock: OpenGL: ` (with a colon) are how it does without something, kept with the rest.
- `pms-rock: racing`: when a race is first shown, self-running or played, after loading. The console keeps the game out of
  efficiency mode until it's said this once (a start in efficiency mode took 46 s to load); said again each race is fine.
- `pms-rock: attract: shown <n>` after each self-running race, counting from 1 (`, and a key ended it` after it, when one
  did). ATTRACT's round: the console goes on to the next game after it.
- `pms-rock: stdin closed: the game ends`: on its way out, when stdin closes.

**POOM**: `pms-poom: showing demo <n>` (counting from 0, of the demos it was given), `pms-poom: showing its own demo <n>`
(one of the game's own, its DEMO<n>), `pms-poom: showing no demo` (its title, a page, or a game being
played); each said as what it's showing changes. And `pms-poom: attract: shown <n>` (counting from 1) each time a demo of its
title loop has been shown to its end (the next part has come: a page, or straight after the third, The Ultimate Doom's
fourth), whichever demo, the speed demos it was given or the game's own; not one somebody ended by starting a game.

What a game shows by itself, one at a time (POOM's demos, ROCK's races), is what ATTRACT's round is counted in (`[pimpbox]
attract_round`, two of each unless the settings say), and what Smart-o-Matic waits for the end of on channel 304.

**A game to come** says when one of whatever shows itself begins, and `pms-<game>: attract: shown <n>` after each (its demo,
its attract loop's race), if it can tell; the console gives one that can't (or one that's said nothing of one for too long: 6
minutes awake for POOM, 4 for ROCK) one by its own clock, counting only while it's awake.

## 5a. Its events: what happens in a game somebody's playing (for the achievements)

For the PIMPBOX's achievements (the daemon's `pms/src/achievements.rs`), a game says what
happens in a game somebody's playing, a line each on its stderr, as the rest of section 5:

    pms-<game>: event <what> [<key>=<value> ...]

- **Only somebody's own play**: never a demo (POOM's title loop, its own or the speed demos), ROCK's self-running race, a
  game over a network, or a game that's been cheated in (from the cheat on; POOM until a new game's begun from its menu, ROCK
  for the race, and the tournament it's in). The console passes nothing on of a game nobody's pressed a key at since it was
  started, either (`played`, below), but a game's side shouldn't count on that.
- **Words**: `<what>` is one word; each value is a number, a word, or `<n>/<of>`. Only letters, digits, spaces and `=/.-_`,
  200 characters at the most: the console passes on nothing else (games.rs's `event`). A key it doesn't know, the daemon
  ignores, so more can be said later.
- **As it happens**: a line for each, in order. They're not for the log: the daemon doesn't keep them.

**POOM** (`pms-pimpbox/poom/src/events.rs`, from the engine's state after each tic and three counts added to the engine:
the monsters killed, the cheats entered, the games begun). Monsters by the engine's own names (`MT_` without it, small:
`possessed`, `shotguy`, `chainguy`, `troop`, `sergeant`, `shadows`, `skull`, `head`, `pain`, `bruiser`, `knight`, `undead`,
`fatso`, `baby`, `vile`, `spider`, `cyborg`, `wolfss`, `keen`, `bossbrain`, `barrel`, else `thing<n>`), whatever the game calls
them; weapons `fist`, `pistol`, `shotgun`, `chaingun`, `rocket`, `plasma`, `bfg`, `chainsaw`, `supershotgun`:

| Event | When |
|---|---|
| `kill monster=<m> weapon=<w>` | The player killed a monster (one that counts towards the level's kills), with the weapon in hand. |
| `infight monster=<m>` | A monster killed one of its own (or a barrel one shot did), while you play. |
| `secret found=<n> of=<all>` | A secret found. |
| `weapon got=<w>` | A weapon picked up that the player hadn't (not those given at a level's start). |
| `died by=<m\|self\|world> map=<level> time=<s>` | The player died: killed by a monster, by their own explosion (`self`), or by the level itself, slime, a crusher (`world`). |
| `done map=<E1M1\|MAP01> skill=<1-5> time=<s> par=<s> kills=<n>/<all> items=<n>/<all> secrets=<n>/<all> health=<n> hurt=<yes\|no> exit=<normal\|secret>` | A level left alive, to the tally or straight to an episode's end. `par=0`: it has none. `hurt`: hurt at all since the level began (or began again). |
| `ended episode=<n> map=<level> skill=<1-5>` | An episode's end (its finale), or a Doom II game's (after MAP30; its other finales are words between levels). |
| `cheat code=<god\|keys\|ammo\|noclip\|chainsaw\|warp\|map\|power\|other>` | A cheat entered. Nothing else is said of that game until a new one's begun from the menu (a warp is a cheat itself); god mode or walking through walls, however they came about, are cheating too. Choosing the music, asking where you are and the powers' help aren't. |

**ROCK** (patch `0007` in `pms-pimpbox/rock/patches/game`, and `PimpBox_RaceNumber` in the platform layer): the first player,
at the keys, in a race of their own (practice) or the tournament's; not the self-running demo, a computer's car, a race a
cheat's keys were pressed in (the game's own `cheated`, as its scoreboard goes by), nor with the physics tampered with:

| Event | When |
|---|---|
| `lap n=<laps> of=<laps in the race>` | A lap driven: once for each the race has (back over the finish line and over it again isn't another). |
| `finished place=<1..> of=<cars> track=<0-8> mode=<practice\|tournament> difficulty=<simplistic\|easy\|medium\|hard> time=<s>` | The race finished. Tracks by the game's numbers, 0 to 7 on land, 8 under the sea. |
| `weapon kind=<bone\|oil\|nitro\|bird\|candle\|rocket\|torpedo\|freeze\|mine>` | A weapon used (one fewer of it). |
| `wrongway track=<n>` | The car turned the wrong way, the first time in a race. |
| `age n=<0-2> difficulty=<...>` | An age of the tournament conquered (none of its races cheated in). |
| `champion difficulty=<...>` | The tournament won. |

**A game to come** says what it can of the same kinds (a race or level finished, a place, something killed, a weapon used),
with words of its own; the daemon's achievements go by its program's name (`POOM`, `ROCK`), so a new game's are new
achievements to go with them.

## 6. Ending, and its life

- **stdin closing ends it**, with exit code 0, at once (within a tenth of a second): the console's gone, or ending it.
- The console may end it **at any time** without a word (its job): another game chosen, the console switched off, the
  daemon going. Nothing it hasn't written to its saves folder survives that.
- **Quit from its own menu**: exit code 0. The console comes back on with its short boot animation and starts it again.
- **A fault it can't go on from**: say why on stderr, then exit with a code that isn't 0. The console shows its "sorry"
  notice and starts it again no sooner than 12 s later.
- It shows **no window** (a hidden one for OpenGL is fine: WS_POPUP, a tool window, never shown, never in front), **no
  message box** (say it on stderr instead), has no console, starts **no process** (the child process policy refuses), and
  reaches **no network**.
- **One process**: the console's job holds the console and one game.
- **Efficiency mode** is the console's to set on it from outside (Windows' EcoQoS): while its window's closed, as the
  settings say. For ROCK, only once it's said `pms-rock: racing`. The game does nothing about it.

## 7. The sandbox it's started in (the daemon makes it; nothing for the game to do)

### ROCK: `Helper::Rock`, switched on unless the settings say `[sandbox] rock = false`

- An AppContainer of its own, `PimpMyShell.rock.<8 hex digits>`, **not LPAC** (the graphics card's driver doesn't load in
  one: OpenGL silently becomes GDI Generic there).
- Capabilities: **only PimpMyShell's own, `pimpmyshellInstallFiles`**, which every helper holds and which gives nothing but
  reading and running PimpMyShell's program folder (where pms-rock.exe is). **No `internetClient`: no network.** No
  registryRead, no lpacCom.
- Files: `vidya\rock` (its Data, its licence) to read; `vidya\rock\saves` to read and write; its container's own folder
  under `%LOCALAPPDATA%\Packages` (where NVIDIA keeps its shader cache, `AC\NVIDIA\GLCache`); nothing else of yours.
- Mitigations: a corrupted heap ends it; strict handle checks (**turned on by the game itself**, right after its OpenGL has started:
  `pms-rock: strict handle checks: on`, as browsers do for their GPU processes, for AMD's and Intel's drivers); no extension points (AppInit DLLs, global hooks, old IMEs);
  no DLLs from network shares; **no fonts but Windows' own; no low-label images**. **win32k on** (OpenGL needs user32 and
  gdi32). **No ACG** (no dynamic code: it crashes NVIDIA's driver).
- Its job: the console's (no clipboard, no global atoms but its own, no desktops, no display settings, no logging off), one
  game process, no children.
- Its environment: pms-spawn's six variables (environment.rs), nothing of yours.
- Started out of efficiency mode (section 6).
- With its sandbox switched off: none of that but the job, the usual mitigations and the environment.

### POOM: `Helper::Poom`, unchanged

An LPAC (pimpmyshellInstallFiles, registryRead), win32k off, the usual mitigations; its WADs folder read, its saves folder
read and write.

## 8. Testing a game's side without the console

The console's side is tested against a stand-in game, `pms-pimpbox/examples/stub_game.rs` (built by `cargo test` in the
PIMPBOX's workspace, never shipped), which speaks all of this as ROCK should: started with ROCK's command line, it rests
until Wake, puts up 640x400 (320x200 if its data folder holds a file `software`), says `drawing`, `racing` and `attract:
shown`, writes in its saves folder, falls over on a `q`, and ends when stdin closes. The tests are in
`pms-pimpbox/src/main.rs` (`rock_is_started_and_seen_as_the_interface_says`). It's a readable example of a game's side, in
Rust.

A game's side can be tried alone with any program that makes the section (64 + 2 x 1,024,000 bytes, version 1 and slot
size written at 8 and 12), starts the game with the handle inherited and stdin and stderr piped, sends Wake (`06 00 00 00
00 00 00 00`), and reads the count.

## 9. Not the game's: the console and the daemon

For whoever works on the console or the daemon (nothing here for a game's side to do):

- The daemon starts the console as `pms-pimpbox <iwad|rock> handles:<m>:<e> <pid> <video> <on|off> <shaders>
  --wads <folder> [--rock <ROCK's home>] [--poom-sandbox <sid> <caps> <0|1> <folder>] [--rock-sandbox ...] --language <code>
  --efficient <how> --attract <on|off>`. `--rock` only when ROCK's data is all there (`vidya\rock\Data.txt`); a sandbox only
  when the settings want one and it could be made (if it couldn't, that game isn't given to the console at all).
- Another game is put in while the console's on by its screen's info, `game\t<iwad path|rock>`, and the ConsoleGame key
  (`wad\t<iwad path>` still works); the same key with the same game in it changes nothing but what else the info says:
  `attract\t<on|off|played|picked>`, ATTRACT's state, which the console says over its picture when it changes (notify.rs),
  and, only from `pms attract key` for trying it, `key\t<number>`, a key as if pressed at its window. The console takes only an IWAD in `--wads`, or ROCK if it was given `--rock`; the
  daemon starts the console again for a game it wasn't given (ROCK's data came after it started).
- What the console says on its stderr, for the daemon (`pms-pimpbox: ...`): `<GAME> started`, `<GAME> played` (the
  first key or mouse button down at the game: it ends ATTRACT), `<GAME> fell over (...)` and `<GAME> said: ...`, with GAME
  `POOM` or `ROCK`; `ROCK draws with ...`, `ROCK is racing` (its first race). What its game's showing by itself, for ATTRACT
  (the daemon's cartridges.rs, whose round is so many) and Smart-o-Matic (tv.rs, which waits on 304 for the one that's on to
  end): one beginning, `POOM shows <demo file>` (a speed demo: the PIMPBOX card says whose run), `POOM shows its own demo`,
  `ROCK shows a race` (each race); none on, `POOM shows nothing`; one over, `POOM showed demo <n>`, `ROCK showed race <n>`, or
  the same with `(it said nothing of one in <s> s awake)` from the console's clock. And `<GAME> is down: ...`,
  a game that fell over and waits for the console's notice, or couldn't be started, which ATTRACT passes by (not ROCK falling
  over on the card and starting again at once in software, which is only a fall).
- A game's events (section 5a), passed on as it said them, for the daemon's achievements: `<GAME> event <what> ...`, only
  when they're as an event's words are. The daemon takes them only from a console that's been played since its game started
  (`<GAME> played`), and keeps none of them in the log. What's unlocked, the daemon tells the console on its screen's info with
  the rest, `achievement\t<number>\t<points>\t<name>`, a line each for those unlocked in the last minute, numbered from 1 as
  they're unlocked: the console says each over its picture once, in turn (notify.rs's gold kind), however many times the info's
  read. And while the console's window is open, the console marks its screen watched, as a TV showing it does: the daemon counts
  the time ATTRACT's watched (`watched_within`).
- Which game's in the console: `vidya\poom\wads\chosen.txt`, a WAD's name as before, or `rock` with the WAD POOM plays on
  the next line (pms/src/cartridges.rs). The remote's game keys (GameNext/GamePrev, which nothing presses since the card has
  drop-downs) go round all of them, the WADs and then ROCK.
- The PIMPBOX card's two drop-downs: the TV's info says what they list, `programs\t<i>\t<name>...` (the programs that have a
  game here: `POOM (ROOM)` with a WAD, `ROCK` with its data) and `games\t<i>\t<name>...` (the games of the program that's in:
  POOM's WADs by title, or ROCK's one, `Cro-Mag Rally`), `<i>` being where the one that's in is (nothing, if it isn't one of
  them); cartridges::lists. A pick comes back as a channel asked for (`tune`), pms_screen::Pick: `0x2000_0000 + <i>` for a
  program, `0x2100_0000 + (<program i> << 16) + <game i>` for a game of that program. The set chooses it (chosen.txt), and
  ATTRACT stops; picking the one that's in changes nothing while ATTRACT's off (tv.rs's pick_from_card).
