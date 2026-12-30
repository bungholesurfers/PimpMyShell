# Working on PimpMyShell

Notes for whoever works on this code, people and coding agents alike. What PimpMyShell is: README.md, which stays
short: what there is to know of each part is in docs. How it works inside: ARCHITECTURE.md. This file is the rules that aren't obvious from either.

## Before saying something's done

- `cargo xtask check`: clippy with warnings as errors, every test, the PIMPBOX's own, and the checks below.
- `cargo xtask build` for the release binaries. Everyday builds are quick ones; PGO and LTO are for releases only.
- xtask's builds sweep `target` after themselves: what no build has used for 7 days, or an older compiler made. For more
  room, `cargo xtask sweep --max-gb N` rather than `cargo clean`, which costs a whole rebuild; with
  `--now` it takes what was used within the hour too.
- There's no rustfmt here: follow the code's own style (long lines, comments in plain sentences).

## What people read goes in `lang/`

- Every text a person reads is in `lang/en_US.toml`, never written into the code: use `pms::lang` (see
  `lang/README.md`). Logs and the command line stay English.
- When you change an English text, change its translations in the same change, as best you can, then
  `cargo xtask lang --stamp <code>` for each language you looked over. `cargo xtask lang` lists what's missing, and
  what was translated from English that has changed since.
