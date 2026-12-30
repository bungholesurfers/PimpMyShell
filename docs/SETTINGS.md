# The settings, the meters and the tray

Back to the [README](../README.md).

## The settings

Your settings live in `%APPDATA%\PimpMyShell\pms.toml`, in the roaming profile, so they follow you to another PC. It
holds only what you've changed; everything else comes from the defaults, so better defaults still reach you with an
update.

`pms.example.toml` is those defaults, and explains every option. Edit it by hand or in the settings window (left-click
the tray icon). The daemon picks up changes within a second.

(Before 0.1.3 it lived in `%LOCALAPPDATA%\PimpMyShell`; one there moves over by itself the first time. Before 0.1.4 it
held every setting: the first run keeps only what differs from every default we've shipped, and the whole file stays
beside it as `pms.toml.full.bak`.)

The settings window is a WinUI 3 one (the Settings app's look: a pane of pages and a card per setting, over acrylic
with dollar bills and sound investment advice drifting through the pane and blurred behind the settings, which, per
the General page, is not investment advice) wherever the PC has Microsoft's Windows App Runtime, which many PCs have
from Store apps; PimpMyShell doesn't install it.

Without it, the same `pms-gui.exe` shows the classic (egui) window, which edits the same settings the same way;
`pms-gui --egui` asks for that one anyway, and each window has a button that opens the other.

PimpMyShell's questions (software update's, a notice's explanation, *Install X*) come as small windows of the same
look where it can, else as task dialogs.

A first run on a new config opens a short welcome: how notifications should look, whether to ask before they open
anything, updates, and starting at sign-in. The General page has it again.

Every part of the settings has a Reset, with a confirmation, in both windows. A reset leaves your own decisions alone,
and says which: whether to check for updates, taskbar notifications being off, Ask before opening, and the lists of
apps you've excluded.

## The tray icon's menu

| Item | What it does |
| --- | --- |
| Settings | opens the settings (a left click does too) |
| Pause | puts the standard taskbar and notifications back until you resume |
| Try again | in Pause's place, only after [the watchdog](../ARCHITECTURE.md#the-watchdog) backed off |
| Start when I sign in | the HKCU Run value, on or off |
| Check for updates | checks now; once a new version is downloaded and checked, *Install PimpMyShell X…* (asks first); a portable copy offers *PimpMyShell X is available…*, which opens its page |
| Open log | `daemon.log` in Notepad |
| Save a report | saves `pms-report.txt` beside the logs, shows it, and offers to open GitHub (issues there are public) |
| Exit | stops the daemon, which puts the standard taskbar back |

## What's on the taskbar

- **Meters** by the tray, from any Windows performance counter, with math over them:
  - CPU: a bar per thread, grouped by core, split into kernel time (at the bottom) and user time above it.
  - GPU: a bar per engine for every GPU, labelled and colored by maker (NV, RAD, INTC, QCOM, MSFT), with NVIDIA's
    power state (P0, P8...) when its driver is there.
  - Memory: RAM as a pie (in use, modified, standby), a VRAM pie per graphics card, and the pagefile only once RAM
    runs short.
  - Disk and network: write/read and up/down bars per disk and per interface. The disk Windows is on and the interface
    your internet goes through always show, first; the others join while busy, then fall off.
  - Your own: point a meter at any perf-counter path and write an expression, like `min(gpu, 100)` or `vram /
    vram_total`. Styles: history (a sparkline), bar (a gauge), pie, cores, engines, bars, disks, nics.
  - Bars can glow by how busy they are, or by how hot they've got. Hover any meter, or any GPU, disk or interface in
    one, for a tooltip that says what it is and what it's doing.
  - Top processes: rest the pointer on a built-in meter (CPU, GPU, VRAM, network, disk, RAM, commit, swap) and its
    tooltip shows the programs using it most; a CPU thread or a GPU engine shows its own too. Nothing's counted until
    you hover, and it stops when the tooltip closes. `meter_top_users = false` switches it off.
- **Hot mic.** While an app has the microphone open, the whole taskbar warns you. Then it settles into a label naming
  the apps, with sonar rings and the mic's loudness rising in the background: beside the tray, or first, before your
  meters and TVs, if you'd rather.
- **Your order.** Your meters, together, and each TV and Twatch TV go along the taskbar in the order you give them on
  Settings > Widgets, with the mic's label at whichever end you like.
- **Toasts in the taskbar.** Notifications show inside the taskbar instead of popping up. Their buttons work. The card
  glows in the app icon's color, rings ripple across the taskbar, and the clock stays in sight. New ones stack on top
  of the ones still showing, and you can flick a card off to the right to dismiss it. They stay as long as Windows
  would keep them: alarms, calls and reminders wait for your answer. Set `style = "pimped"` under `[toasts]` for gold
  cards with a sheen.
- **Your own backdrop.** Blur, tint and grain, with knobs. One look for dark mode, one for light, following Windows.
- **Glowing buttons.** Start and every app button glow when you point at them, brighter when pressed. Each app glows
  in its icon's color.
- **Settings** that show every option by its config name, with knobs that go to eleven. Changes apply as you make
  them.
- **A tray icon** to pause, open the settings, switch start at sign-in, read the log, or exit.
- **A watchdog** that backs off if explorer ever crashes with PimpMyShell in it.
- **Signed updates**, checked every day or two if you agree (or whenever you ask). They install themselves while
  you're away, or only when you say so, as the settings have it. Upgrayedd lets you know.
- **Out of the way when it can't be seen.** While a window fills the screen your taskbar's on, a game or a video, your
  TVs stop drawing, the PIMPBOX rests, and Twatch TVs with their sound off stop: from about a quarter of a CPU thread
  to a few percent, back the moment the taskbar is. While a game's on (it fills the screen, keeps your graphics card
  busy, and somebody's playing, keyboard, mouse or controller), Twatch TVs make way too, and the PIMPBOX stops unless
  you've been playing it. Both are on Settings > Power & performance.
- **Easy on the battery.** Unplugged, the hot-mic animation drops to 30 fps by default. `max_fps` caps it always.

## The microwave

A kitchen timer. Right-click the tray icon, pick Add to the taskbar, then Microwave, and there's a microwave among
your widgets, blinking 12:00 because nobody's set its clock. Click it for 30 seconds, and again for 30 more. Point at
it for its keys: figures to type a time on, and six that know theirs already (popcorn, tea, an egg, a pizza, a nap,
and a tomato, for 25 minutes of work).

Something's in there, going round. When it's done, it says DING in a notification, up to three times, till you click
it to take it out. It goes on through a restart, and PUT IT AWAY takes it off the taskbar. `pms microwave 2:30` does
it from a command line.

The same menu adds a TV, another Twatch TV, or any of the meters you've taken off.

## Notifications

Toasts need notification access. Windows asks the first time; it lives under Settings > Privacy &
security > Notifications. While it's off, notifications stay Windows', and a card of PimpMyShell's own in the taskbar
says so every 5 minutes; click it for the fix. They come to the taskbar within seconds of turning it on. Or click
*Keep Windows notifications* there: the taskbar's toasts go off (`enabled = false` under `[toasts]`; the settings'
Notifications page turns them on again), and so does the reminder.

The same kind of card tells you of the few other troubles that need you: a `pms.toml` that didn't load (click it for
the line and what's wrong with it, and a button that opens the file), or toasts that couldn't start. With toasts off
in the config, or a stock taskbar, a Windows notification says it instead.
