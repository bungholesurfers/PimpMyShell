; PimpMyShell's Windows installer, for Inno Setup 6 (https://jrsoftware.org/isinfo.php). `cargo xtask installer`, from
; the folder above, builds the release exes and compiles this into target\installer\pms-setup-VERSION.exe.
;
; It installs for the user alone, with no administrator: into %LOCALAPPDATA%\Programs\PimpMyShell, where Windows keeps
; per-user programs, with a Start menu shortcut to the settings and an entry in Settings > Apps. Starting at sign-in
; is a task, ticked to begin with; the settings' General page can switch it later, and an update leaves that as it found
; it. The config, in
; %APPDATA%\PimpMyShell (roaming), is the user's and is left on uninstall, as are banners.txt and the icons in
; %LOCALAPPDATA%\PimpMyShell (below). INSTALLER.md, beside this file, says how to build it.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Bin
  #define Bin "..\target\release"
#endif
; Written for Inno Setup 6.7 or later (the dark wizard, its backdrop and the colour behind it, below): an older one is said
; plainly here rather than as a setting it doesn't know.
#if VER < EncodeVer(6, 7, 0)
  #error PimpMyShell's installer wants Inno Setup 6.7 or later
#endif

[Setup]
; The id names the entry in Settings > Apps across versions: never change it.
AppId={{7C3E2F4A-9B61-4D8E-A2C5-5E1F0B7D9A36}
AppName=PimpMyShell
AppVersion={#AppVersion}
AppVerName=PimpMyShell {#AppVersion}
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
; {autopf} is %LOCALAPPDATA%\Programs for a per-user install.
DefaultDirName={autopf}\PimpMyShell
DisableProgramGroupPage=yes
; The box's moment: without this, the wizard opens on a question and the box appears only at the end.
DisableWelcomePage=no
DisableDirPage=auto
DisableReadyPage=yes
; x64 Windows only, and not Windows on Arm, which runs x64 programs but whose Explorer can't load an x64 DLL: the TAP
; couldn't go in, and what was installed would do nothing. (x64compatible, as this was, lets that happen.)
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.22000
UninstallDisplayIcon={app}\pms-gui.exe
UninstallDisplayName=PimpMyShell
OutputDir=..\target\installer
OutputBaseFilename=pms-setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
; Dark whatever Windows is set to: the bills are made for it, and the window is seen once.
WizardStyle=modern dark
WizardBackColor=#0F1411
WizardBackImageFile=art\backdrop-*.png
; pms-art draws these (cargo xtask art): the box as Setup's icon, the settings' tile of bills behind every page, the box on
; it for the welcome and finish pages and in the other pages' corner - each at the sizes display scales want.
SetupIconFile=art\setup.ico
WizardImageFile=art\wizard-*.png
WizardSmallImageFile=art\corner-*.png
AppPublisher=PimpMyShell
AppComments=Exclusively for Windows 11.
; The daemon is stopped by the code below (which also restores the stock taskbar), not by the Restart Manager.
CloseApplications=no

[Messages]
; Without the stock advice to close every other application: Setup closes PimpMyShell itself, and nothing else matters to it.
WelcomeLabel2=This will install [name/ver] on your computer.

[Tasks]
Name: "autostart"; Description: "Start PimpMyShell when I sign in"
Name: "desktopicon"; Description: "Add a PimpMyShell shortcut to the desktop"; Flags: unchecked

[Files]
Source: "{#Bin}\pmsd.exe"; DestDir: "{app}"; Flags: ignoreversion
; The TVs, drawn in a process of their own, which the daemon starts.
Source: "{#Bin}\pms-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms_tap.dll"; DestDir: "{app}"; Flags: ignoreversion
; The console, and the game it plays on Doom's engine: programs of their own, under the GPL, with what the GPL asks for
; beside them.
Source: "{#Bin}\pms-pimpbox.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms-poom.exe"; DestDir: "{app}"; Flags: ignoreversion
; ROCK, the console's Cro-Mag Rally: a program of its own, under CC BY-NC-SA 4.0 (neither MIT nor the GPL), with its
; licence and its notice (where it comes from, what's changed, how it stands beside the rest) beside it.
Source: "{#Bin}\pms-rock.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\pms-pimpbox\rock\LICENSE.md"; DestDir: "{app}"; DestName: "pms-rock-LICENSE.md"; Flags: ignoreversion
Source: "..\pms-pimpbox\rock\NOTICE.md"; DestDir: "{app}"; DestName: "pms-rock-NOTICE.md"; Flags: ignoreversion
Source: "{#Bin}\pms-twatch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms-fetch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms-novideo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\pms-novideo-gpu.exe"; DestDir: "{app}"; Flags: ignoreversion
; Twaterama: the TVs shown big over every display, which the daemon starts.
Source: "{#Bin}\pms-twaterama.exe"; DestDir: "{app}"; Flags: ignoreversion
; Channel 1's listener, and the notice of what it finds a song's beat with.
Source: "{#Bin}\pms-ears.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\pms-ears\NOTICE.md"; DestDir: "{app}"; DestName: "pms-ears-NOTICE.md"; Flags: ignoreversion
Source: "..\pms-pimpbox\COPYING"; DestDir: "{app}"; DestName: "pms-pimpbox-COPYING.txt"; Flags: ignoreversion
Source: "..\pms-pimpbox\engine\NOTICE.md"; DestDir: "{app}"; DestName: "pms-pimpbox-NOTICE.md"; Flags: ignoreversion
Source: "..\pms.example.toml"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; Shrikhand, compiled into the daemon for PTV's makeover show's title: its licence goes with it (OFL 1.1, condition 2).
Source: "..\assets\fonts\OFL.txt"; DestDir: "{app}"; DestName: "Shrikhand-OFL.txt"; Flags: ignoreversion
; The notice the background needs, as in the settings: read by the code below, and not installed.
Source: "..\pms-gui\src\legal.txt"; Flags: dontcopy

; What earlier versions installed under names that have changed: the console was pms-doom before 0.1.5, and pms-poom after
; that, until it was the PIMPBOX. (pms-poom.exe is the console's game now, which [Files] puts in place of the old one.)
[InstallDelete]
Type: files; Name: "{app}\pms-poom-COPYING.txt"
Type: files; Name: "{app}\pms-poom-NOTICE.md"
Type: files; Name: "{app}\pms-doom.exe"
Type: files; Name: "{app}\pms-doom-COPYING.txt"
Type: files; Name: "{app}\pms-doom-NOTICE.md"

[Icons]
Name: "{autoprograms}\PimpMyShell"; Filename: "{app}\pms-gui.exe"; Comment: "PimpMyShell's settings"
Name: "{autodesktop}\PimpMyShell"; Filename: "{app}\pms-gui.exe"; Tasks: desktopicon

[Registry]
; The same value (PimpMyShell) the settings' and tray's "start at sign-in" writes; the uninstaller removes it whichever wrote it (see below).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "PimpMyShell"; \
  ValueData: """{app}\pmsd.exe"""; Flags: uninsdeletevalue; Tasks: autostart; Check: AsksAboutSignIn

[UninstallRun]
; The helpers' sandboxes: their containers, and the permissions given to PimpMyShell's folders for them.
Filename: "{app}\pms.exe"; Parameters: "sandbox off"; Flags: runhidden waituntilterminated; RunOnceId: "SandboxOff"
; ROCK's data, which the settings fetched and can fetch again: the files it unpacked, by the list it kept of them (rock.rs), its
; licence, and what the console noted of the graphics card. Its saved games stay.
Filename: "{app}\pms.exe"; Parameters: "rock remove"; Flags: runhidden waituntilterminated; RunOnceId: "RockRemove"
; The versions that came by themselves, each a folder of its own in {app}\versions: each file by the list its version has of them
; (unpack.rs), and the copy of the settings kept to go back with.
Filename: "{app}\pms.exe"; Parameters: "versions remove"; Flags: runhidden waituntilterminated; RunOnceId: "VersionsRemove"

[UninstallDelete]
; What the updater downloads: the last installer it fetched, its log, tried.txt, a version that installs itself; then the folder, if
; that emptied it.
Type: files; Name: "{%TEMP}\pms-update\pms-setup-*.exe"
Type: files; Name: "{%TEMP}\pms-update\pms-setup-*.exe.part"
Type: files; Name: "{%TEMP}\pms-update\pms-setup-*.log"
Type: files; Name: "{%TEMP}\pms-update\tried.txt"
Type: files; Name: "{%TEMP}\pms-update\pms-portable-*.zip"
Type: files; Name: "{%TEMP}\pms-update\pms-portable-*.zip.part"
Type: dirifempty; Name: "{%TEMP}\pms-update"
; The logs and what's noted beside them, each by its exact name (pms_tap::logfile, update.rs, the TAP's tree dump).
; The config (pms.toml) and banners.txt stay: the config is yours, and banners.txt names the notification banners
; PimpMyShell switched off, should they need switching back on.
Type: files; Name: "{localappdata}\PimpMyShell\daemon.log"
Type: files; Name: "{localappdata}\PimpMyShell\daemon.1.log"
Type: files; Name: "{localappdata}\PimpMyShell\daemon.2.log"
Type: files; Name: "{localappdata}\PimpMyShell\tap.log"
Type: files; Name: "{localappdata}\PimpMyShell\tap.1.log"
Type: files; Name: "{localappdata}\PimpMyShell\tap.2.log"
; Where the logs were in 0.1.4; the ones above are older.
Type: files; Name: "{userappdata}\PimpMyShell\logs\daemon.log"
Type: files; Name: "{userappdata}\PimpMyShell\logs\daemon.1.log"
Type: files; Name: "{userappdata}\PimpMyShell\logs\daemon.2.log"
Type: files; Name: "{userappdata}\PimpMyShell\logs\tap.log"
Type: files; Name: "{userappdata}\PimpMyShell\logs\tap.1.log"
Type: files; Name: "{userappdata}\PimpMyShell\logs\tap.2.log"
Type: dirifempty; Name: "{userappdata}\PimpMyShell\logs"
; Where the logs are now, with the report saved beside them.
Type: files; Name: "{localappdata}\PimpMyShell\logs\daemon.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\daemon.1.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\daemon.2.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\tap.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\tap.1.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\tap.2.log"
Type: files; Name: "{localappdata}\PimpMyShell\logs\pms-report.txt"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\logs"
; The defaults of PTV's files, which PimpMyShell writes again whenever they're not its own; yours, beside them, stay, as the
; settings do.
Type: files; Name: "{userappdata}\PimpMyShell\ptv\city.defaults.toml"
Type: files; Name: "{userappdata}\PimpMyShell\ptv\park.defaults.toml"
Type: files; Name: "{userappdata}\PimpMyShell\ptv\traffic.defaults.toml"
Type: files; Name: "{userappdata}\PimpMyShell\ptv\level.defaults.toml"
Type: dirifempty; Name: "{userappdata}\PimpMyShell\ptv"
; What Settings > TV fetched, which can be fetched again. A WAD you put there yourself stays, as do saved games.
Type: files; Name: "{localappdata}\PimpMyShell\wads\freedoom1.wad"
Type: files; Name: "{localappdata}\PimpMyShell\wads\doom1.wad"
Type: files; Name: "{localappdata}\PimpMyShell\wads\freedoom-COPYING.txt"
Type: files; Name: "{localappdata}\PimpMyShell\wads\chosen.txt"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\wads"
; Where they are from 0.1.5 on, inside POOM's own folder among the games (POOM being what the console plays them with). Saved games stay, and so do the folders with them.
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\freedoom1.wad"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\freedoom2.wad"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\doom1.wad"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\freedoom-COPYING.txt"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\chosen.txt"
; The speed demos the console fetched from the Doom Speed Demo Archive (demos.rs), and what it noted of them.
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos\*.lmp"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos\demos.toml"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos\demos.toml-writing"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos\play.txt"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos\play.txt-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\poom\wads\demos"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\poom\wads"
; The console's compiled shader, which it compiles again whenever it isn't there: its own files by name, and the folders
; only if that leaves them empty. And where it was till 0.1.12.
Type: files; Name: "{localappdata}\PimpMyShell\vidya\boot\boot-*.vs"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\boot\boot-*.ps"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\boot\boot-*-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\boot"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\pimpbox\shaders\boot-*.vs"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\pimpbox\shaders\boot-*.ps"
Type: files; Name: "{localappdata}\PimpMyShell\vidya\pimpbox\shaders\boot-*-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\pimpbox\shaders"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\pimpbox"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya\poom"
; Number One's skate park's light, as last baked (skate/gi.rs), which it bakes again whenever it isn't there: in the TVs' own
; folder, and where 0.1.11 kept it.
Type: files; Name: "{localappdata}\PimpMyShell\studio\skate-light.bin"
Type: files; Name: "{localappdata}\PimpMyShell\studio\skate-light.bin-writing"
Type: files; Name: "{localappdata}\PimpMyShell\skate-light.bin"
Type: files; Name: "{localappdata}\PimpMyShell\skate-light.bin-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\vidya"
; The shaders the graphics card draws the TVs with (pms-draw's gpu.rs), which are compiled again whenever they aren't there:
; P&D's studio, PTV, its light and the pop-out's composite signal, each its own files by name, and the folders only if that
; leaves them empty. In the TVs' own folder, and where 0.1.11 kept them.
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\studio-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\studio-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\ptv-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\ptv-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\skate-light-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\skate-light-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\composite-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\studio\shaders\composite-*-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\studio\shaders"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\studio"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\studio-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\studio-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\ptv-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\ptv-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\skate-light-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\skate-light-*-writing"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\composite-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\shaders\composite-*-writing"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\shaders"
; Streamlink, fetched the same way, and the settings folder PimpMyShell gives it (its own, and each run's).
Type: filesandordirs; Name: "{localappdata}\PimpMyShell\streamlink"
Type: filesandordirs; Name: "{localappdata}\PimpMyShell\streamlink-home"
; Where a helper whose sandbox is switched off keeps its temporary files (pms-spawn's environment.rs): nothing but theirs.
Type: filesandordirs; Name: "{localappdata}\PimpMyShell\temp"
; The pictures of Twatch TV's favorites, made from what Twitch has for each (twatch/faces.rs), and the notes of who has none: its
; own files by name, and the folder only if that leaves it empty.
Type: files; Name: "{localappdata}\PimpMyShell\faces\*.png"
Type: files; Name: "{localappdata}\PimpMyShell\faces\*.none"
Type: files; Name: "{localappdata}\PimpMyShell\faces\*.png.*.tmp"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\faces"
; What the sandboxes last said went wrong, and the made-up logins each use goes to the SOCKS proxy as (net.rs).
Type: files; Name: "{localappdata}\PimpMyShell\sandbox.txt"
Type: files; Name: "{localappdata}\PimpMyShell\socks-logins.txt"
; The welcome's news already shown, the programs the tray icon was put on the taskbar for, and the logos notifications show:
; PimpMyShell's, PTV's and the PIMPBOX's. And the pictures in PTV's cards (tray.rs's PTV_ART), all named ptv-, and the crab's.
Type: files; Name: "{localappdata}\PimpMyShell\news.txt"
Type: files; Name: "{localappdata}\PimpMyShell\tray-pinned.txt"
Type: files; Name: "{localappdata}\PimpMyShell\pms-128.png"
Type: files; Name: "{localappdata}\PimpMyShell\pimpbox-128.png"
Type: files; Name: "{localappdata}\PimpMyShell\ptv-*.png"
Type: files; Name: "{localappdata}\PimpMyShell\crab-walk.png"
Type: files; Name: "{localappdata}\PimpMyShell\one-bug.png"
Type: files; Name: "{localappdata}\PimpMyShell\upgrayedd.png"
Type: files; Name: "{localappdata}\PimpMyShell\upgrayedd-plate.png"
Type: files; Name: "{localappdata}\PimpMyShell\microwave-asked.txt"
; How the last run ended (lastrun.rs), the most each of PimpMyShell's programs has held (leaks.rs), and the last crash's record
; (crash.rs), beside the logs: the logs' folder goes, if that leaves it empty.
Type: files; Name: "{localappdata}\PimpMyShell\run.txt"
Type: files; Name: "{localappdata}\PimpMyShell\run.txt.tmp"
Type: files; Name: "{localappdata}\PimpMyShell\memory.txt"
Type: files; Name: "{localappdata}\PimpMyShell\logs\crash.txt"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\logs"
; NOVIDEO's (novideo.rs): Lena as fetched, the room and its photograph as traced, the musical's stage and arena, their pictures,
; and whatever of them was being written. Not asked.txt, your answer, which stays, and the folder with it.
Type: files; Name: "{localappdata}\PimpMyShell\novideo\lena_std.tif"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\room-*.dds"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\photo-*.rgb"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\lena-*.rgb"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\stage-*.bin"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\arena-*.dds"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\room.png"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\photo.png"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\lena.png"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\stage.png"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\arena.png"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\musical-tried.txt"
Type: files; Name: "{localappdata}\PimpMyShell\novideo\*.part"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\novideo"
; The TAP copies Explorer loaded, one name each (lib.rs). One Explorer still has loaded stays until it restarts.
Type: files; Name: "{localappdata}\PimpMyShell\tap\pms_tap*.dll"
Type: dirifempty; Name: "{localappdata}\PimpMyShell\tap"
Type: files; Name: "{localappdata}\PimpMyShell\twatch.txt"
Type: files; Name: "{localappdata}\PimpMyShell\twatch-decoding.txt"
; That you've been told there's no Streamlink; and a long text you were shown in Notepad (tray.rs).
Type: files; Name: "{localappdata}\PimpMyShell\streamlink-told.txt"
Type: files; Name: "{%TEMP}\PimpMyShell, to read.txt"
Type: files; Name: "{localappdata}\PimpMyShell\settings-page.txt"
Type: files; Name: "{localappdata}\PimpMyShell\tree.txt"
Type: files; Name: "{localappdata}\PimpMyShell\update-checked.txt"
Type: files; Name: "{localappdata}\PimpMyShell\taskbar-told.txt"
Type: files; Name: "{localappdata}\PimpMyShell\welcomed.txt"
; Also kept for this PC alone: the request a restart of Explorer leaves for the daemon, the icons and pictures toasts were
; shown with, and where TV state was kept before it moved beside the config. Not seashell-carried-over.txt: it outlives an
; uninstall, or a reinstall with the settings gone would bring SeaShell's old ones back.
Type: files; Name: "{localappdata}\PimpMyShell\restart-explorer.txt"
Type: files; Name: "{localappdata}\PimpMyShell\pms.ico"
Type: filesandordirs; Name: "{localappdata}\PimpMyShell\icons"
Type: files; Name: "{localappdata}\PimpMyShell\tv.txt"

[Run]
Filename: "{app}\pmsd.exe"; Description: "Start PimpMyShell now"; Flags: nowait postinstall skipifsilent
Filename: "{app}\pms-gui.exe"; Description: "Open PimpMyShell settings"; Flags: nowait postinstall skipifsilent unchecked

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  WasRunning: Boolean;
  SettingsWereOpen: Boolean;
  SignInShown: Boolean;
  AllInPlace: Boolean;

// The notice, in fine print to the left of the buttons, on every page. It's long: it scrolls.
procedure InitializeWizard();
var
  Notice: TNewMemo;
  Text: AnsiString;
begin
  ExtractTemporaryFile('legal.txt');
  if not LoadStringFromFile(ExpandConstant('{tmp}\legal.txt'), Text) then
    Exit;
  Notice := TNewMemo.Create(WizardForm);
  Notice.Parent := WizardForm;
  Notice.Left := ScaleX(10);
  Notice.Width := WizardForm.BackButton.Left - ScaleX(22);
  Notice.Height := ScaleY(45);
  Notice.Top := WizardForm.ClientHeight - Notice.Height - ScaleY(5);
  Notice.Anchors := [akLeft, akRight, akBottom];
  Notice.BorderStyle := bsNone;
  Notice.ReadOnly := True;
  Notice.TabStop := False;
  Notice.ScrollBars := ssVertical;
  // Its own colors, not the style's; the style keeps the scroll bar.
  Notice.StyleElements := [seBorder];
  Notice.Color := $0A0D0B;
  Notice.Font.Name := 'Segoe UI';
  Notice.Font.Size := 6;
  Notice.Font.Color := $8FA697;
  Notice.Text := String(Text);
end;

// Whether this goes over an installed copy.
function Upgrading(): Boolean;
begin
  Result := WizardForm.PrevAppDir <> '';
end;

// A silent update has no way to ask, and the task it remembers is from the first install: start at sign-in may have
// been switched off since, and that's for its owner to undo.
function AsksAboutSignIn(): Boolean;
begin
  Result := not (WizardSilent and Upgrading);
end;

// Over an installed copy the task says how things are now, not how they were at the first install.
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpSelectTasks) and Upgrading and not SignInShown then
  begin
    SignInShown := True;
    if RegValueExists(HKCU, RunKey, 'PimpMyShell') then
      WizardSelectTasks('autostart')
    else
      WizardSelectTasks('!autostart');
  end;
end;

// Ends the processes called Name that run from this install's folder, and only those: a copy of the same program elsewhere
// (a portable one, a build being worked on) isn't this install's, and has nothing of it open. Returns how many it ended,
// or -1 if Windows couldn't say which they are.
function EndFromApp(Name: String): Integer;
var
  Locator, Service, Found, Process: Variant;
  I: Integer;
  Here, Path: String;
begin
  Result := 0;
  Here := Lowercase(AddBackslash(ExpandConstant('{app}')));
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\CIMV2');
    Found := Service.ExecQuery('SELECT ProcessId, ExecutablePath FROM Win32_Process WHERE Name = ''' + Name + '''');
    for I := 0 to Found.Count - 1 do
    begin
      Process := Found.ItemIndex(I);
      if not VarIsNull(Process.ExecutablePath) then
      begin
        Path := Process.ExecutablePath;
        Path := Lowercase(Path);
        if (Pos(Here, Path) = 1) and (Process.Terminate(0) = 0) then
          Result := Result + 1;
      end;
    end;
  except
    Log('Ending ' + Name + ': ' + GetExceptionMessage);
    Result := -1;
  end;
end;

// Ends this install's Name, as EndFromApp does. Should Windows not say which processes are this install's, it ends every
// one called Name, as installs before 0.1.5 did: better that than files left in use and an update half done. Returns
// whether any was running.
function EndOurs(Name: String): Boolean;
var
  Ended, Code: Integer;
begin
  Ended := EndFromApp(Name);
  if Ended >= 0 then
    Result := Ended > 0
  else
  begin
    Log('Ending every ' + Name + ', wherever it runs from');
    Result := Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im ' + Name, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  end;
end;

// Stops a running PimpMyShell: the daemon is asked to stop, which puts the stock taskbar (and notification banners)
// back; the settings window is closed. Notes what ran, so that a silent update starts it again. Only what runs from this
// install's folder is ended.
procedure StopPimpMyShell();
var
  Code: Integer;
begin
  if FileExists(ExpandConstant('{app}\pms.exe')) then
  begin
    if Exec(ExpandConstant('{app}\pms.exe'), 'daemon stop', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0) then
      WasRunning := True;
    Sleep(1500);
  end;
  // One that crashed, and is waiting to be started again, has nobody to answer that; but it was running.
  if EndOurs('pmsd.exe') then
    WasRunning := True;
  // The command line, which can be a daemon in a console, or anything else that holds its file.
  EndOurs('pms.exe');
  EndOurs('pms-studio.exe');
  EndOurs('pms-pimpbox.exe');
  // The console's games; and what the console was called before 0.1.7, for an update from one of those.
  EndOurs('pms-poom.exe');
  EndOurs('pms-rock.exe');
  EndOurs('pms-doom.exe');
  EndOurs('pms-twatch.exe');
  EndOurs('pms-fetch.exe');
  EndOurs('pms-novideo.exe');
  EndOurs('pms-novideo-gpu.exe');
  EndOurs('pms-twaterama.exe');
  EndOurs('pms-ears.exe');
  if EndOurs('pms-gui.exe') then
    SettingsWereOpen := True;
  Sleep(300);
end;

// Whether a file called Name in the program's folder is PimpMyShell's: what [Files] puts there, and what [InstallDelete] takes away.
// (cargo xtask check has this and those two agree.)
function IsOurs(Name: String): Boolean;
begin
  Result := Pos('|' + Lowercase(Name) + '|',
    '|pmsd.exe|pms.exe|pms-studio.exe|pms-gui.exe|pms_tap.dll|pms-pimpbox.exe|pms-poom.exe|pms-rock.exe|pms-twatch.exe' +
    '|pms-fetch.exe|pms-novideo.exe|pms-novideo-gpu.exe|pms-twaterama.exe|pms-ears.exe|pms.example.toml|license.txt|shrikhand-ofl.txt' +
    '|pms-ears-notice.md|pms-rock-license.md|pms-rock-notice.md|pms-pimpbox-copying.txt|pms-pimpbox-notice.md' +
    '|pms-poom-copying.txt|pms-poom-notice.md|pms-doom.exe|pms-doom-copying.txt|pms-doom-notice.md|') > 0;
end;

// Copies what's PimpMyShell's in the folder From (not the folders in it, nor anything else that's there) to the folder Dest.
// Returns the first file that couldn't be, or nothing.
function CopyOurs(From, Dest: String): String;
var
  Found: TFindRec;
begin
  Result := '';
  if not FindFirst(AddBackslash(From) + '*', Found) then
    Exit;
  try
    repeat
      if (Found.Attributes and FILE_ATTRIBUTE_DIRECTORY = 0) and IsOurs(Found.Name) then
        if not CopyFile(AddBackslash(From) + Found.Name, AddBackslash(Dest) + Found.Name, False) then
        begin
          Log('Could not copy ' + Found.Name + ' to ' + Dest);
          if Result = '' then
            Result := Found.Name;
        end;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

// The installed copy's files as they were, for as long as Setup runs: it writes over them one at a time, and one that can't be
// replaced (something has it open, the disk is full) would leave some of each version.
function Before(): String;
begin
  Result := ExpandConstant('{tmp}\before');
end;

// Whether the settings are to be opened again: they were open, or closed themselves for this, and said so (/SETTINGS=1).
function SettingsToo(): Boolean;
begin
  Result := SettingsWereOpen or (ExpandConstant('{param:settings|0}') = '1');
end;

// Starts what was stopped: the daemon, if it was running, and the settings.
procedure StartAgain();
var
  Code: Integer;
  Settings: Boolean;
begin
  Settings := SettingsToo;
  if WasRunning then
  begin
    ExecAsOriginalUser(ExpandConstant('{app}\pmsd.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
    // The daemon first: with none running, the settings would convert an old config too, at the same moment.
    if Settings then
      Sleep(1500);
  end;
  if Settings then
    ExecAsOriginalUser(ExpandConstant('{app}\pms-gui.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

// A silent install skips the finish page, so what was stopped is started again here. With a wizard, an unticked task is switched off.
// Either way, what's installed now is what runs, not a version that came by itself (versions.rs), as it may be older on purpose: the file
// tells PimpMyShell so, which puts the settings back if a newer one converted them, and takes that version's folder away. Only now, with
// everything in place: a failed install puts back what ran before.
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    Exit;
  AllInPlace := True;
  if DirExists(ExpandConstant('{app}\versions')) and not SaveStringToFile(ExpandConstant('{app}\versions\installed.txt'), '', False) then
    DeleteFile(ExpandConstant('{app}\versions\state.txt'));
  if not WizardSilent then
  begin
    if Upgrading and not WizardIsTaskSelected('autostart') then
      RegDeleteValue(HKCU, RunKey, 'PimpMyShell');
    Exit;
  end;
  StartAgain();
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopPimpMyShell();
  Result := '';
  if not FileExists(ExpandConstant('{app}\pmsd.exe')) then
    Exit;
  if not ForceDirectories(Before()) then
    Result := 'its folder'
  else
    Result := CopyOurs(ExpandConstant('{app}'), Before());
  if Result <> '' then
  begin
    // With only some of them kept there'd be nothing whole to put back; and nothing's been replaced yet.
    DelTree(Before(), True, True, True);
    Result := 'PimpMyShell was left as it was: Setup could not keep a copy of the installed version (' + Result + ') to go back to if the install fails. Is the disk full, or is something using the file?';
  end;
end;

// The last thing Setup does, whatever came of it. An install that failed, or was cancelled, once PimpMyShell had been stopped
// for it: the version that was there is put back, and started again.
procedure DeinitializeSetup();
begin
  if AllInPlace or not (WasRunning or SettingsToo or DirExists(Before())) then
    Exit;
  try
    if DirExists(Before()) then
    begin
      Log('The install did not finish: putting back the version that was there');
      CopyOurs(Before(), ExpandConstant('{app}'));
    end;
    StartAgain();
  except
    // Over before it even knew which folder it was for.
    Log('Nothing started again: ' + GetExceptionMessage);
  end;
end;

// Stopped once you've said yes to uninstalling it, and not before. The settings can turn starting at sign-in on after the install, and
// Task Manager can mark it off: both go with the app.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopPimpMyShell();
  if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'PimpMyShell');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'PimpMyShell');
    // The name and logo PimpMyShell's notifications go out under (tray.rs).
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\AppUserModelId\PimpMyShell');
  end;
end;