- `en_RN` (Redneck, Red Hat's own code for it) is ours: keep it current with every change. Write it the way Red Hat's
  1998 translation was: small letters, short, never in a hurry, "yep" and "nawp".
- Trademark notices, licenses and anything with legal weight stay as English says them.
- A text the code compares against (`starts_with`, `==`) must stay a plain string, not a translated one.

## What goes online is on the Network page

- Everything that reaches the network is a `Use` in `pms/src/net.rs` (`USES`), with every program that does it in
  `programs` in `pms-gui/src/copy.rs`, both shown on the settings' Network page. Say whether the SOCKS proxy carries
  it; if it can't, the page has to say so.
- PimpMyShell's own requests go through `pms::fetch` (pms-fetch.exe, a helper): HTTPS only, and the proxy when the settings
  say (`net::route_for`, with the use's SOCKS login), never Windows' proxy settings. The daemon and the settings hold no
  HTTP or TLS library of their own.
- `cargo xtask check` fails when a file that isn't listed in `NETWORK_FILES` (xtask) uses a network API. That's the
  reminder to add the page's entry, not a list to quietly extend.

## Privacy

- Logs leave out the Windows user name, what notifications say, the proxy and the favorites. A new kind of log line
  that says anything about a person goes on the Logs page (`LOG_CONTENTS`).
- No secrets on a command line or in an environment variable: any program of the user's can read them. Hand them over
  a pipe.

## Updates that install themselves

- Anything that converts a settings file raises `config_version`: that's how going back from a new version knows to put the settings back
  as they were (`config::put_settings_back`). A file it doesn't cover (`config::files`) can't be converted in place.
- Every program that ships, but ROCK, answers `--rehearse` by ending at once with 61 (rehearsal.rs), before it does anything else.
- What names a place in the program's folder says which: this version's own (`current_exe`), or the installed one's
  (`versions::Place`), for what outlives a version (autostart, sandboxes' names).
- After touching the supervisor, `handover.rs`, `versions.rs`, `unpack.rs`, `package.rs` or `update.rs`: `cargo run --release -p pms --features trial
  --example switching_drill`, with PimpMyShell exited.
- The installed supervisor is only ever replaced by an installer. A version that installs itself brings its own, which takes over once
  that version's proven (`handover.rs`), so a fault in a supervisor can be mended by an update; but not one in `handover.rs`, nor in what
  the two say to each other: keep that file small, and never change `--supervise`'s arguments or what's answered.
- An installed supervisor stays for years, and reads what later versions write: `state.txt` (give it no new key, and keep its format: what's
  new goes in a file of its own), a version's list of files, and the names and exit codes the tests in `handover.rs` hold still. One of those
  tests failing means that what you changed would break updates for whoever has an older installer's copy.
- The approval key is its owner's: never make it, ask for its passphrase, or run `cargo xtask approve` for them.

## Helper processes

- Work that handles anything from the internet, or a file the user didn't make (WADs, demos, pictures, playlists),
  belongs in a helper process of its own rather than the daemon, so that it can be sandboxed.
- A helper dies with the daemon (a job object), gets only the handles it needs, and has no console.
- A helper starts in efficiency mode unless the settings say not: pms-spawn's `power`, with `pms::efficiency::flags` for its
  part. It isn't inherited, so whatever starts a process says so for it (the PIMPBOX does for its game).
- A helper's environment is made for it (pms-spawn's environment.rs: six variables, and what it's given by name), never the
  user's: nothing inherits it, sandboxed or not. A helper that needs one more variable is given it by name, with the reason.
  Only the user's own programs (the browser, Explorer, Notepad) are started with the user's environment.

## XAML in Explorer (the TAP)

- Make Grids, StackPanels, Canvases and Paths with `crate::stage::grid()`, `stack_panel()`, `canvas()` and `path()`, never
  `::new()`, and font families with `stage::font()`: Explorer's XAML never frees one made the other way (stage.rs says how
  that was found). `cargo xtask check` fails on one.
- A composition visual once on screen is never freed, closed or not: take sprites and containers from `stage::sprite()` and
  `stage::container()`. `stage::unbuild` gives back what's hung on what it takes apart; `stage::spare` gives back one in a
  layer. Pictures and gradients that come and go are better drawn by XAML (a Border's ImageBrush), as the cards' are; and
  what comes and goes often is better hidden and kept than built again (the Hot Mic alert, `alert::park`).
- Don't build elements that may never go in the tree, with handlers on them: those are never freed either. Take what leaves
  apart with `stage::unbuild`.
- A weak reference to a XAML object made from code dies when nothing of ours holds it, even while the tree still shows the
  object: hold what an asynchronous job will need (toast.rs's FILLING).
- The strings XAML diagnostics hands the TAP (`VisualElement`) are the TAP's to free (xamlom.rs).
- A picture that changes (a `WriteableBitmap` invalidated) costs a frame of XAML for the whole taskbar on its UI thread, ~1–2 M
  cycles, up to the display's refresh rate: what moves at video rate goes on a composition surface instead, presented by the
  process that draws it (screen.rs's `take_surface`). Measure the taskbar thread (the one owning `Shell_TrayWnd`) with
  `QueryThreadCycleTime`.
- A Direct3D device of our own in Explorer costs it ~10 MB and 8 threads, and some of it stays after: don't make one there.
- Don't start a thread in Explorer to wait or to work: every thread started there costs it for good (NVIDIA's graphics driver
  keeps 184 bytes of Explorer's heap for each one). Wait with `crate::later::after` or `every`, and read or scale pictures with
  `later::picture`. `cargo xtask check` fails on a new one.

## Telling whether something leaks in Explorer

- Explorer's private bytes are too noisy for this: over 100 cards they swing by several KB a card either way. Count what's in
  use in Explorer's process heap instead, bytes and blocks, from inside the TAP (`HeapWalk` on `GetProcessHeap()`, a few
  tens of ms). Blocks are the steadier figure; a leak shows as a whole number of blocks for each thing made.
- To see what the new blocks are, group them by size and by the module and offset their first word points into: a vtable,
  for an object, which cdb's `ln module+offset` names (Windows' public symbols cover XAML and DirectComposition).
- Make it fast: send hundreds of cards (or whatever's measured) from a thread inside the TAP, a few ms apart, rather than one
  `pms` command at a time; restart Explorer first, for a small heap and a clean start. Then a thousand takes half a minute.
- A snapshot of the heap kept inside Explorer is itself in the heap: take it before the first reading, not after.
- After changing how something's drawn, look at it on screen. A bench of pictures that were never drawn measured no leak.
- Such tools are for the hunt: take them out of the TAP when it's over.

## Finding what's wrong with the skater (or anything the game does)

- Make what's wrong a count over many rounds before changing anything: pms-skate's measuring tests (`how_he_looks`, `how_he_goes`,
  `how_they_get_about`, `how_fast_and_how_high`, `on_the_whole`, `what_he_does`; the camera's `hes_in_the_picture`), all
  `--ignored --nocapture` but the last. If none counts it, write one that does: how often, how long at the longest, and in which round
  and when, so it can be filmed (`skate_film` with `PMS_SKATE_ROUND` and `PMS_SKATE_FROM`).
- To find why, have the measuring test print every bad moment with all its state (when, the shot, where he is and the camera is and
  looks, where he is in the picture, his pose), behind an environment variable, into a file. Read the longest spell, then what the bad
  moments share. A figure that sits on a constant names the line: the camera 0.86 m late over him, against a bound of 0.9.
- Fix it where it comes from: what he chooses (player.rs), the camera (camera.rs); never the physics, to hide it. Then the same count
  again, the same rounds, before and after, and film the moment it named.
- In a picture, print the sums' own figures for a frame (a light's share, a probe) and hold them against what's measured another way
  (the park's own baked shade against sunlit ground). Ask where a figure's taken: under him, or where his shadow lands.
- Where the code chooses (which lights a shadow's cast from, which line he takes), print what it chose and why it refused each of
  the rest: the refusals name the causes, several at once (a rail's middle in a floodlight's shade; lamps cut off at 40 m).
- If more of the same doesn't change it (eight times the light's rounds), it isn't noise: look for what can't be resolved at all,
  tiles that don't meet, a rail thinner than a texel; or for a sum that's wrong the same way every time. Work the figure out by brute
  force beside the code's own sum done again in the test, then that sum with one part changed at a time: the change that mends it
  names the part (two random sequences going in step).
- To say what a change costs or caused, switch it off with an environment variable and measure both, under the same load. A test that
  fails once is run alone and beside its neighbours before it's called flaky or broken.
- Read such a switch once a picture, never in a texture or anything else run at every pixel: reading the environment there costs more
  than most of what it switches, and every figure taken with it in is wrong.
- The same code timed in two runs can differ by half. Compare costs side by side in one process: build each variant there,
  draw them in turn, many times over, and take each one's best. Then switch parts off one at a time the same way (a city's buildings,
  its ground, the rest) to find which costs: the city's was neither its faces nor its texture but the pixels hidden behind each one seen.
- Thresholds set from figures that have since moved (the helmet lamps' darkness) are measured again with their own test
  (`how_dark_the_park_is`) and put in the gap.
- Look before calling it good: a sheet of a film's frames (ffmpeg's `tile`), then crops at full size.
- A picture or film of what the baked light doesn't change (the city, the traffic, the people, a camera) needn't bake it again:
  `PMS_GI_KEEP=<folder>` keeps each test bake there and takes it the next time (a views run goes from most of a
  minute to a few seconds). An edit to a channel's code takes seconds to build; the bake was most of a look's time.
- What's set by hand of PTV's world goes in `assets/skate`, not in its code: the city (`city.toml`), the park's floodlights
  (`park.toml`), the traffic (`traffic.toml`), the game's level (`level.toml`, read by pms-skate). A test reads them afresh each run
  (the level from the file `PMS_SKATE_LEVEL` names), so a change needs no build. A setting there is one a user may set too, in the
  settings' `ptv` folder (`skate/yours.rs`): one renamed or taken out makes their file fail whole, so do that only with good reason,
  and say so in the release's notes.
- pms has no integration tests (a `tests` folder): with one, `cargo test` builds pms's exes into target/release, as the ones you'd
  run, with what its dev-dependencies switch on (pms-draw's `testing`). A test that needs a process of its own runs the tests' own
  program again (`speaks.rs`). `cargo xtask look` draws views as the card would and again on every save of one: seconds for what the
  light doesn't change, a change to the park longer, with its light baked again (less with `--rough`).
  It keeps its light and its shaders between runs (`PMS_GI_KEEP`, `PMS_SHADERS`): a test that compiles them each time spends
  most of a look on it. What a shader twin needs of a file goes to the shader as constants (skate/data.rs's `hlsl`): never a copy of
  a number in the HLSL.
- Take the printing out when it's over.

## Timing things

- The GPU's clocks come and go: drivers drop to a low power state between bursts of work, so anything that waits on the GPU
  (a copy, a fence, a readback) can take several times longer when it's lightly loaded than when it's busy. Wall-clock times
  around GPU work are rough; compare runs made under the same load, never one quiet run against one busy one.
- For what the CPU spends, count the thread's own cycles (`QueryThreadCycleTime`): waiting on the GPU costs none, so the
  GPU's clocks barely move them.

## Trying a dev build

- On a scratch copy of the settings, never on `%APPDATA%\PimpMyShell`: a dev build's migrations are one-way.
- Never `pms inject` while a daemon runs.
- Every daemon (or `pms inject`) of a new build loads another copy of the TAP into Explorer, about 2–2.5 MB, which Windows
  can't unload; a restart on the same build reuses the copy there. After a day of rebuilds, restart Explorer.
- Explorer is restarted only through PimpMyShell's own restart, which refuses while a folder window or a file copy is
  open.
- A test window or helper never takes the foreground: start it hidden, or shown without activation, and look at it with
  `PrintWindow`. Windows' taskbar crashes Explorer when it loses focus while a Win+number thumbnail flyout is closing.

## Files and git

- Delete or overwrite only PimpMyShell's own files, by their exact names; nothing recursive on a folder that could
  hold the user's things.
- Only `main` and `v*` tags go to GitHub. A `v*` tag starts the release workflow, which makes a draft release.
