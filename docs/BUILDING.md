# Building PimpMyShell

Back to the [README](../README.md). How it works inside is in [ARCHITECTURE.md](../ARCHITECTURE.md).

You need Rust via rustup. `rust-toolchain.toml` pins the compiler (1.101.0, with clippy and llvm-tools); `rustup
install` in the checkout fetches it. The pin matters because a PGO profile only fits the compiler that recorded it.

Everything runs through `cargo xtask` (an alias in `.cargo/config.toml`):

```
cargo xtask build        release build of everything that ships, into target\release
cargo xtask check        clippy with warnings as errors, then every test
cargo xtask installer    build, then pack target\installer\pms-setup-VERSION.exe with Inno Setup 6
                         (--no-build packs what's built, --pgo packs the PGO build, --install installs it silently)
cargo xtask art          render the icons and the installer's pictures from art\ (the results are checked in)
cargo xtask pgo [SECS]   profile-guided build: instrument, train on this very taskbar (default 240 s), merge, build
cargo xtask sweep        remove what Cargo left in target that nothing uses any more (the builds above do it after themselves)
cargo xtask look         PTV's park and city drawn into target\look, and again whenever a file in assets\skate is saved
                         (--rough: the light baked quicker, for a change to the park)
cargo xtask help         the full list, including the separate pgo-* steps
```

Everyday builds skip LTO entirely, so a change rebuilds in seconds. Only release builds take fat LTO (the PGO build,
or the release workflow's when there's no profile).

## PGO training

PGO training runs on your own taskbar with `pgo/pms_config_pgo_training.toml`, which turns on what the defaults leave
off: every meter style, three TVs, the backdrop and glows.

Then it does what people do, on a timetable: the TVs surf, the microphone is held, notifications arrive (from
`toast_lab`), the mic's label moves, Freedoom is fetched (through your proxy, as your settings say) and played in the
PIMPBOX's window, the remotes change channels, THC's box crashes, PTV plays its shows, a staged tank rises and flushes
(the alarm, the news flash and PTV's cards), every kind of card is sent, the settings window opens and closes, channel
1 plays a song, quietly, H$N sells, and Twaterama opens over the display and closes. After that it just runs, for the
rest of the time.

Nothing else goes online: Number One reads the training's own file, and makes up Earth's clouds. Leave the PC alone
meanwhile: a game window, the settings window and Twaterama open, and notifications pop up.

The training's files, its game among them, stay in `target\pgo-train`, so your config, TVs and games are left alone.
The PIMPBOX's profile is kept with its source, in `pms-pimpbox\pgo`.

## The installer

The installer needs **Inno Setup 6**: `winget install --id JRSoftware.InnoSetup --scope user`. VERSION is the
workspace's version, in the root `Cargo.toml` (`[workspace.package]`), which every crate takes.

`installer\INSTALLER.md` has the rest: the release key, signing a release, the update process.

## Trying things

To see the meters with hardware you don't have, `pms demo intel+radeon` (or any of `intel`, `radeon`, `nvidia`,
`snapdragon`, joined by `+`) pretends the PC has those GPUs, on a throwaway config, until Ctrl+C. `pms-gui --no-winui`
shows the settings as a PC without the Windows App Runtime does.

To try a fresh TAP by hand: stop the daemon first (`pms daemon stop`), then `pms inject`, then poke it with `pms`. Two
TAPs racing for one pipe is no fun.
