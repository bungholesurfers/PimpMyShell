## Download

### ⬇️ [Windows installer (x64)](https://github.com/{{REPO}}/releases/download/{{TAG}}/pms-setup-{{VERSION}}.exe)

The easy way. Installs PimpMyShell for your user alone (no administrator needed), starts it when you sign in, and uninstalls cleanly from Settings > Apps.

### 📦 [Portable zip (x64)](https://github.com/{{REPO}}/releases/download/{{TAG}}/pms-portable-{{VERSION}}.zip)

`pmsd.exe` (run it, and the taskbar's dressed), `pms-gui.exe` (the settings), `pms.exe` (the command line), `pms_tap.dll`, `pms-studio.exe` (where the TV channels are drawn), `pms-pimpbox.exe` and `pms-poom.exe` (the console and its Doom, under the GPL: `pms-pimpbox-COPYING.txt` and `pms-pimpbox-NOTICE.md`), `pms-rock.exe` (the console's Cro-Mag Rally, under CC BY-NC-SA 4.0: `pms-rock-LICENSE.md` and `pms-rock-NOTICE.md`), `pms-twatch.exe` (Twatch TV's player), `pms-twaterama.exe` (Twaterama), `pms-ears.exe` (what channel 1's videos hear the music with, with `pms-ears-NOTICE.md`), `pms-novideo.exe` and `pms-novideo-gpu.exe` (NOVIDEO's ray tracers) and `pms-fetch.exe` (what fetches from the internet), with `LICENSE.txt` and `Shrikhand-OFL.txt` (the licence of a font it carries), to unzip anywhere. No Start menu entry, and it doesn't update itself (it tells you when a new version is out); start at sign-in is in its tray menu.

---

- **Exclusively for Windows 11** (on a 64-bit Intel or AMD PC).
- **Not code-signed:** SmartScreen may warn about the download. Choose More info > Run anyway.
- Built with fat LTO, and profile-guided optimisation when the release had a profile. The SHA-256 checksums of every file are in `SHA256SUMS.txt` below.
- PimpMyShell uses the network to check GitHub for updates (every day or two if you agree when it asks, or whenever you ask), and to fetch what you ask it for: a game (Freedoom from GitHub, the Doom shareware episode from Debian, Cro-Mag Rally's data from its port's releases on GitHub), Streamlink (from GitHub), and NOVIDEO's one missing texture (from the Internet Archive, if you say yes when it asks). Twatch TV looks at Twitch for your favorites, fetches their profile pictures, and plays them through Streamlink. THC's weather comes from Open-Meteo once you choose a place for it, and in the US the National Weather Service's alerts and text forecast too. Unless you switch them off, it also fetches speedrun demos for the PIMPBOX from the Doom Speed Demo Archive (a few a day, while the console's on), and, while a TV is on the taskbar, the space station's telemetry from NASA by way of Lightstreamer's public server, for Number One, and NOAA's picture of the world's clouds by way of nowCOAST, for PTV's Earth. It sends nothing but the requests themselves. New versions of PimpMyShell can install themselves if Settings > General says so (it's on for new installs, and off if you had PimpMyShell before 0.1.13); it installs nothing else without asking you. Any of it can go through a SOCKS5 proxy (Settings > Network says what goes where).
- The PIMPBOX (`pms-pimpbox.exe`), with POOM (`pms-poom.exe`, on room, the Doom engine), is under the GNU GPL version 2. Its source, as built for this release, is in this tag's `pms-pimpbox/` folder and in the source archives below.
- ROCK (`pms-rock.exe`), Pangea Software's Cro-Mag Rally as Iliyas Jorio ported it, is under CC BY-NC-SA 4.0, as are our changes to it: they're in this tag's `pms-pimpbox/rock/` folder, and `pms-rock-NOTICE.md` says where the rest comes from.
