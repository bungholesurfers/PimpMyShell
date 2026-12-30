# What PimpMyShell changes, keeps and goes online for

Back to the [README](../README.md).

## What it touches

All under your own user: no administrator, no services, no drivers.

- **`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`**, value `PimpMyShell`: start at sign-in. Off by unticking it
  in the tray or the installer.
- **`HKCU\Software\Classes\AppUserModelId\PimpMyShell`**: the name and logo PimpMyShell's own notifications go out
  under (the watchdog's warning, say).
- **`HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\<app>`**, value `ShowBanner`: with
  in-taskbar toasts on, the native popup of every app that can notify is switched off. The original value is written
  down in `banners.txt` *before* it's changed, and put back when the daemon stops, pauses, or turns toasts off. If the
  daemon crashed, the next start puts them back first. For an app that had never notified there was no key:
  PimpMyShell creates it, and deletes it again only if it's still exactly as left (no values, no subkeys). Once the
  app has notified, Windows has filled the key in and it stays, as it would have anyway.
- **`HKCU\Control Panel\NotifyIconSettings`**: on the first start of each copy (each exe path), the tray icon is
  promoted out of the overflow, once (`tray-pinned.txt` remembers). Hide it again and it stays hidden.
- **`%APPDATA%\PimpMyShell`**: `pms.toml`, `pms.toml.bak` (the settings window's copy of it from before its first
  save), `pms.toml.full.bak` (the whole file, from before it held only your changes), `pms.toml.last-good` (the last
  settings that loaded), `pms-twatch-watchlist.txt` (your Twatch TV favorites), `pms-network.toml` (a proxy, and what
  goes through it), `pms-thc-place.toml` (where THC's weather is for), `tv.txt` and `twatch.txt` (each TV's channel,
  power and sound, as you left them: they go with the sets named in `pms.toml`), `pimper.txt` (where the Media
  Pimper's windows are, for the TVs you've pinned it from), `microwave.txt` (what's in the microwave, while it's out),
  `receipts.txt` (what was there before each thing you've bought on channel 99), and `ptv` (PTV's town: each file of
  yours beside its `.defaults.toml`, which PimpMyShell writes afresh). Your favorites, network settings and THC's
  place are kept out of `pms.toml` so that you can share it for help without them. A setting in `pms.toml` that can't
  be used (misspelled, one an older version knew, or a value that isn't one of the choices, is out of range, isn't a
  color or is the wrong kind) goes back to its default, or is left out, and the rest loads. A notification says so,
  and Settings marks each in red, with its page.
- **`%LOCALAPPDATA%\PimpMyShell`**: this PC's own files: `logs` (`daemon.log` and `tap.log`, each line timed in UTC,
  as `2001-02-03T04:05:06.789Z`, which says nothing of where you are; Settings > Logs lists what else they can say
  about you. Each is rotated at 1 MB with two older generations kept, `daemon.1.log` and `daemon.2.log`; about 3 MB
  each at most. They're here, not in the roaming profile, as they're about this PC and written all the time: where the
  roaming folder is redirected to a network share, each line from inside Explorer would be a network write), `faces`
  (the profile pictures of your Twatch TV favorites, one small PNG each, named after the channel: they say who your
  favorites are, as your list does), `banners.txt`, `tree.txt` (a dump of the taskbar's visual tree),
  `update-checked.txt` (when updates were last checked), `taskbar-told.txt` (whose replaced taskbar we've explained,
  so that it's only once), `welcomed.txt` (the welcome has been offered), `twatch-decoding.txt` (how much video this
  PC's graphics card and processor were found to keep up with, beside a number for which card it was), `pms-128.png`,
  `tray-pinned.txt`, `seashell-carried-over.txt` (SeaShell's settings have been brought over once, and never come
  back), `studio` (the TVs' own: `skate-light.bin`, Number One's park lit, as last worked out, about 11 MB, and
  `shaders`, what the graphics card draws them with, compiled once a version: P&D's studio, PTV and its light, and the
  pop-out's composite signal; the only folder the studio's sandbox may write in but the console's), `novideo`
  (NOVIDEO's: Lena's TIFF once you've said yes, the room and its photograph as traced, your answer, and PNGs of them),
  `vidya` (games, each in a folder of its own: `vidya\poom` is POOM's, with its games in `wads` and its settings and
  saved games; `vidya\rock` is ROCK's, with its `Data`, its license and its `saves`; `vidya\pimpbox` has the PIMPBOX's
  achievements; and `vidya\boot` is the console's compiled shader), `streamlink`, and `tap\pms_tap-<stamp>.dll` (the
  TAP as Explorer loads it, a second name for `pms_tap.dll` or a copy of it: see [Getting
  in](../ARCHITECTURE.md#getting-in-initializexamldiagnosticsex)).
- **`%TEMP%\pms-update`**: a downloaded update, until it's installed.

It reads, but never writes, the notification database (`wpndatabase.db`), to get a toast's full content.

## What it goes online for

Settings > Network lists everything PimpMyShell uses the network for, with what goes where: update checks; downloads
you ask for (games, and Streamlink); with a Twatch TV, who's live, Streamlink finding streams, and the video itself;
for PTV, the space station's telemetry, and the clouds over Earth, once an hour; and once THC has a place, its
weather. It sends nothing but the requests themselves: no account, no analytics.

Update checks wait for your answer: a minute into the first run, PimpMyShell asks whether it may update by itself.
*Update automatically* lets it check a while after each start and then every day or two, *Don't check* turns that off,
and closing the question answers nothing, so it asks again at the next start (`update_check` in the config, or the
settings' *software update*, changes it later). You can also check from the tray or the settings.

A check starts by reading `https://raw.githubusercontent.com/bungholesurfers/PimpMyShell/main/update/stable.txt` (on
the latest channel, `https://github.com/bungholesurfers/PimpMyShell/releases/latest`), and goes on to the release only
when that names a newer version.

One that's been approved for it, by hand, with a key GitHub doesn't have, takes over while you're away or at the next
sign-in, and the one before comes back if it doesn't work ([how](../ARCHITECTURE.md#versions-that-install-themselves)).

*Install updates by themselves*, in the settings, turns that off, and then you choose when to install each one. If you
had PimpMyShell before 0.1.13, it's off until you switch it on, and the question is the one it was: whether it may
check.

## A proxy

Any of it can go through a SOCKS5 proxy (`socks5h://` looks names up there too), each use switched on or off,
Streamlink and the video included: Streamlink is told to use it, and the video is fetched by PimpMyShell itself,
through the proxy, instead of by Windows. Finding a stream and playing it always go the same way, as Twitch's address
for a stream names the IP address that asked.

For Tor, each use can go with a random user name and password of its own, for stream isolation.

What's switched on never goes without the proxy: if it can't be reached, that fails, and if `pms-network.toml` won't
load, nothing goes online until it's fixed, and a notification says so.

Nothing is airtight, least of all software PimpMyShell gets for you from elsewhere, like Streamlink: if it matters,
Windows Firewall or another filter on the Windows Filtering Platform can keep `pmsd.exe`, `pms-gui.exe`,
`pms-twatch.exe` and Streamlink to your proxy. Streamlink runs as the `python.exe` that comes with it, in
PimpMyShell's `streamlink` folder, not as its `streamlink.exe`.

## Explorer, and restarting it

Windows can't take a DLL back out of a running process, so each new build Explorer meets stays in it until Explorer
restarts. Once it has at least 10 of them and 300 MB of memory, a notification says so, and Settings can turn that
off.

Explorer never restarts by itself. Asked to, from that notification, from Settings or with `pms restart-explorer`, it
won't with a folder window, file copy or Explorer dialog open in the taskbar's process. It asks Explorer to leave, the
way Exit Explorer does, and your taskbar is back in a few seconds.

## Turning it off

**Turning it off:** tray > *Pause* for a stock taskbar right now, tray > *Exit* to stop. `pms daemon stop` does the
same from a console.

## Uninstalling

**Uninstalling:** Settings > Apps > PimpMyShell. The uninstaller stops the daemon (stock taskbar and banners back),
removes the Run value and its Task Manager startup mark, the notification registration, the helpers' sandboxes (their
containers, and those of any other copy of PimpMyShell whose folder is gone, with the permissions given for them),
`%TEMP%\pms-update`, and whatever of PimpMyShell's own is in `%LOCALAPPDATA%\PimpMyShell`, each file by its exact
name: the logs, what it fetched and can fetch again (Streamlink, the free WADs and the speed demos, ROCK's data,
Lena), what it worked out and would work out again (compiled shaders, the park's light, NOVIDEO's room, the Twatch
favorites' pictures), and its notes to itself.

What's yours stays: your settings, in `%APPDATA%\PimpMyShell` (with PTV's files of yours; their defaults go), your
saved games, a WAD you put there yourself, NOVIDEO's answer, and `banners.txt`. Delete those folders by hand if you
want them gone.

A TAP stays loaded, inert, in the running explorer until explorer restarts or you sign out: it's usually a hard link
to the installed DLL, so it takes no room and no writing, and it lets an update replace that DLL while Explorer still
has it open (where a link can't be made, a copy).
