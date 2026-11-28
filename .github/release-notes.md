## Download

### ⬇️ [Windows installer (x64)](https://github.com/{{REPO}}/releases/download/{{TAG}}/pms-setup-{{VERSION}}.exe)

The easy way. Installs PimpMyShell for your user alone (no administrator needed), starts it when you sign in, and uninstalls cleanly from Settings > Apps.

### 📦 [Portable zip (x64)](https://github.com/{{REPO}}/releases/download/{{TAG}}/pms-portable-{{VERSION}}.zip)

`pmsd.exe` (run it, and the taskbar's dressed), `pms-gui.exe` (the settings), `pms.exe` (the command line), `pms_tap.dll`, `pms-pimpbox.exe` and `pms-poom.exe` (the console and its game, under the GPL: `pms-pimpbox-COPYING.txt` and `pms-pimpbox-NOTICE.md`), `pms-twatch.exe` (Twatch TV's player) and `pms-fetch.exe` (what fetches from the internet), to unzip anywhere. No Start menu entry and no self-updating (it tells you when a new version is out); start at sign-in is in its tray menu.

---

- **Exclusively for Windows 11** (on a 64-bit Intel or AMD PC).
- **{{SIGNED}}**
- Built with fat LTO, and profile-guided optimisation when the release had a profile. The SHA-256 checksums of every file are in `SHA256SUMS.txt` below.
- PimpMyShell uses the network to check GitHub for updates (every day or two if you agree when it asks, or whenever you ask), to fetch a game when you ask for one (Freedoom from GitHub, the Doom shareware episode from Debian), and for Twatch TV, which looks at Twitch for your favorites, fetches their profile pictures, and plays them (through Streamlink, from GitHub, once you get it). Unless you switch them off, it also fetches speedrun demos for the PIMPBOX from the Doom Speed Demo Archive (a few a day, while the console's on), and, for Number One, the space station's telemetry from NASA by way of Lightstreamer's public server (while a TV is on the taskbar). It sends nothing but the requests themselves, and installs nothing without asking you. Any of it can go through a SOCKS5 proxy (Settings > Network says what goes where).
- The PIMPBOX (`pms-pimpbox.exe`), with POOM (`pms-poom.exe`, on room, the Doom engine), is under the GNU GPL version 2. Its source, as built for this release, is in this tag's `pms-pimpbox/` folder and in the source archives below.