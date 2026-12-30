# PimpMyShell (P.M.S.)

![Upgrayedd, with his UPGRAYEDD license plate: "two D's, for a double dose of this pimping"](upgrayedd.jpg)

**It dresses up the Windows 11 taskbar, from the inside.** Meters beside the clock, a warning while your mic's on,
notifications that stay in the taskbar, and a little TV with ten channels. One of them is the International Space
Station's urine tank, live.

**[Download it][releases]** · [What you get](#what-you-get) · [Is it safe?](#is-it-safe-what-does-it-change) ·
[Everything else](#everything-else)

![The taskbar with its meters, a TV and a microwave. Above the TV, its remote and a big picture of what's on: an astronaut skating on the Moon](assets/readme/taskbar.jpg)

## Get it

1. Get **`pms-setup-VERSION.exe`** from the [latest release][releases], and run it. It installs for you alone, no
   administrator needed.
2. The files aren't code-signed, so SmartScreen may warn you: choose *More info* > *Run anyway*. (Each release lists the
   SHA-256 of every file in `SHA256SUMS.txt`.)
3. Left-click its icon by the clock for the settings.

Rather not install? Unzip **`pms-portable-VERSION.zip`**, from the same page, anywhere and run `pmsd.exe`. That one doesn't
update itself.

[releases]: https://github.com/bungholesurfers/PimpMyShell/releases/latest
[issues]: https://github.com/bungholesurfers/PimpMyShell/issues

## What it works with

**Windows 11's own taskbar, on a 64-bit Intel or AMD PC.** That's the whole list.

- **Not Windows on Arm yet.** The installer says so rather than install something that would do nothing.
- **Not with a replaced taskbar:** ExplorerPatcher's or StartAllBack's classic one, Start11's, RetroBar, Cairo, Seelen UI.
  There's nothing there to hook: PimpMyShell says so once, and picks up by itself if you switch back. Those tools are fine with
  their taskbar off.
- **Taskbar mods** like Windhawk's or TranslucentTB often get along with it, but they hook the same thing. If something's
  off, try without them.
- **Several screens:** it dresses one taskbar. If it picks the wrong one, [tell us][issues].

## What you get

### In the taskbar

- **Meters** for the CPU, GPU, memory, disks and network. Hover one to see which programs are using it. Or make your own
  from any Windows performance counter.
- **Hot mic:** while an app has your microphone open, the taskbar says so, and says which.
- **Notifications** in the taskbar instead of over your work, with buttons that work.
- **A backdrop of your own** (blur, tint, grain), and buttons that glow in each app's color.
- **A microwave.** It's a kitchen timer. It blinks 12:00 until you use it.

![Channel 3's crab out on the taskbar, sitting on a meter. The sign on his TV says LOOKING FOR THE CORNER. The microwave is making noodles](assets/readme/crab.png)

### On TV

Point at the set for its remote, and at a picture of what's on, big. Left alone, it changes channels by itself.

| Channel | What's on |
|---|---|
| 1 | **pH1**: music videos to whatever your PC's playing, most of them full of mice |
| 2 | The test card |
| 3 | The crab. Now and then he gets out |
| 4 | Static |
| 5 | **THC**, The Hustle Channel: your local weather, off a cable box that crashes |
| 37 | **Number One**: the space station's urine tank, live, and an astronaut skating at the Moon's south pole |
| 99 | **H$N**, Hood Shopping Network: everything's $0.00 |
| 304 | **The PIMPBOX**: a game console, with Doom and Cro-Mag Rally to play on it |
| 401 | **P&D**, Pump & Dump: business news with a host who's wrong on purpose |
| 1295 | [Captain Midnight](https://en.wikipedia.org/wiki/Captain_Midnight_broadcast_signal_intrusion) |

![Nine pictures from the channels: a mouse DJ, the skate park, a crab selling flamingos, a stock tip, the weather, Freedoom, a stage shaped like a cat, Captain Midnight, and the crab](assets/readme/channels.jpg)

**[What's on, channel by channel](docs/TV.md)**

### Twatch TV and Twaterama

A Twatch TV plays whichever of your favorite Twitch channels is live, right there in the taskbar. There's no sign-in, and it's
off until you turn it on. **Twaterama** is all of them at once: the sets fly up out of the taskbar and fill your screen, up to
32 of them. **[How they work](docs/TWATCH.md)**

![Twaterama: six TVs filling the screen edge to edge, mice singing on the biggest](assets/readme/twaterama.jpg)

The other TVs come along too. These six are on our own channels.

### Good manners

It makes way for games and for anything else that needs your PC, does less on battery, and stops drawing what you can't see.

## Is it safe? What does it change?

PimpMyShell is **unofficial**, and runs code inside explorer.exe, using parts of it that Microsoft doesn't document. A Windows
update can break that. When it does, you should get the standard taskbar back:
[a watchdog](ARCHITECTURE.md#the-watchdog) stops hooking Explorer if it crashes with PimpMyShell in it. Still, it's code
inside your shell. Keep that in mind.

- **No administrator, no services, no drivers.** What it changes is under your own user, and put back.
- **No account and no analytics.** Settings > Network lists everything it goes online for, and can send it through a SOCKS5
  proxy.
- **What handles things from the internet runs sandboxed**, apart from the rest.
- **Updates are signed.** It asks before it ever checks for one. On a new install they then install themselves while you're
  away, and one that doesn't work is gone back from; a switch in the settings turns that off. If you had PimpMyShell before
  0.1.13, nothing installs itself unless you say so.
- **To stop it:** right-click its icon, then *Pause* for the standard taskbar right now, or *Exit*. To uninstall it: Settings >
  Apps.

**[Every file, registry value and request](docs/CHANGES.md)**

## Everything else

| | |
|---|---|
| [docs/TV.md](docs/TV.md) | The TVs, their channels, the PIMPBOX and the Media Pimper |
| [docs/TWATCH.md](docs/TWATCH.md) | Twatch TV and Twaterama |
| [docs/SETTINGS.md](docs/SETTINGS.md) | The settings and their file, the meters, the tray's menu, the microwave |
| [docs/CHANGES.md](docs/CHANGES.md) | What it changes, keeps and goes online for, and what's left after uninstalling |
| [docs/BUILDING.md](docs/BUILDING.md) | Building it from source |
| [ARCHITECTURE.md](ARCHITECTURE.md) | How it works inside |
| [docs/CREDITS.md](docs/CREDITS.md) | Whose work it stands on |

**How it works, in short:** Windows 11's taskbar is XAML, inside explorer.exe. PimpMyShell gets a DLL in there through the front
door Microsoft built for Visual Studio's Live Visual Tree, and edits the taskbar from inside. To build it, get Rust through
rustup, then `cargo xtask build`.

## License

PimpMyShell is under the MIT License, except the PIMPBOX (`pms-pimpbox`), which is under the GPL version 2 (`pms-pimpbox/COPYING`,
installed as `pms-pimpbox-COPYING.txt`), with what it descends from and how it's changed in `pms-pimpbox/engine/NOTICE.md`.

ROCK is Cro-Mag Rally © 2000 Pangea Software, Inc., ported by Iliyas Jorio, under CC BY-NC-SA 4.0. Cro-Mag Rally is a trademark of
Pangea Software, Inc. Not affiliated with or endorsed by either.

DOOM is a registered trademark of id Software LLC, a ZeniMax Media company. Twitch is a trademark of Twitch Interactive, Inc.
PimpMyShell isn't affiliated with or endorsed by either, or by Bethesda or Microsoft. No game data comes with PimpMyShell:
Freedoom, the Doom shareware episode and ROCK's data are fetched from their own publishers when you ask, under their own licenses.
ROCK's program, `pms-rock.exe`, is that port with the PIMPBOX's changes, under the port's license, CC BY-NC-SA 4.0: the changes
are in [`pms-pimpbox/rock`](pms-pimpbox/rock), with where it comes from and what's changed in its `NOTICE.md`.

Weather data by [Open-Meteo.com](https://open-meteo.com/), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

MIT: see [LICENSE](LICENSE). The crab art is CC0 (public domain). Everybody else's work is in [docs/CREDITS.md](docs/CREDITS.md).
