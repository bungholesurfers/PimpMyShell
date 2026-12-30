# How PimpMyShell diddles Explorer

How it works inside, for whoever wants to check what it does, or change it. What it is, what it changes on your PC and how
to get it are in the [README](README.md).


The Windows 11 taskbar is a system XAML (`Windows.UI.Xaml`) island hosted inside explorer.exe. PimpMyShell gets a DLL
into that process through the front door Microsoft built for Visual Studio's Live Visual Tree, and then edits the
taskbar's element tree from inside.

```
 pmsd.exe (daemon, your session)                         explorer.exe
 ├─ config, hot reload                                   └─ pms_tap.dll (the "TAP")
 ├─ PDH / DXGI / NVML sampler    \\.\pipe\pms-tap-N         ├─ IVisualTreeService3 (mirror of the taskbar tree)
 ├─ mic watch (consent store)  ─── length-prefixed ───▶     ├─ command interpreter on the pipe thread
 ├─ toast listener + banners      text commands             └─ XAML / Composition work on the UI thread
 ├─ watchdog (exit code, event log)
 └─ tray icon
```

## The crates

| Crate | What it is |
| --- | --- |
| `pms` | the daemon (`pmsd.exe`, windowless; `pms.exe daemon` in a console), the `pms` command line, config, sampler, watchdog, tray, updater; and the TVs' channels (`tv.rs`), drawn in the studio (`pms-studio.exe`, `studio.rs`, below), every set drawing on the same ticks of one clock and resting while it has nothing new; and with nobody who may be watching (no keyboard or mouse for ten minutes, the display off or the session locked: money's `here`), but never while a Media Pimper card is up, its channels hold rather than move. What a channel shows goes by the wall clock, watched or not (the crab, Captain Midnight's tape, P&D, PTV's skater and its clock, whose bumps and shows a set that's just tuned in joins where they've got to), so a set that comes back to a channel shows what one that stayed does. A set's thread never makes anything big before its first picture: PTV's park is made on a thread of its own from the moment the dial is on its way there (`iss/skate/making.rs`), the set showing WORM's letters filling in till it's done, and its baked light (`iss/skate/gi.rs`) has a meter up while it's worked out. THC's box, too, goes on by the wall clock (`pimpcast.rs`'s `Crashes`, one timeline settled whenever a set looks): a set tuned in shows wherever it's got to, its forecast, a crash or the boot after one, every set showing it (and their cards) crashes at the same moment, and the logo's boot plays only when the box really reboots; its crawl (`pimpcast/crawl.rs`) gives each item a slot of time from its letters, so the set's strip and the card's bar bring the same item in at the same moment, shuffled anew each pass by hashes of the run's deal, the weather service's bulletins alone and in order while there are any, its pictures presented to a DirectComposition surface of the daemon's (`pms-draw`'s `straight.rs`, one Direct3D device for every set) that the TAP shows as it does a Twatch player's, so that no frame of theirs costs Explorer anything; through the screen as pixels where that can't be. P&D, channel 401 (`money/`), is two layers: the show's picture (a plate of the studio seen through a 2D camera, for its crash zooms, and its graphics), made only as often as it changes, and over it every frame its ticker, at 60 a second where the picture goes straight and 20 where it goes through Explorer; it's all made up, offline. Twice a loop it takes a commercial break as a live business channel does (`money/breaks.rs`): the ticker rolls on, where it would have been at every frame, and the ads (`money/ads.rs`) play squeezed into a box above it, 4:3, beside a frame of the network's own (the clock, the indexes, what's on after the break); what's been written since keeps each piece's timing in one list of cues, which its drawing, its jolts and its pace all read (`money/cue.rs`). With a TV's remote up, whatever the channel, the card beside it (the Media Pimper, `pms-tap/src/pimper.rs`) plays that channel as a viewer's tuner card captured it (`feed.rs`), following the set from channel to channel: the channel's 640 by 480 screen (THC's `pimpcast/feed.rs`; P&D's `money/feed.rs`, the show's own run-down drawn again at that size; Number One's `iss/feed.rs`, PTV's bumps and shows played again by twins made from the same recipe, their graphics drawn for that size by the same code at the same moment, `iss/fine.rs`: smooth letters, the graphics package at its own size, YOU ARE WATCHING on the set's steps; the bug the channel's logo (`iss/badge.rs`, drawn with `feed/shape.rs`), a see-through gray of itself in the bottom right of title safe, in colour while the set's bug makes a move, laid over the finished picture by the feed, which lays it again in its box alone on each tick of the card's clock while its colour wipes in or out (`Feeder::fading`); the main program a skater in a park on the Moon (`iss/skate/`), in 3D as the bumps are, on the sets and the card alike: a skating game that plays itself (the `pms-skate` crate), one game by the clock for every set and the card, so that they show the same moment; a set steps him 15 times a second as he skates and 5 at rest while anybody may be watching, at his spot over a kept plate of the park, and elsewhere the whole park, its faces looked past a run at a time where none can be seen and the rest drawn nearest first (solid's `Fixed`), which the graphics card is handed once and keeps; the park lit by global illumination where it's on (`gi.rs`: lightmaps of an eighth of a metre all over the park, coarser further out, baked in the background when the Sun, Earth or the lamps change enough to show, on the graphics card the TVs draw with where there's one (`gi/card.rs`, compute shaders compiled by Windows' own compiler, on a device of its own beside the sets', trimmed and let go after, as the sets' kept ~113 MB of the card's of each bake for as long as there was a set, in slices that hold its lock only to hand each over), and otherwise on the processor, below everything else: the same sums on both, in rounds, each looking once at every light and a few ways round each texel at the park as lit by the rounds before it, on the card 96 rounds for the park and 15 m round it and 24 for what's further off, on the processor 5 and 3; the card's slices timed by its own clock (timestamp queries), as what's queued ahead of them, the TVs' frames, isn't the bake's; what's shown meanwhile packed by the card; all that a texel picks in a round (where round it, where on the light) from one eight-dimensional sequence, as two that go in step leave each texel at a shadow's edge its own wrong light however many rounds there are; each tile's texels from edge to edge of it, and those on an edge made the same as the ones on the edge of the tile beside them, on the same face or the next round a curve, so that the light goes on across a ramp's flats rather than in steps (`weld`); what glows (whatever's drawn unlit but paint: neon, signs, lit rooms, tubes) is a light of its own; the straight light is summed as a picture's numbers, as it's drawn, and what bounces as light (each surface's colour made light and brightened as a baker's are), so that colour bleeds; the first bake is shown going out over the park from his spot as it's worked out, and a later one turns the light there is into its own a little at a time (`Showing`); the lamps always on, showing less by day; probes for what moves; drawn by solid a texel looked up per pixel, and on the graphics card from an atlas, `gpu3d.hlsl`'s `gi_light`, its texels kept as the card reads them, `R9G9B9E5` (`pms-draw`'s `light::pack`); in its darkest places by night his helmet lamps come on, `lamps.rs`: two warm spotlights from his helmet lighting what's drawn where it stands, worked out per pixel by solid and by `gpu3d.hlsl`'s `lamp_light` alike, and their beams seen in the dust as a soft glow, how much of each pixel's way from the eye passes through each beam worked out in closed form, solid's `Effect::Haze` and `gpu3d.hlsl`'s `beam_haze`; whoever's on a board casts shadows (`shade.rs`), their limbs as capsules seen from the Sun or Earth and from each lamp near them, each light darkening what's drawn behind them by its share of the light where their shadow lands, soft as the light is big and the ground far from the limb, solid's `Effect::Shades` and `gpu3d.hlsl`'s effect 8 alike; and so do the rails and the floodlights' masts near the camera on the card's picture, their bars, posts and masts too thin for the baked light's texels, which leaves them out of every light's way (`park.rs`'s `THIN`), each from the two lights that light it most, only what of it each sees (found along it and kept while the light stays); the Sun's disc hidden pixel by pixel by whatever's in front of it, and its flare as much as the disc is seen), the road behind it driven (`road.rs`: 20 steps a second, the same for whoever asks, begun again from a moment a little before the one asked for when that's far from the last, its cars following whoever's ahead and changing lanes where it pays and is safe, after the intelligent driver model and MOBIL, slowing for bends, giving way where their ways cross or merge, by a junction's lights where the side road comes in, and through WcDong's drive-thru), out through a cut in the rim to where its cars come on and go off 3.2 km each way, and its sky's cars a pure function of the hour, on routes out past where a dot of one fades out (`traffic.rs`); the watcher's cameras from Number One's card (`control.rs`), one round him and one that flies anywhere, both looked round by dragging the Media Pimper's picture; the city round it carrying our own parody brands, WORM's, JPEEL's, SpaceSex's and Blue Ball's, in stroke letters of their own (`brands.rs`); beside the park a container yard whose near end is a spot the crew skate (`yard.rs`, and `pms-skate`'s `park.rs`); and past the rim, the other way from Earth, a city 14 km deep (`city.rs`: block after block of ordinary buildings on lots of real sizes, stepped back as they rise, each party's in its own style, towers clustered round supertalls up to 2.4 km high, the furthest sunk below the horizon by the Moon's curve, and those that can't be seen from the park, far off, made boxes; their windows a texture that lights the wall itself and glows by night, worked out exactly near and as what they come to far off, in the shade of the buildings round them the Sun's way and darker down in the streets, the corporations' glass showing the buildings across from it (their windows, lit or not, in each pane), the ground, Earth and the Sun, and their metal its sheen: what's round a building made up a square of the city at a time from hashes, as its lots are, the same on the graphics card (`skate.hlsl`'s `skate_city_facade_at`); what's set by hand of it (its clusters and supertalls, its styles, its glass) in `assets/skate/city.toml`, compiled in and read afresh by a test (`skate/data.rs`, which reads the park's floodlights, `park.toml`, and the traffic's figures and paints, `traffic.toml`, the same way), and handed to that shader as constants; each of the four (the level too) with what you've set in the settings' `ptv` folder laid over it, setting by setting, as the studio starts (`skate/yours.rs`: beside each of yours, `<name>.defaults.toml`, PimpMyShell's own, written again whenever it isn't what's built in; the daemon starts the studio again when one of yours changes); a set has it as one card a building turned to the park, cut to what shows over the nearer ones, since drawn whole the processor's cost is every hidden face behind each one seen, and the card's picture has it whole only on the graphics card), and the card draws the moments between on its own clock, 60 a second, on the graphics card; his HUD says the tank (`hud.rs`: the number big over a sight glass, the trick he's doing and its points), and the card's graphics over it (`iss/glow.rs`) have a bottom line of the station's other readings that only the card has room for, and which is never a picture for a set; the set's own channels' `tv/feed.rs`, Captain Midnight's message in a character generator's letters of our own straight over the bars; the console's own picture, from the screen it puts it on whole, scaled 4:3 and sent down a 480i component cable into a capture card instead, `feed/console.rs` and `feed/component.rs`), sent as NTSC and captured whole, 720 by 480, with a subtle analog touch (`feed/signal.rs`) or as composite (see The Media Pimper's signal), and shown at 4:3. On THC, channel 5, another card goes beside the remote first (pms-tap's `motif.rs`): an X client of the box's, as Motif's window manager framed one, whose one key, FLIP BITS IN a part of the box, crashes the box under every set showing THC (and the Media Pimper's picture of it) through the same crash as one that's due (`pimpcast.rs`'s `Crashes::ask`); the part is a new one each time the box comes up, dealt by a hash of when it first did. The screens' words are set in Windows' own faces, picked by what they're for as 2000s TV picked them (P&D's ticker going by in Bahnschrift's bold at its normal width, black on a white band, its figures in the condensed bold, its lower thirds in Arial for Helvetica, its titles in Arial Black; THC's in Segoe UI for Frutiger, its cable company's logo a crescent of our own (`pimpcast/cable.rs`); PTV's flag in Arial Black, its cards and glass panels in Arial, its toy-block captions in our own round strokes, its sponsors' ads in their agencies' faces, Times New Roman, Palatino, Impact, Georgia and Arial Black (`reel.rs`'s `Reel::cast`)), drawn by DirectWrite on the feeds' thread into the screen, and let go of with the card (`feed/fonts.rs`); our own stroke letters stand in where a face isn't installed (`feed/sans.rs`). It's drawn on a thread of its own for each card, below the sets' (`feed/thread.rs`'s `Origin`), from the moments the sets give it, so that a set never waits on it; P&D's and THC's forecast on the card's own clock, a 60th further each picture while their set keeps up, the rest as the set last said; what moves on P&D moving at 60 a second there where the graphics card draws it (its cameras, its people: `show::sixty`), whatever its pace on the set, but at the set's for a while where too many of them are missed (`money/feed.rs`'s `Keeps`); only while the card's open, on a surface of its own. Between its beats PTV moves as a 2000s cable package did (`iss/mograph.rs`): its bands push the main program back in over whatever it played, and each show back in after its act break; each show opens with a card of its own (ALL NEW, its title), PTV NEWS with the bands alone; and a show carries the TV Parental Guidelines' rating in the top left for its first seconds and after its break. Each is a step of 15 a second from when it began, so a set and the card show the same step; on the card the video credits are set in Trebuchet MS for MTV's Kabel, the tagline and ALL NEW in Georgia for its IDs' Clarendon, the ratings in Arial Black, and PIMP MY THRONE's title in Shrikhand (OFL, `assets/fonts`, compiled in and read from memory, never installed). Number One's PTV (`iss/`: its bumps, shows and ad breaks) draws in 3D with a tiny software renderer, solid (`pms-draw`), which any channel may draw with too. P&D's feed draws its studio and the interview's people with solid's ways on the graphics card instead, and so do PTV's bumps, shows and ads on Number One's feed: one drawing of solid's there (`pms-draw`'s `gpu3d.rs`, `gpu3d.hlsl`), each program with its own part of the shaders before it (P&D's room and textures, `money/studio/gpu.hlsl`; PTV's textures' twins and busiest backgrounds, `iss/gpu/`, its sky, synthwave grid and TV walls drawn there for the feed's size, solid painting the same a pixel per two by two when it must). P&D hands it plates (the set kept on the device, the cast drawn over it); PTV, while the feed draws, has a frame of solid's keep what it's asked to do over its background and hands it all over when it's halved (`pms-draw`'s `card.rs`; PTV's part, `iss/gpu.rs`). Every renderer on the graphics card, these and the composite signal's, holds it the same way (`pms-draw`'s `gpu.rs`, `Life`): on the device the feed's surface is presented with, never one of its own; its shaders compiled once a version by Windows' own compiler, kept in `shaders`, and kept in the process for its life, so the card opened again draws there from its first frame; never waiting on the card with the device's lock held; the picture read back where solid's would have gone. solid draws any frame it can't (no device, a software one, as a remote session given no graphics card has, a texture it hasn't, a failure, then a while after). THC's real weather (`weather/`) is fetched only once a place is chosen (kept in `pms-thc-place.toml`, beside the settings) and while there's a TV: Open-Meteo's forecast every half hour, and in the US the National Weather Service's alerts and text forecast, each answer read in the daemon (`weather/openmeteo.rs`, `weather/nws.rs`), and kept for THC in `weather::latest()` |
| `pms-tap` | the TAP loaded into explorer. Draws everything in the taskbar and serves the pipe. A library, which the daemon and the settings use too (the pipe's names, the logs, the folders); `pms_tap.dll` itself is made by `pms-tap-dll`, in its `dll` folder: the two functions COM asks for, handed on to the library. Apart, so that builds for the daemon and for the tests don't write over each other's library |
| `pms-xaml` | a `windows-bindgen` projection of the slice of `Windows.UI.Xaml` it needs. windows-rs stopped shipping XAML, but its metadata still describes it |
| `pms-gui` | the settings: WinUI 3 (windows-reactor) where the Windows App Runtime is installed, else egui, over one model; `--ask`, the daemon's questions as WinUI 3 windows; and `--novideo`, NOVIDEO's window (novideo.rs, Direct2D): it asks (unless Lena's on disk, `--lena-here`), shows the trace, its views clickable to a window of their own at 1:1, panned by the pointer, and, on an NVIDIA card, what its driver says while it races (nvml.rs: `nvml.dll`, which NVIDIA's driver puts in Windows' folder, loaded from there only) |
| `pms-twatch` | `pms-twatch.exe`, Twatch TV's player, one process for every set's stream (`wall.rs`: the streams' frames go side by side onto one surface, presented once for them all on a beat, and each set's screen is offered its part of it, `pms_screen::Part`; four streams to a surface, with a graphics device and a drawing thread for each four, as one device can't decode and draw sixteen big streams in time. The card's video decoder, one queue for everybody, gets through some twenty streams of 720p60 and then falls behind with all of them at once, so `share.rs` watches how busy it is (`D3DKMTQueryStatistics`), finds out how much it can be given, and has the processor decode the rest, by the same decoder of Windows' (`soft.rs`: a device manager that has no video decoder to give, and the decoder kept to two threads). That decoder's told how late each of its frames is, and after a few hundred late ones in a row shows the first of each segment and nothing else, for good, which looks frozen: it's kept from that (`soft.rs`'s `noticed`), so a stream that a busy PC held up catches up in a moment; a stream that's to move is started again there beside itself, unseen, from the renditions it was found with (Twitch answers a stream's own address only for so long), and takes its own place once it shows frames; and one there's no room for on either is `crowded`, and comes smaller, until the player says there's room again (`spare`). Not every card says how busy its decoder is, or says so rightly: then it's told by the frames that are shown, as a decoder with too much to do is late with every stream at once, where a slow network's late with some. With all of them as small as they come (no less than 360 lines, for this) and still too much, it says how many there may be (`fits`), and the daemon turns off as many of Twaterama's own sets, never one of the taskbar's nor the one with the focus. Where another program's what's keeping the card or the processors busy, it bides its time before that, and says as many as before once it's done. A card with no H.264 decoder at all is given none of them. What a card and the processors turned out to take, the daemon keeps in `twatch-decoding.txt` and tells the next player (`managed`, `room`), so that it's only once found out by falling behind; it's still tried with more after a while. `share.rs`'s tests play all this out against made-up PCs, the weakest there may be among them. A stream that's run out of video for a moment has its clock stopped until there's more (`engine::run_dry`), so that it goes on where it was, and its sound comes up over a second or so and goes over half of one, never at once (`fade.rs`); one whose frames still keep coming too late starts again a few seconds back (`engine::on_time`), and the daemon asks for a smaller one when that or a stall happens twice in a minute, `twatch/player.rs`'s `Pace`. While Twaterama covers the taskbar, a set's small picture is drawn once a second; a presenting player of its own for each stream cost twice the GPU packets, three times the kernel's time, and had the desktop's compositor make a frame for every one of theirs). For each stream it fetches the stream itself (the playlists, `hls.rs`; which rendition, `abr.rs`; an ad break Twitch stitches in is more of the stream) and hands it to Windows' Media Engine on its own Direct3D device (`engine.rs`: fragmented MP4 through Media Source Extensions, MPEG-TS through a byte stream of ours, a muted set's sound taken out of it first, `ts.rs`), and where the engine can't play a stream, Windows' MediaPlayer does, in a `pms-twatch.exe` of that stream's own (`winrt.rs`), which the set shows with a blue light. A graphics card that's reset takes the device with it, and every engine on it: the player says it's `lost` it, with Windows' reason (whose work hung the card), and ends, and the daemon starts every stream again at once on a new one, none of it blamed on the engine (`PMS_TWATCH_PLAYER=loses` has it pretend, 25 s in). Each frame is averaged down on the GPU and presented to a DirectComposition surface, which the TAP shows under the set's picture (the daemon offers it the surface's handle through the screen's shared memory; the TAP takes one only from pms-twatch.exe or the daemon, and only if it's a surface), with no copy and nothing on Explorer's UI thread for any frame. Until then, or where it can't be, frames go through the screen as pixels. With a proxy, the engine's player fetches through it itself, and every request Windows' MediaPlayer makes goes through an `IHttpFilter` of ours, so Windows' HTTP stack never sends one |
| `pms-twaterama` | `pms-twaterama.exe`, Twaterama: a window over every display, Windows' compositor, in which the TwaTVs and the TV's sets fly out of the taskbar into a dark room, in a row, a grid, a mosaic or floating (`layout.rs`'s `View`, Tab between them; the mosaic's tiling is searched for, the one covering the most of the display, and kept). A set that goes off while it's up leaves it, and one that comes on joins. With its switch for every live favorite on (`[twatch] twaterama_favorites`, and the bar its mouse brings up), the sets' thread gives it sets of its own for the live favorites no set on the taskbar shows, up to 32 TwaTVs in all (`twaterama_most`; `twatch/mod.rs`'s `own_sets`): played by the same player, drawn to nobody, never kept, ranked below the taskbar's as the overflow's sets are, and gone when it ends; they come out of the void rather than the taskbar. Beside that bar it says how many favorites are live, how many streams the graphics card's decoding and how many the processor (the player says so as it changes, `decoding`), and how fast the video's coming: each player counts what it fetches as it comes (pms-twatch's `net.rs`) and says so once a second, and `rama.rs` has it over the last eight. It's handed the pictures' surfaces and shows them as they are: the daemon's `twatch/rama.rs` duplicates the players' into it, and the TV sets', which it reads from their screens as the taskbar does (the set's own picture, and its channel's feed, the Media Pimper's, asked for while it's open, which shows 4:3 with the set in its corner pixel for pixel, smaller only on a TV too small for it). It says how tall each TV comes to rest, and the daemon has each TwaTV's stream as good as that needs (`lines_for`: its pixels, or what the eye tells apart there, the display's size read from its EDID, a little over; from Twaterama's quality up, and the focused one a step more, up to 1080p; up after 2 s, down after 12). The other displays show the TVs either side of the focused one, dimmed. Another window in front (Alt+Tab) or its own key puts it away: the TVs fly home and the window's minimized, with a button on the taskbar as any window has (`button.rs`), but it's only said to be `minimized`, so every stream goes on, and it's `restored` to where it was. A right click on a TV is told to the daemon (`about`): for one of the TV's sets it has the taskbar's own remote come up there (`remote at`, over this window, which neither of them takes the front from), and for a TwaTV it says what goes on a card (`about.rs`), again each second while that's up. Away for half a minute, its bigger pictures go and its streams come as small as they may (`rama.rs`'s `fit`; one that's heard is kept at 480p), till it's back. What's done to the window itself is done with nothing of the app's borrowed (`Act`), as Windows calls back in before it's done. As it's left, the taskbar's sets are dealt your favorites afresh, and one that's to go on to somebody it was playing itself is given that stream as it is, player and all (`mod.rs`'s `pass_on`, which any set's new channel goes through): only its pictures are offered again, through its new set's screen. Its text is DirectWrite on a composition drawing surface, and every move is a compositor animation, so a busy process never makes it stutter. `layout.rs` is where each TV goes, and is tested; `--film` films it on stand-ins, off screen (`--two` as if there were a second display), and `PMS_TWATERAMA_FILM` has the daemon's film itself on the real sets. With `--pimper`, it's the Media Pimper in a window of its own (`pimper.rs`, below) |
| `pms-ears` | `pms-ears.exe`, which hears what the PC plays for channel 1's videos and says only figures about it (its bands, its kicks, its beat), on a board in shared memory; and the library the board and the figures are read with |
| `pms-fetch` | `pms-fetch.exe`, every request the daemon and the settings make (Twitch's pictures, decoded there, playlists, downloads, the updater's, the ISS's telemetry for TV channel 37, THC's weather for channel 5 and the settings' search for its place, Test), with win32k off when it's sandboxed; neither of them holds a TLS library. What comes back as JSON (THC's weather, the speed demos' list, GitHub's releases) is read by whoever asked, capped and into types that take only what's used; pictures and zips are opened here. Two run when some uses go through the proxy and some don't, so the ones that don't never open a way around it. Sandboxed (LPAC) with a proxy, it gets each connection as a socket the daemon connected to the proxy and does the SOCKS itself. `pms-fetch.exe relay` is the relay in the other helpers' containers, their only way to a proxy on 127.0.0.1 |
| `pms-skate` | the skating game PTV's main program is: no drawing, no clock, nothing but the standard library and the reading of its level's file. 120 steps a second, the same from the same start: the park as solid shapes swept from outlines, with its rails, ledges, copings and lips (`level.rs`, `park.rs`; where everything is and how big in `assets/skate/level.toml`, compiled in, or read afresh from the file `PMS_SKATE_LEVEL` names, which `cargo xtask look` sets); somebody on a board as a body with speed, on the ground, in the air, on an edge, stalled or down, after the arcade skating games of 1999 to 2003 (`body.rs`: pumping and gravity on a ramp, vert that comes back down into it, snapping to an edge, balance that goes off faster the longer it's held, reverts and manuals that keep a combo, falls for the reasons there are); the tricks and what they're worth (`tricks.rs`, `score.rs`); whoever holds the pad (`player.rs`), who looks round for something to do, plays a few ways on out ahead in his head and takes the best, his hands late and shaky as hands are; on foot, finding his way round what's in the way (`foot.rs`); the jointed rig, its feet put and its legs bent to reach, and how it stands for all of that (`rig.rs`, `acting.rs`), and the moves at his spot, keyed by hand (`moves.rs`); the camera behind him (`camera.rs`); and the show of it (`world.rs`: two minutes against the clock, then his spot or the kiosk, six others skating and a few about on foot, a moment each sixtieth of a second) |
| `pms-draw` | the TVs' 3D and the graphics card it's drawn on, which every channel shares, knowing nothing of any of them: solid, the renderer on the processor, and its meshes, materials, cameras and frames (`solid.rs`); the light a scene can have besides, the Sun's and Earth's, a probe's, lightmaps (`light.rs`); what solid draws, drawn the same by the graphics card (`gpu3d.rs`, `gpu3d.hlsl`: what never moves is handed over once and kept there while it's wanted, and once 64 MB of that has been let go the driver's told to let go of it too), and solid's frames handed to that while a feed draws (`card.rs`); how every renderer there holds the card (`gpu.rs`); and the one Direct3D device, with the sets' pictures put up straight to the taskbar (`straight.rs`). A channel hands over what's its own: its textures and their twins in the shaders (`Program`), its backgrounds (`Painter`), what its textures are drawn with at the feed's size (`with_twins`), the skate park's baked light (`Baked`); the daemon, at its start, its log and where compiled shaders are kept (`host`; a test says nothing, and draws only on devices of its own). Its feature `testing`, which only `pms`'s tests ask for, is those devices, the counts and the failures they need |
| `pms-livinginabox` | the room Jetsung Wang's jacket reflects on P&D: a Cornell box, furnished, path traced (next-event estimation, photon-mapped caustics) into a BC1 cube map of 256 texels a face, and photographed at 768 by 432, Lena on its walls at her own 512 pixels, her eyes barred; the same to the byte for the same Lena; and the missing texture's checks until it is. Its cube maps' and BC1's code is Earth's too (xtask's earth.rs). Its `gpu` module is the same room for the graphics card: its numbers written out as WGSL constants, the teapot's triangles, tree, the caustics' photons and Lena in buffers, `trace.wgsl` the path tracer, a thread a path; the teapot met by the card's ray tracing cores (`pot_query.wgsl`) or by walking its tree (`pot_tree.wgsl`) |
| `pms-novideo-gpu` | `pms-novideo-gpu.exe`, NOVIDEO's tracer on the graphics card: wgpu, on Vulkan only. With ray queries, every solid thing in the room (the teapot, the tall block, the TV, the chain, the picture lights, as triangles: pms-livinginabox's `solid_tris`) is in acceleration structures for the card's ray tracing cores, three by their masks (the teapot alone; the rest; the front wall's picture light, which the photograph leaves out), and `meet` asks them with one ray query; without, `meet` meets them by their shapes' own sums, pasted into it (`solids_by_shapes.wgsl`: in a function of their own the card's compiler made them half as quick). The cores are proved before anything says they trace (`probe`): the same rays at the teapot alone (they must meet it as often, and 1.5× as fast) and through the whole room (faster), both ways; the window and the log get the times, and the cores trace only if proved. Given Lena as the walls show her (her 512×512, read from her TIFF by `pms-novideo.exe --lena`), never her file: it draws, so its sandbox is an AppContainer, not an LPAC (the card's Vulkan driver doesn't load in one), win32k on. Says `device` first (whether it has ray queries, and whether it's NVIDIA's), or `unable`; then `cores`, and as pms-novideo does, the views a whole image every 750 ms from a thread of their own. Dispatches of about 12 ms; quietly, it rests as long as each took. It takes pms-livinginabox's `gpu::ROUNDS`. Watched on an NVIDIA card it races the processor (the window's joke): the processor traces the same room alongside it (`race`, stoppable mid-round) on one thread pinned to each logical processor but the core the card's thread is pinned to (the fastest kind's last, its SMT sibling left alone: cpu.rs), till the card's done its rounds, and the window charts them in WangMarks; what the processor traced is dropped. Watched on another maker's card, its rounds or 30 s, whichever's first (at least the processor's rounds), and the window says so, loud. If it can't, or fails, the daemon traces on the processor (and on it till it starts again) |
| `pms-novideo` | `pms-novideo.exe`, NOVIDEO's tracer: given Lena's TIFF on stdin, it hands back on stdout how far it's got and each row as it's done (the window shows the room filling in), then the traced room, its photograph (P&D's RAY SEX ON, `money/raysex.rs`) and Lena as its walls show her (so that the daemon never reads the TIFF). It traces in rounds (pms-livinginabox's `ROUNDS`), each a look more at every texel and paths more through every pixel: the first four make the quality wanted, the same to the byte as `cargo xtask room`'s; with `--watched` (NOVIDEO's window is up) it works on every thread, at full speed rather than in efficiency mode (pms-spawn's `power::FULL_SPEED`), and goes on a round at a time for 30 s at least. Sandboxed (LPAC, win32k off, no network), since the TIFF is from the internet. The daemon's `novideo.rs` asks (pms-gui's NOVIDEO window), downloads her when the user says yes, checks her SHA-256, keeps her and what's traced in `%LOCALAPPDATA%\PimpMyShell\novideo` (with PNGs of it to look at, made again if they're deleted; any of what's traced gone or cut short, it's traced again from her as the daemon starts), and hands the room to the TVs (`iss/earth.rs`'s `set_room`) and the photograph and Lena to P&D |
| `pms-pimpbox` | its own workspace, GPL: `pms-pimpbox.exe`, the console (its window, its boot animation in `boot`, MIT); `pms-poom.exe` (`poom`), the game, on `room` (`engine`), with no window and nothing of user32 or gdi32, so that sandboxed it starts with win32k off, and `pms-poom --check`, which plays a speed demo unseen and says when it left its level (the daemon's demos.rs keeps only those that leave at the archive's time, and hands the console a few for the title loop, `-demos`); and `poom`'s library, what the console says to any game (pictures in shared memory one way, each saying its size, the window's keys and mouse down a pipe the other; all of it, for whoever writes a game's side, in `pms-pimpbox/LINK.md`). The console's `games.rs` says how each game it plays is started and seen: POOM, and ROCK (`pms-rock.exe`, Cro-Mag Rally's port with the PIMPBOX's changes, in C, under CC BY-NC-SA 4.0), which speaks the same link and draws with OpenGL. The daemon's `cartridges.rs` says which is in the console, and `rock.rs` fetches ROCK's data. Each game says what happens in a game somebody's playing (`pms-poom: event ...`, POOM's `events.rs`; ROCK's patch 0007), the console passes it on, and the daemon's `achievements.rs` counts it, keeps what's unlocked in `vidya\pimpbox\achievements.toml`, and has the console say each over its picture (`notify.rs`) and the taskbar show a card |
| `pms-spawn` | starts every helper: a job that dies with the daemon, only the handles it's handed, an environment made for it (see What a helper starts with), mitigations, and its AppContainer if it has one |
| `pms-ui` | widgets the settings and the art tool share (the knobs) |
| `pms-release` | `pms-release.exe`, the release key's tool (keygen, and signing a release's manifest): pms's `signing.rs` and `version.rs` and the crypto crates, nothing else, so that the release workflow's job that holds the key builds only it |
| `pms-art` | renders the icons and the installer's pictures from `art\` |
| `pms-res` | puts the icon and version info into the exes |
| `pms-recon` | step zero: dumps the HWND tree of every taskbar, to see what hosts what (system XAML vs. WinUI 3) |
| `pms-pgo` | what PGO's training runs beside PimpMyShell (`pgo_poke`, which presses remotes, fetches a game and plays; `hold_mic`): never shipped. Not pms's examples, which would have pms built with what its tests switch on, so that what they record would fit none of what ships |
| `xtask` | the build tasks |

## Getting in: `InitializeXamlDiagnosticsEx`

`Windows.UI.Xaml.dll` exports `InitializeXamlDiagnosticsEx(endpoint, pid, dll, tapDll, tapClsid, initData)`. It's the
XAML Diagnostics entry point: given a process id and a DLL, XAML in *that* process loads the DLL, creates a COM object
from it by CLSID, and hands it an `IXamlDiagnostics` site. That DLL is a TAP ("Tool/Test Attach Point").

`pms inject` (and the daemon) does this:

1. Finds explorer's pid from `Shell_TrayWnd`, but only once it has its
   `Windows.UI.Composition.DesktopWindowContentBridge` child, i.e. the XAML island exists.
2. Asks any TAP already there to `detach`. One from 0.1.7 or before answers to the older name `\\.\pipe\pms-tap`, so
   that's tried as well.
3. Puts `pms_tap.dll` at `%LOCALAPPDATA%\PimpMyShell\tap\pms_tap-<timestamp>.dll`: a hard link, a second name with nothing
   written, or a copy where that won't do (`place_tap`: Explorer has that very file loaded already, it has other names, or it's on
   another drive). Explorer keeps every one it loaded locked until it exits, so each injection gets a fresh name. Old copies get swept up when they're no longer loaded.
4. Calls `InitializeXamlDiagnosticsEx` with that copy and the TAP's CLSID, trying endpoint names
   `VisualDiagConnection1..100` until one isn't taken.
5. Waits for the new TAP to open its pipe and answer `ping`.

## Inside: the TAP

The TAP is a plain COM object implementing `IObjectWithSite` and `IVisualTreeServiceCallback2`, exported through
`DllGetClassObject` (`pms-tap/dll`). The XAML Diagnostics interfaces (`xamlom.h`) aren't in windows-rs, so they're hand-written in
`pms-tap/src/xamlom.rs`, vtable order and all.

- **`SetSite`** receives the site and casts it to `IVisualTreeService3` and `IXamlDiagnostics`.
- **`AdviseVisualTreeChange`** replays the whole existing tree through `OnVisualTreeChange` and then reports every
  add and remove. It must be called from another thread: called from `SetSite` (on the UI thread) it deadlocks.
- The TAP keeps a **mirror** of the tree: handle, type, name, parent, child index. Commands find elements in it by
  name or type (`BackgroundFill`, `TaskListButton:2`), and it's dumped to `tree.txt` when it changes.
- **`GetDispatcher`** gives the island's `CoreDispatcher`. Anything touching XAML is posted to the UI thread with
  `RunAsync`, waited on for at most 5 seconds, and wrapped in `catch_unwind`: a Rust panic unwinding into XAML would
  take explorer with it.
- `DllCanUnloadNow` always says no. The TAP leaves threads running, so COM must never unload it. A detached TAP calls
  `UnadviseVisualTreeChange` and goes inert.

The diagnostics API can also read the property chain (`GetPropertyValuesChain`), create objects from strings
(`CreateInstance`), and `SetProperty` / `ClearProperty` / `AddChild` / `RemoveChild`. For real drawing, the TAP gets
the live object behind a handle (`GetIInspectableFromHandle`) and uses the generated `pms-xaml` bindings like any XAML
app would.

## The layer cake

On the builds PimpMyShell was made on, the taskbar's background looks like this:

```
TaskbarFrame
└─ RootGrid
   └─ BackgroundControl
      └─ Grid
         ├─ BackgroundFill        Rectangle, Fill = the stock AcrylicBrush (blur, tint and noise in one effect)
         └─ BackgroundStroke
   (the buttons live in a later sibling, so anything in this Grid sits under them)
```

The TAP inserts its own elements into that Grid, right after `BackgroundFill`, always in this order:

```
BackgroundFill, [Backdrop host], [Alert host], [Stage canvas], [Grain host], BackgroundStroke, ...
```

- **Backdrop.** The stock `AcrylicBrush` bakes blur, tint and grain into one effect, so nothing can go in between.
  With `[backdrop]` on, the TAP parks the stock brush (keeping a strong reference, to put it back later), sets
  `BackgroundFill.Fill` to a transparent brush, and hands its own composition tree to an empty Grid with
  `ElementCompositionPreview.SetElementChildVisual`:
  - a `SpriteVisual` with a `HostBackdropBrush` (DWM's already-blurred desktop),
  - a tint `SpriteVisual`,
  - a "layer" `SpriteVisual` for washes and pulses,
  - a container that paints the free gaps between buttons (it follows layout changes),
  - and, in the Grain slot further up, tiles of noise: a 512x128 grayscale PNG generated at startup, loaded through
    `LoadedImageSurface`. The grain knob is that visual's opacity.

  DWM only feeds a host backdrop to windows that opted in, and only takes the opt-in from the process that owns the
  window. So the TAP itself sets `DWMWA_USE_HOSTBACKDROPBRUSH` on explorer's `Shell_TrayWnd` and
  `Shell_SecondaryTrayWnd` windows.
- **Alert slot.** The hot-mic alert: a `ShapeVisual` with a breathing rounded-rect wash and sonar-ring ellipses. The
  toast ripple and the button glows sit here too.
- **Stage.** A hit-test-invisible `Canvas` holding the meter strip. Above the blur and the alert, below the grain, so
  meters get grained like the rest of the taskbar.

Because the pointer never reaches the stage, meter tooltips use transparent hover zones placed in the top-level Grid
(the one holding `TaskbarFrame` and `SystemTrayFrame`), and a windowed `Popup` that can stand above the taskbar.
Toast cards go in that Grid too, over the tray (the cards behind the front one peek out at its left). The tray fades
away while they show.

Where things fit comes from **layout tracking**: on every `LayoutUpdated` the TAP measures the children of
`TaskbarFrameRepeater` and `SystemTrayFrameGrid` and works out the free stretches. The meter strip fits itself into
the space beside the tray. When it runs short, it squeezes spacing, then graphics, then text width, then hides meters
from the end of the list.

**Glows.** The Start button (`LaunchListButton`) is a `ToggleButton`: the TAP listens to its `IsPointerOver`,
`IsPressed` and `IsChecked` (Start menu open) with `RegisterPropertyChangedCallback`. App buttons (`TaskListButton`)
take pointer events instead. Each app's color comes from rendering its icon with `RenderTargetBitmap` and picking the
most prominent hue.

**Frame pacing.** The compositor runs keyframe animations at the display's rate and has no setting for a slower one.
So `pace <fps>` samples a long-running animation into held steps, and nothing on screen changes between them.

## The pipe

The TAP serves `\\.\pipe\pms-tap-N`, where N is the sign-in session's number. Pipes' names are the whole PC's, and
everyone signed in has an Explorer of their own, so each gets a pipe of their own.

- one instance, made once and kept for as long as the TAP serves (`FILE_FLAG_FIRST_PIPE_INSTANCE`): a stale TAP can't
  share it, and nothing else can take the name while a TAP has it. Remote clients are rejected,
- a DACL of SYSTEM and the owner only, so nobody else can give the TAP commands,
- each request and each response a frame: a little-endian `u32` length, then UTF-8 text,
- a request is a command line: `status`, `reset`, `backdrop tint #7F060606`, `meters push ...`, `toast show ...`.
  `batch "<cmd>" "<cmd>" ...` runs several in one UI-thread job, one layout pass.

The other end is as careful, because a pipe's name belongs to whoever makes it first, and what goes down this one is
your notifications' text. Before it sends a word, the daemon (and `pms`) checks that the pipe is Explorer's:

- its owner is you,
- it has no low-integrity label. Windows puts one on whatever a sandboxed, low-integrity process makes, and won't let
  such a process claim better,
- the process serving it is the one the taskbar's in.

It connects with `SECURITY_IDENTIFICATION` too, so that whatever answers can't act as you. A pipe that fails the check
gets nothing sent to it, and nothing it says is acted on. The daemon says so in its log and leaves the taskbar alone,
and if the pipe's still there ten seconds later it stops and tells you, as it does for an Explorer that keeps crashing.

Up to 0.1.7 the name was `pms-tap`, the same for everyone. From 0.1.8, injecting tells a TAP under that name to leave
as well, which is how an update takes over from the TAP that's there. It doesn't work the other way: a 0.1.7 daemon
can't see a TAP from 0.1.8, and brings its own. Stop PimpMyShell before going back to 0.1.7, which the installer does
for you, and the newer TAP has taken its meters away by then. If its daemon was ended from Task Manager instead, both
TAPs draw until Explorer restarts.

The daemon opens a fresh connection per request, so nothing hogs the single instance. `pms` with no arguments is a
REPL against the same pipe, and `pms help` lists the commands, including raw tree surgery like
`pms props BackgroundFill/Fill` and `pms set <elem> <Prop> <value>`.

## The daemon's loop

`pmsd.exe` holds a single-instance mutex and sleeps in `WaitForMultipleObjects` on a stop event, the mic watcher's
registry event and the tray's event, waking for whichever is due: meter intervals, mic levels, toast polls. Once a
second it reconciles:

1. **`status`.** The TAP answers `tap=<copy id> build=<hash> taskbar=<BackgroundFill handle> backdrop=.. alert=..
   meters=N toast=..`. The UI-thread hop doubles as a liveness check.
   - No pipe at all (first run, explorer restarted): **inject**, once the taskbar's island exists, at most every
     5 seconds.
   - A pipe that isn't Explorer's (see The pipe): nothing's sent to it. Ten seconds of that, and the daemon stops and
     says so.
   - Three failed exchanges with a TAP that's there: replace it.
   - A TAP of another build (`build` is a hash of the TAP DLL's bytes; the daemon hashes the `pms_tap.dll` beside it):
     **swap ours in**. After an update explorer still has the TAP it loaded before, which may not speak the new
     daemon's protocol, so toasts would fail while their native banners are off. Swapping doesn't count against
     the hook, and every update takes effect without restarting explorer. If two swaps in a row don't take, that TAP
     keeps the rest of the config but not the toasts: native banners stay on until explorer restarts.
   - A TAP copy or taskbar tree it hasn't configured, or one that drifted from the config (someone ran `reset`):
     **`reset`**, then apply the whole config again.
2. **Config hot reload.** When `pms.toml`'s modified time changes, it's loaded and validated. Only the sections that
   changed are re-sent, in one batch, so saving from the settings doesn't flash the taskbar back to stock. A broken
   file keeps the previous config, and a notice (`notices.rs`) says what's wrong. One broken at the start doesn't stop
   the daemon: it starts with a stock taskbar, until a save that loads.
3. **Theme and power.** It follows `SystemUsesLightTheme` (with `theme = "auto"`) and switches between the dark and
   light looks. On battery (`GetSystemPowerStatus`) it lowers the animation cap.
4. Then the hot mic, toasts and meters (below).

Exit, `pms daemon stop`, or Ctrl+C sends `reset` (stock taskbar) and restores the banners. The TAP stays loaded,
inert, until the next daemon.

One loop does all of that, so nothing on it may wait without an end. What asks Windows' notification service has a thread of
its own (`toasts::Listening`): the loop asks it and looks back, and an answer that's 20 s late gives the banners back to Windows until
it comes. For what nobody thought of, there's the loop's watcher (see When the daemon itself dies).

## Where the meter numbers come from

- **PDH.** Counters are added with `PdhAddEnglishCounterW`, so configs use English paths whatever the display
  language. Wildcard instances (`\Network Interface(*)\Bytes Received/sec`) are aggregated with `sum`, `max`, `min`,
  `avg`, or `engine` (per-engine sum, then the busiest engine, the way Task Manager computes GPU %), skipping `_Total`.
  Meters that share an interval share a PDH query, collected only when that interval comes round. `typeperf -q`
  lists the paths.
- **Expressions.** A tiny parser: `+ - * /`, parentheses, `min`, `max`, `abs`, over counter names and builtins
  (`ram_total`, `vram_total`, `swap_total`, `swap_used`, `cpu_count`).
- **CPU threads.** Per-CPU busy time from `QueryIdleProcessorCycleTimeEx` against the TSC. The user/privileged time
  counters only move in whole timer ticks, so they just decide the user/kernel split. Grouping comes from the CPU topology
  Windows reports.
- **GPUs.** DXGI enumerates the adapters (software ones like WARP left out unless asked). `per_gpu = true` turns one
  meter into a pie per adapter with at least `min_memory_mb` (1024) of dedicated memory, reading `\GPU Adapter Memory(luid_..._phys_*)\Dedicated Usage`
  against the adapter's size. The maker comes from the adapter's name. An engine counts as working from 0.5% (the
  desktop keeps some at a trace); with `engines_fall_off`, idle engines leave one by one, not only whole GPUs.
- **Disks and network interfaces.** `\PhysicalDisk(*)` and `\Network Interface(*)` per instance. A disk's instance
  is its number and drive letters (`0 C: D:`); the one holding the Windows folder is the system disk. Its model and
  bus come from `IOCTL_STORAGE_QUERY_PROPERTY` (no access to the disk itself needed). An interface's instance is
  its adapter's description with `(` `)` `#` `/` `\` respelled, matched against `GetAdaptersAddresses` for its name,
  kind, link speed and addresses. The internet one is where `GetBestInterfaceEx` routes 1.1.1.1 (IPv6: Cloudflare's
  2606:4700:4700::1111), which asks the routing table and sends nothing. That one and the system disk always show,
  first. The rest show while busy (2 KB/s or more), busiest first, and leave `hold_seconds` after going idle. The
  order is worked out again only when one comes or goes, so bars don't swap under the pointer.
- **Tooltips.** A hover zone covers each meter at the taskbar's full height and reaches into the spacing around it.
  GPU and device meters get one per GPU or device. The daemon writes those tooltips: a GPU's name, power state and
  busy engines; a disk's role, rates, model and free space; an interface's role, rates, adapter, link speed and
  addresses.
- **Top programs, above meter tooltips** (`pms/src/tops.rs`, `pms-tap/src/tooltip.rs`). Once the pointer has rested on a built-in meter for
  400 ms, the TAP stores what it's on (meter, bar, GPU or device, and a number for the look) and sets
  `Local\PimpMyShellLooking`, an event the daemon made (one that was there before it is someone else's, and isn't listened
  to; the TAP's `status` carries the look's number too, so a lost event costs a second). The daemon asks `looking`, which
  the pipe's thread answers with no hop to the taskbar's, and looks: at once, half a second later (rates take two looks),
  then with the hovered meter's own push about once a second. A look is the system's process list (`procs.rs`, no process
  opened) and only what the part needs besides: each processor's interrupts and deferred calls
  (`NtQuerySystemInformationEx`, per processor group); each process's network bytes from `ProcessEnergyValues`, for those
  this user may open; a `GPU Process Memory` query opened, read once and closed; the GPU meter's own engine counters, kept
  by process only while someone looks. It goes back as `meters tops <n> ...`, two boxes of text (a heading, rows, and a dim
  note, which only the processor's box has), which the TAP shows above the tooltip only if the number is still its look's. The boxes are in the tooltip's own
  popup, a StackPanel of the three made once with it: nothing is built for a look, a box that isn't wanted is collapsed,
  and on a taskbar at the screen's top the stack is the other way up. When the tooltip closes the TAP says so, and the
  daemon drops every look it has, and the per-process engine counts. Between looks nothing of it runs: one more handle in
  the daemon's wait, and a number in the TAP. None of what's listed goes in a log.
- **NVML.** If NVIDIA's driver is installed, `nvml.dll` is loaded at runtime for each GPU's performance state. No
  NVIDIA, no NVML, no problem.

## What the settings count

The General page lists PimpMyShell's processes, the Explorer the taskbar is in and the Desktop Window Manager, with what
each uses. It all comes from one call a look, every two seconds while that page shows: the list Windows keeps of every
process and thread (`pms/src/procs.rs`, `Look`), which needs no handle to anything, so it covers `dwm.exe` too. A process
is opened only to see where its program is, which is how a child is told to be PimpMyShell's.

Explorer's row says what of PimpMyShell's is in it. In use: a daemon runs and a TAP serves its pipe, which is asked of the
pipes' folder (`FindFirstFileW` on the pipe's name, `pms::tap_serving`), so nothing connects to the pipe the daemon uses. How
many TAPs Explorer has loaded (`system::taps_in`): the modules of a Toolhelp snapshot of it whose files are just what `inject`
places, `pms_tap-<milliseconds>.dll` in the data folder's `tap` (or the data folder itself, where they went before), with
their images' sizes. That walk is some 6 ms for Explorer's 340 or so modules, so it's done on a thread of its own at each look
and shown at the next. One copy in use is "diddled by PMS TAP"; more than one says how many, and its tooltip why they're
there and that restarting Explorer clears them; none in use says so, idle copies and all.

A switch on that page, *Count what each process asks of Windows*, adds a second table while it's on
(`pms/src/activity.rs`): for each process, a second, how often its threads are woken, its time in the kernel, its I/O
operations, the jobs it queues to the graphics card's scheduler and the frames it presents; for Explorer's taskbar thread,
its wake-ups and its cycles; and for the whole PC, the frames put on the display and the processors' interrupts and
deferred calls. These are what tracing the player counted, from what can be read without an administrator: the same list,
`D3DKMTQueryStatistics` (a process's queue packets by kind, of which the "software" kind is its presents; a display's
frames), `QueryThreadCycleTime`, and each processor's interrupt counts. A rate is the change over the last five looks; a
figure Windows won't give is a dash, never a nought.

The switch isn't a setting: it's off whenever the settings open, and the settings app does all of the asking itself.
Nothing in the daemon, the TAP or a helper counts anything for it, so off costs nothing, and on costs the settings about
a third of a millisecond a look. `D3DKMTQueryStatistics` is documented as reserved for system use: it's looked up by name
at run time, and an answer is believed only if the call succeeded, wrote nothing past its structure and left the
question as asked. The whole graphics card's own totals aren't asked for (that query has the driver report its clocks),
so the Desktop Window Manager's GPU jobs, which can't be asked of it, aren't shown.

Under the switch, while it's on, a second one holds the settings' own moving background (dollars.rs) still while counting:
the settings are one of the processes counted, and the background is most of what they ask of the graphics card. It's on
whenever the settings open, and not kept either. Switched on, the window asks the drawing thread to hold and waits until it
says it is: its last frame presented and through the graphics card (an event query), and nothing more drawn but on a resize.
Only then does counting begin, and its first look comes 0.8 s later, after the burst of frames the switch's own animation
makes. Let go, the background moves on from where it stopped, its clock having left out the time it was held. Held, the
settings' row reads about 3 GPU jobs and 0.4 frames a second; moving, about 360 and 70. The egui window has no background.

On a PC with both performance and efficiency cores, the CPU column of both tables is two, *P cores* and *E cores*
(`pms/src/cores.rs`). Which cores are which is each core's efficiency class, from `GetLogicalProcessorInformationEx`:
class 0 is an E core, any other a P core. What a process had on each is `NtQueryInformationProcess(ProcessEnergyValues)`:
Windows' own count of every thread's cycles by the class of the processor it ran on, which the settings ask of each
process they can open (not `dwm.exe`, whose figure stays one, across both columns) and use only as a proportion, so the
two always come to the one figure there was. That count is undocumented, and how it's kept was read in the kernel's code.
So a PC that has them has to show it first: the settings keep a thread of their own to an
E core and then to a P core, a few milliseconds each, and each has to turn up in its own column. Until it has there's one
column, and for good if it doesn't, with a line under the table saying so. On any other PC nothing's asked and nothing
changes. `PMS_HYBRID` tries the two columns on such a PC, with what each process had while in efficiency mode standing in
for the E cores, and the table says that it's a try-out for as long as it's set.

## What's playing

Channel 1, pH1 (`ph1/`), has a video to whatever the PC plays. Three things come together in it:

- **What's on** is Windows' to say (its media sessions, what the volume keys' flyout shows): `playing.rs` asks, in the daemon, on a thread of
  its own while there's a TV on the taskbar, looking again whenever Windows says something changed. The song goes to the studio (`song`) as
  it changes, and nowhere else: no log line says it. The remote's deck keys (`pms_screen::Deck`, asked for as channels) come back the
  same way (`deck`), and go to the player whose song it is.
- **What's heard** comes from `pms-ears.exe` (`pms-ears`): WASAPI's loopback of the default output, twenty bands, kicks, snares and the beat,
  its tempo and where it falls next, so that a picture can be on it rather than after it. It writes them on a board (`Board`, a page of shared
  memory the daemon makes and hands to it and to the studio), and the sound itself is gone as it's counted. It's an LPAC with
  `lpacCom` and `lpacMedia`, without which there's no sound to be had there, and no `microphone`. It's started when the studio says a set's
  drawing a video (`ph1`), and ended 20 s after none is. Nobody listening, the videos go by the clock, two beats a second.
- **The running order** (`programme.rs`) is worked out once, as the song goes on, and kept while it's on (`Desk`): the sets and the pop-out each
  ask it (`Desk::brief`), so they show the same. A song has one design house from its first picture to its last, a video every 24 seconds, one of the
  house's idents or a show where one video gives way to the next, and credits at both ends. Its second video is its own place, by how it
  sounds and what time it is. What varies goes by the song's number and how many times it's been on, never by chance alone.
- **The videos** are three that are drawn (`video.rs`) and fourteen that are places in three dimensions, with mice in them (`place.rs`, a file each).
  `live.rs` films those: solid.rs's faces, lamps, beams and shadows, by a camera that can be anywhere, on the graphics card where there is one.
  How the mice dance is `moves.rs`'s, by name and by the beat; a crowd's each have a size, a fur and a lateness of their own. Once H$N has
  sold the Tour Shirts, `merch.rs` prints them: who's playing on the front, and on the back whoever has been on since PimpMyShell started, and when.
- **The houses** (`house.rs`, `houses/`) are fourteen, a file each, and make everything on the channel that isn't a video: four idents, what's done to
  the videos, the credits, the facts (`facts.rs`), the mark in the corner, and what's up while the song's paused. Each file keeps its own colors, letters
  and way of moving, and says at its top what it keeps to: nothing of one's is another's. An ident says when it covers the picture (`Span::covers`,
  which a test holds it to), and the cut's under it: no video's drawn meanwhile.
- **The safe area.** In the pop-out, whatever's to be read keeps inside title safe, and whatever else matters inside action safe
  (`feed/safe.rs`), as on television; only what's joined to the picture's edge, or is on its way in or out, goes past. A test draws every house's
  words twice, with other letters, and finds them by what differs. A set's picture is seen whole, and uses all of it.
- **The shows** (`show.rs`, `shows/`) are on in an ident's place now and then: the song's weather, its halftime, its headlines. Every figure in one
  is true, and where it hasn't got its figures (`Show::can`) it isn't on.
- `room.rs` puts a picture together, for a set or for the pop-out: the video, the house's hand on it, the mark, the credits and a fact, and the ident
  or the show over all of that. The pop-out's is drawn on every tick of the card's clock, or every other where they average too much
  (`Feeder::moves_on`). A fact is put clear of the faces there were as it came up (`words.rs`), and stays there while the figure in it changes.
- **Its card** beside the remote (`pms-tap`'s `ph1.rs`) says what's behind the picture: whose look it is, which video or show and when the next cut
  is, the tempo, the kicks and snares, how acid it is and how far the song's got. The words are `ph1/card.rs`'s, made in the studio twice a second,
  as often as a remote looks, from the same running order and board as the picture.

Smart-o-Matic only lands there while something's playing. With nothing on, there are fourteen boards, nine seconds each (`boards/`, and
`slates.rs`): the pop-out's move, and a set's draws itself up and rests. The first after a song has stopped says that it's over.

The mice (`mice/`) are P&D's musical's too: one built for a pose at a level of detail (`cast.rs`, and `face.rs` for one whose face fills the
picture), their arms' poses by name (`paws.rs`), a printed shirt (`print.rs`), what a place sews for its own (a coat, a hood, what's in a paw: `worn.rs`), and which of a crowd a camera sees (`seen.rs`), each built as finely
as it's big and kept while it stays as it was. A back row is a few faces each: a crowd of hundreds is a few milliseconds.

## Making way for other programs

The TVs and Twaterama are only there to be looked at, so they give the PC up to whatever somebody's doing. `pressure.rs` keeps a thread that looks
every five seconds, and `others.rs` works out how far they're to give way (`Way`):

- **Clear.** Nobody else needs it: everything's as good as the settings have it.
- **Behind.** The program in front keeps at least a fifth of the graphics card's 3D engine at work with somebody at it, or other programs are at 40% of
  the processors: they go first. The players, the studio and Twaterama are put below normal, on the processors (`SetPriorityClass`) and on the card
  (`D3DKMTSetProcessSchedulingPriorityClass`), by the daemon, from outside: a sandboxed program can't be told to do it to itself
  (`efficiency.rs`). Nothing they show is any different.
- **Small.** The program in front has little to spare besides (the card or the processors are nearly full), or a card's memory is at 69%. Streams
  come at 160p and 15 frames a second, 360p and 30 where they're seen big; muted ones that nobody can see stop; the channels that go at 60 go at 30.
  All of them then fit what the card decodes with, which a game doesn't use, so the player moves back there what the processor was decoding
  (`share.rs`).

It takes two looks to make way and twenty seconds of less being wanted to take it back, but Twaterama or the Media Pimper's window coming to the
front takes it back at once: that's what somebody's looking at then. Streams stop only when memory's nearly gone (90% of RAM, 92% of a card's). The
log says how far it's gone and for what kind of reason, never for which program.

## Moving graphics

pH1 and the shopping channel are drawn with `feed/motion/`, on the processor, in units of a 480th of the picture's height, so a set's and the
pop-out's come of the same code. A `Stage` is a picture being made: shapes filled with a color or a gradient (`ink.rs`, each edge as much as it
covers), blurred as they move (`Stage::moving`, a few of the shutter's moments added up), stood in space and seen from a camera (`Eye`,
`Card`), light laid over it at a quarter of its size (`glow.rs`), words as shapes, from the PC's own typefaces (`letters.rs`, `fonts::outline`; what's
read from the right is put in the order it's drawn in there, Arabic's letters joined), letters raised out of metal or candy (`relief.rs`), pictures turned about (`sheet.rs`), and how a thing gets from here to there (`ease.rs`). Rows are filled
four pixels at a time: a picture's a few milliseconds.

## The cable guy

While the internet's out, every set that isn't showing the console's picture goes to snow and a van pulls up on it (`tv/cable_guy.rs`), and its
feed is his work order. Whether it's out is Windows' to say (`GetNetworkConnectivityHint`, each second, in the daemon: `outage.rs`'s
`Watch`), so nothing's sent to anybody to find out; and it isn't believed over a fetch of ours that got an answer since (`got_through`),
as a firewall that blocks Windows' own test has it say there's none for good. Eight seconds make an outage, 40 where the PC's just
woken. What's wrong is looked for from the PC out, on a thread: the cable or the Wi-Fi, a page to sign in on, an address, the router, a
DNS server in the house, and else it's their end. The router's asked by ARP (`ResolveIpNetEntry2`), which goes no further than the
house, so it's no `Use` with a way out of its own: the Network page has it by itself, after the uses (`net::HOUSE`). The studio's told
of an outage by the daemon (`outage`), each time something about it changes. A press or a click sends him away from a set until the
next one. `pms cable-guy` pretends one for 40 seconds, with something else wrong each time.

## Captain Midnight breaks in

When something on the PC needs seeing to, he takes over every set for 14 seconds, as he did HBO's feed in 1986: the picture tears, his bars
come up, then his message, in the same form (`trouble.rs`; `tv.rs`'s `break_in`; the card's in his own letters, `tv/feed.rs`). The daemon
looks every five seconds (`Watch`), for less than half a millisecond: how much room the PC's own disks have (once a minute, and never a share or
a card reader, which could take a while to say), how much of the memory's taken, the battery, and which windows Windows says don't answer
(`IsHungAppWindow`; not the `Ghost` it puts up in place of one, which is another program's). Each trouble brings him once, and again only
once it's been over in between (`Told`); two minutes apart at least; and only while somebody's there to see him, with no game in front and
the taskbar in sight, so that a trouble waits for them. The studio's told (`trouble`) what it's about, a program's name included, which
goes nowhere else: the log says only which kind it was. He never covers the console's picture. A press or a click cuts him off. `pms
midnight` brings him about something made up, another each time.

## The crab gets out

Every two and a half to five hours (`pms crab`: now), channel 3's crab goes to the picture's bottom corner, climbs out of the TV and walks
along the taskbar to the meter that's busiest; a sign's up on the channel till he's back. Three programs have a part in it, and they
keep time by the wall clock:

- **The daemon** (`crab.rs`'s `Watch`) says when, and out of which set: one that's on the channel, or after ten minutes' wait one in
  Smart-o-Matic, which goes there for him. Only while somebody's there to see it, with no game in front, and neither the cable guy nor
  Captain Midnight on the TVs. It has the taskbar let him out, tells the studio (`crab`: which walk, which set, which side, since when),
  and asks after him every second until he's on his way home, when it tells the studio when he's back.
- **The sets** (`tv.rs`'s `bounce`) take him to the corner, his color turning to the red he is outside, and from it back to where the clock
  would have had him (`Outing::there`). It's the same on every set and in the pop-out, as the channel is one broadcast.
- **The taskbar** (`pms-tap`'s `crab.rs`) has the walk to itself: each leg of it is worked out beforehand and handed to Windows'
  compositor as keyframes, so nothing of ours runs in Explorer while he walks. How busy a meter is is what it shows (`meters::load`):
  he hops on one that's over 70%, falls asleep on one that's under 8%. He goes along with the meter he's on when the others make it
  move, runs home if the pointer comes onto it, and is put away when a notification takes the meters' place.

His picture, seventeen poses side by side, is drawn by `pms-art` from the logo's own shapes (`crab-walk.png`).

## The microwave

The first widget that isn't in the settings: it comes and goes by a click, so there's nothing in `pms.toml` to say it's there. Its slot
is on the strip all along, last, and hidden (`microwave::among`, as Twatch TV's own extra sets are); out, it's shown (`meters presence`),
which costs the taskbar no rebuilt strip. The tray's menu, the settings' Widgets page and `pms microwave` put it out.

- **What it does** (`microwave/oven.rs`) is a state and the keys that change it, handed the time: a timer's kept as when it ends, by the
  wall clock, in `microwave.txt` beside the settings, written at each change. So it goes on through a restart, and one that ran out while
  the PC was off says so when it's back.
- **Its picture** (`microwave/look.rs`) is drawn in the daemon, into a shared screen like a TV's. What's on the plate is a scene of
  distances, each ray walked to where it meets something, which is dear: a turn of the plate is 120 pictures, each kept as it's first drawn,
  and a copy from then on. It draws twelve times a second while the plate turns, otherwise only when something on it changes, and never with the
  display off.
- **Its card** (`pms-tap`'s `oven.rs`) is opened and closed as a TV's remote is, and its keys go the way a remote's do: each is a channel
  no TV has (`OvenKey::tune`), asked for through the shared screen.

## P&D's hostile takeovers

`money/deals.rs` keeps the news: once a minute, while a TV's on the taskbar and somebody's there (no game, nothing covering it), the daemon adds
up what each program holds in private bytes, from the one look at every process that the meters' tooltips use (`procs::Look`), by its name;
PimpMyShell's own processes are one company, and Windows' services aren't in it. A look is held against one from up to six minutes before: 64 MB
or more either way is a deal, as is a program that's come or gone with that much; three deals at most, filled up with who holds the most. The
studio's told them over its pipe (`deals`), and `Here` reads them where they are. No name is logged or written to disk.

`Episode` takes them with its market's snapshot, and a loop of the show keeps the ones it began with (`of_loop`), as the set's ticker and the Media
Pimper's go in step by their entries. `money/takeover.rs` draws them: a tombstone in the papers, its figure rolling up, its stamp red ink over the
print (`inked`, askew, drawn at the feed's size) or, on a set, the show's own stamp under the figure; with no news yet, QUIET PERIOD.

## The shopping channel

Channel 99, H$N (`shop/`), sells twenty-nine things (`Item`), 24 seconds each, by the wall clock, so that every set and the pop-out have the same one.

- **The counter** (`shop/shelf.rs`) is in the daemon, as it's the settings that change hands. The remote's BUY NOW and RETURN IT, which it has only while
  its TV shows the channel, are channels no TV has (`Till::tune`), as the microwave's keys are. A set on the channel says which thing was on when one's pressed (`till`; for 1.3 s after
  they change it's still the last one, which is what whoever pressed was looking at), and one that isn't goes there instead, buying nothing.
  What the setting was goes in `receipts.txt` beside the settings, for RETURN IT to put back; with no receipt it goes back to its default.
- **What's been bought** is told to the studio with each tick: a bit for each thing, and one for each that's no good just now (rings with
  the cards off). So something switched on in the settings says it's yours, too.
- **The stage** (`shop/stage.rs`) is a room that's kept, with a chrome wheel lying in it (`wheel.rs`) and the thing on that, drawn with solid.rs;
  what there is to read is kept too (`panels.rs`), and the wheel rolls by between one thing and the next. A setting has no looks of its own, so it comes in a box, as software did.
  In the pop-out it moves at 60 a second, or an even 30 while a PC can't draw it that fast (`feed/pace.rs`'s `Keeping`, pH1's too): the thing on
  the wheel is most of the work, so it's drawn as four pictures a quarter of a pixel apart, three of them by threads kept for it (`Kilns`).
- **The park's things** (`iss/skate/bought.rs`) are the same shapes on the wheel and in PTV's park, where they stand past the railing and
  behind the north wall: nobody skates there, and the game doesn't know of them (`who_goes_through_what_is_bought` counts). They're in the
  settings by name (`[iss] bought`), drawn with what moves, each lit as the park is where it stands, and cast shadows as the skaters do. When
  one's just been bought, channel 37 opens on it for four seconds. What's written on the safety sign is made of faces (`signs.rs`), and so
  the same on the graphics card as without it: how long it is since anybody fell, and the longest it's ever been, are the game's own.
- **What's only bought** (`[shop] bought`) each does something somewhere else: the host's chain and being sold himself (`shop/host.rs`), On
  Hold's number in the queue, a second RAM meter (`shelf::counted_twice`) and the slow cooker (`cooker.rs`, a widget of its own like the
  microwave) put in as the meters are made, The Before, which takes the color out of every channel but the console's as a set's
  picture's sent off (`shop/gray.rs`), hydraulics under the Media Pimper's window, and One Bug, a moth. The last two are Explorer's: the card's
  words say `hydraulics`, and the TAP has the compositor rock the window as it opens (`pimper.rs`; pinned, the window itself hops); and the daemon says `bug out`
  every minute or two (`shop/bug.rs`), for the TAP's `moth.rs` to fly it to the busiest meter, all worked out beforehand and handed over
  as keyframes, as the crab's walk is. Pointed at, it goes back in the TV. Its picture is `pms-art`'s (`one-bug.png`).
  The Tall Rat is one more mouse in pH1's places, always between the camera and the stage: within arm's reach of the camera, and as small as
  that takes (`ph1/tall.rs`). The Factory Film (`shop/film.rs`) goes
  over the pop-out's finished picture, whatever the channel, and comes off from the corner. The Meter Reader is the crab's walk again with a
  rat's pictures (`pms-tap/src/crab.rs`'s `Who`): in once a day by a TV, to each meter in turn, writing down what it says, which the TAP hands
  back (`crab read`) for the card he leaves; with nobody there he goes by last time's (`shop/reader.rs`). His visits and what he wrote are
  on his receipt, and in no log. Tank Miles are worked out from when they were bought, at the station's speed; how many have been told of is on
  their receipt, so what's come to while PimpMyShell isn't running is told of when it is, once. Emergency Pie takes the pagefile's
  meter's `show_when` away. The Stuck Pixel is one pixel of the taskbar, a Border of the TAP's (`pms-tap/src/pixel.rs`).
- **A minute's Peace And Quiet** pauses PimpMyShell for a minute, five seconds after it's sold; it's sold out while a stream's heard, a microphone's
  on, the microwave's going or somebody's playing the console (not its demos, which are on by themselves), and paused by hand meanwhile, it stays paused.

## PTV's Earth

When the station goes over the place chosen for THC, and can be seen to, is worked out in `iss/passes.rs` from the last telemetry's position and velocity:
stepped round the Earth with its flattening (J2), for passes over 10° up with the place in the dark and the station in the Sun, for the next 30 hours,
every ten minutes; within seconds of the published times for a day ahead. THC's `Pane::Over` and its crawl show the next one, with
the sky the forecast has for that hour; the studio tells the daemon two minutes before one that isn't clouded out, for a card
(`notices::iss_over`), and the skater's told as it comes up (`Ask::over`). The time of a pass says about where a house is, so
neither the logs nor any request has it (`Notice::unlogged`).

PTV's Earth (`iss/earth.rs`, `iss/gpu/earth.hlsl`) is the real one in every sky the channel has (`bumps::sky`): turned so the
point under the station is the middle of the face, north up, lit by where the Sun is, its cities lit at night and the Sun
glinting off its seas; no clouds, as a map of them would say weather that isn't there.

- **Where the station is** comes in the same looks as the tank's readings (its position and velocity, which the planets in its
  sky were already asked for: no other request, nothing new on the Network page), brought to one second, and is carried on ten
  seconds a step with the bulge at the Earth's equator in it: a 200th of a degree off NASA's published course after an hour, a
  sixth after two days, when a made-up station on a believable orbit takes over, as it does before anything's heard.
- **The map** is NASA's (Blue Marble's land and sea, a water mask for the shores, Black Marble's lights), made by
  `cargo xtask earth` from sources pinned by address, length and hash into four block-compressed cube maps in `assets/earth`
  (4.5 MB in pms.exe, about 0.7 MB of the installer). They're read a block at a time as they lie, never unpacked, and handed to
  the graphics card as the same bytes: one drawing by both, held to each other by the twin tests.
- **On a set**, an Earth under 24 pixels across is told in a set's few flat colors (sea, green, sand, ice, a town's glow), the
  map averaged over each pixel; from 24 to 40, some of each, so a zoom doesn't pop.
- **Ringworld** hangs over Illinois wherever Earth is: a ring as big as Halo's lore has them (10,000 km across, its band
  318 km wide), its axis the line up through Illinois, its middle 7,600 km over it, turning with the Earth. Seen in perspective
  and in front of or behind the globe as it is, its land inside, its grey hull outside, lit by the same Sun and dark in the
  Earth's shadow. Each look finds the nearest point of each half of it in a few steps and covers as much of the look as its band
  is wide there (a faint line at the least, where it's far thinner than a pixel); the graphics card does the same sums.
- **From the Moon** (`iss/moon.rs`), where the skate park is, 82° south on the near side: the Sun, the Moon and the stars are where they are
  that minute, and Earth is where it's seen from the park and not from the Moon's middle. So an eclipse of the Moon is one of the Sun
  there, to the minute (the next are on the 31st of December 2028 and in June and December 2029): the Sun's drawn as what Earth leaves of it
  (`skate/mod.rs`'s `crescent`), the light goes with it (every 20 seconds where it falls, every five minutes what's baked) and its lens flare too, all Earth's sunrises and sunsets are a red ring round it
  (`Drawing::globe_through`), and the picture's dark goes the color of that. The camera looks up at it for 16 seconds in every eight
  minutes, or four with the Sun all gone (`moon::watching`), and a lower third says when it begins for three hours before.
- **The school trip** (`iss/skate/trip.rs`): every nine minutes a class of eight on one rope comes along the park's sidewalk, stops at the
  railing to watch him for 18 seconds, arms up whenever he's high, and goes on; the last one stays, and has to run. It all goes by the
  clock, as the walkers do; a walker who'd meet them sits that lap out. The camera's behind them for nine seconds, and on the last one for ten.

## The Media Pimper in a window

The pin on the Media Pimper's card (the TAP's `pimper.rs`) has it stay, in a window of its own: a screen's key like the remote's
(`Button::PimperWindow`), which the set's thread takes and the daemon answers (`pms/src/pimper.rs`), with where the card was.

- **The window** is `pms-twaterama.exe --pimper` (its `pimper.rs`), a process for each set that has one, in Twaterama's sandbox. Its
  look is the card's, drawn again with GDI at the display's scale (`pimper/face.rs`), as the card's is Explorer's XAML; the picture's
  the set's surface, which the daemon hands it (`surfaces.rs`), over that, scaled by Windows' compositor: no code of ours runs for a
  frame of it.
- **The daemon** has a thread for each: what the set says for the card (`pimper` lines of its `info`) goes on to the window as it
  changes, what the window asks for goes to the set's screen, and only that (a channel there is, a signal there is), and the
  picture's asked for as the card asks for it. While there's a window the screen says so (`in_a_window`), and the card stays away.
- **Unseen, it costs nothing.** It says whether it wants the picture: not stopped or paused, put away, on another desktop, or with
  other windows over all of it, which it looks for twice a second (what's left of it, of what's on a display, once those above it
  are cut out). The last picture stays up meanwhile. The daemon adds the display's being off and the session's being locked. With
  a game in front, the set gives nobody its feed, and the window says so as for a set that's still coming on.
- **Where it was** is in `pimper.txt`, beside the settings, with whether it was open: it's back when PimpMyShell is, without taking the
  keyboard. Closed, or ended by itself, it isn't. It goes with its TV.

## The Media Pimper's signal

How a broadcast channel comes into the Media Pimper is a setting, `pimper_signal`, on the settings' TV page and in the card's
View menu (`feed/analog.rs`). The usual is `old_tuner`, composite behind an older tuner. `subtle` is the
signal there's always been (`feed/signal.rs`): brightness and color
sent apart and band-limited, the same raster for the same screen, byte for byte, as a test holds it to. The others are
composite NTSC (`feed/composite.rs`): the color put on the 3.58 MHz subcarrier and taken apart again, the way a viewer's
tuner card did it, with the dot crawl and rainbows that came with it.

- **The chain**, at four times the subcarrier (the rate the Bt878 sampled at), on the I and Q axes:
  - the box's encoder: today's scan converter, then I and Q low-passed to SMPTE 170M's masks and put on the subcarrier, its
    phase flipping each line and each frame;
  - the headend's modulator: a 4.2 MHz low-pass with the FCC's receiver-compensating delay pre-distortion;
  - the tuner: its sound trap and its IF's delay. `old_tuner` has an older tuner whose IF delay the pre-distortion doesn't
    take back, so the color lags;
  - the capture chip: its ADC, its decoder (the Bt878's notch, the Bt878's notch with its 2-line chroma comb, or an
    adaptive comb of the 2000s), its scaler to 720, and 4:2:2 YCrCb made RGB as a player made it.
- **The circuits are modeled, not blurred.** Each is its transfer function (poles and zeros, or a datasheet's plot, or a delay
  curve), made into a filter's taps by sampling it finely, so its phase is in the taps as much as its strength
  (`composite/circuits.rs`). The sources are in the code beside each.
- **Sixty a second, on the card's own clock.** While a card is up, the feeds' thread (`feed/thread.rs`) puts up a picture each
  60th of a second, whatever the channel's own rate, half a tick after the sets' own ticks (pms_screen's `tick`), so that a set
  moving at 60 has said its moment by then; a tick it's late for is dropped, and the moments keep their own timing. Each picture
  is a field's time, the capture's buffer woven as each field comes in: its two fields are in color frames a field apart, and
  over four pictures the subcarrier goes through NTSC's four-field sequence (`composite.rs`'s `parities`), by the clock's own
  count, never the wall clock. So on a still screen the dots crawl up a line a field, as they did on a set. Each line is decoded
  once in each color frame and put in the two of the four rasters that have it: a channel that holds still costs a copy and a
  present 60 times a second, and no decoding. A change sends only the rows that changed again, and decodes those and the rows
  the decoder reaches (a field's neighbors, two raster rows away, for the combs). The subtle signal and the component cable have
  nothing in them that changes with time: with nothing new, their raster stays as it is, and nothing is put up.
- **The origin on a thread of its own.** Each card that's up draws its channel's screens on a thread of its own (`feed/thread.rs`'s
  `Origin`), handing the feeds' thread only the rows that changed, up to three pictures ahead; each tick takes the newest that's
  finished and puts it up on time, so a picture slower than a tick never makes the output late. P&D, and THC's forecast, are
  drawn on the clock's own ticks, a 60th further each, up to two ahead, while their set keeps up: their moments had come 0, 1 or
  2 sixtieths apart as the set's frames fell (the ticker jumping 0, 6 or 12 pixels), and now come one apart.
- **Even on the screen** (`feed/pace.rs`). A picture goes up at a set point inside the compositor's frame (Windows'
  `DCompositionGetStatistics`), a whole number of the display's refreshes after the one before, and on a display at 60, 120, 180
  or 240 Hz with that many refreshes as its sync interval, never waiting while it holds the device. Measured at 60 fps on a
  fast display, the share of pictures on screen for exactly as many refreshes as the next went from 33% to 75% on P&D, 36% to 75% on THC and 51% to 80% on PTV;
  what's left is the compositor's own pickup. At 144 Hz pictures are shown 2, 3, 2, 3, 2 refreshes.
- **On the graphics card.** The chain is seven pixel-shader passes (`composite/composite.hlsl`, `composite/gpu.rs`) on the
  device the feed's surface is presented with (`pms-draw`'s `straight.rs`, `held`), never one of its own. They are compiled and kept as
  every renderer's on the graphics card are (`pms-draw`'s `Life`). Each of the four rasters stays a texture, decoded there with
  each field's own color frame, which the surface copies (`straight::Frame`): nothing is read back, and nothing waits on the
  graphics card.
- **On the processor.** With no device, a software one, while the shaders compile, or for a while after a failure, the
  processor's twin draws (`Composite`). Its filters sum many samples at once in the processor's vector registers, in the order
  the graphics card sums them, to the same bits. It is also the reference the graphics card's is held to, on WARP, in the tests.
- **The ladder** (`feed/analog.rs`'s `Ladder`). A picture that moves can take the processor's twin more than a core. So, only when the composite signal is on the processor *and* its own work (its signal and its present, not the
  channel's drawing) takes more than a quarter of a core over a second, it goes down a ladder: a screen of the channel taken in
  every 2, 4, 8, then 16 ticks (the fields still going round at 60 on what it made of the last), and at the very last the subtle
  signal, a screen every 4 ticks. Down as many steps at once as it's over twice over; up one step after three seconds in a row
  under a tenth of a core, and twice as long after a step up that didn't hold (up to 48 s), so it doesn't go back and forth.
  Each step is said in the log, once, with why. On the graphics card it's always at the top.
- **Only the twin that draws is kept** (`feed/analog.rs`): the processor's (~9 MB) goes once the graphics card's draws, and
  both go while the subtle signal is on (the graphics card's ~20 MB of its memory with it). Either is made again when it's
  wanted, from the latest screen, whole.
- **The View menu** (`pms-tap/src/pimper.rs`) is the card's one working menu, built once and kept, shown and hidden. Its words
  come from the set (`pimper\tview\t<on>\t<names>`). A pick goes back through the set's screen (`pms_screen`'s `ask_signal`) to
  the feeds' thread, which switches every feed at once, and to the daemon, which saves it to the settings it runs on. On the
  console's channel, which comes in on its component cable (`pimper\tinput\tcomponent`), none of it applies, and the menu's
  items are grayed out.

## Hot mic

The same source as Windows' own mic indicator: the capability consent store,
`HKCU\...\CapabilityAccessManager\ConsentStore\microphone`. Every app that ever used the mic has a key there (packaged
apps by family name, others under `NonPackaged` by path) with `LastUsedTimeStart` and `LastUsedTimeStop`. While an app
holds the mic, `LastUsedTimeStop` is 0. `RegNotifyChangeKeyValue` wakes the daemon on any change, so the warning
shows up at once.

App names come from the exe's `FileDescription` or the package's display name. While the mic is hot, the daemon reads
every active capture endpoint's `IAudioMeterInformation` peak about 15 times a second, plus the default endpoint's mute,
and feeds them to the alert. Apps that mute themselves (Discord, Teams) still read as live: Windows can't see that.

## Device names

The taskbar names devices the way Windows does inside. A network interface goes by its LUID's name, the closest thing
Windows has to Linux's `eth0`: `ethernet_32773` (what `Get-NetAdapter` calls `InterfaceName`) shows as `eth5`, and
`wireless_32768` as `wlan0`, counting from the 32768 that Windows starts at. A disk goes by its device name:
`\\.\PhysicalDrive0` shows as `disk0`, the number diskpart and Disk Management use. The tooltips give the full names.

## Toasts

- **Source.** `UserNotificationListener` works unpackaged once you allow notification access. Its change event needs
  package identity, so the daemon polls, but not the listener: twice a second it reads, from the notification platform's
  `wpndatabase.db`, the newest notification's id and how many there are, a read of a file that costs Windows nothing, and asks
  the listener only when those change (and every 30 s, in case). Asking it has WpnUserService gather every notification in the
  center each time: tens of ms of its CPU with a few hundred of them, and on some PCs a stream of writes to that database's log
  (`wpndatabase.db-wal`). It's also known to leak: once it's held over 1 GB for half a minute, the daemon ends it, every time (`leaks.rs`; the setting
  `restart_notification_service`), Windows starts another, and a notice says so, at most every quarter of an hour. The listener only exposes text, so the full toast XML
  (images, buttons, launch arguments) is read from the notification platform's `wpndatabase.db` by the same id,
  read-only. Without access (or once it's taken away), no banner is turned off, a notice says so, and the daemon
  tries again every 15 seconds.
- **How long a card stays.** `duration_ms`, or at most 4 seconds when a card comes forward with more behind it.
  `duration="long"` gets at least 25 seconds. The `alarm` and `incomingCall` scenarios, and `reminder` with a button
  (Windows ignores the scenario without one), have no time limit, as in Windows: they stay until you answer them, or
  until the app takes the notification back. `urgent` only gets past do not disturb, so it times out like any other.
- **When the taskbar won't take a toast.** With native banners off it would go missing. One refusal may be a glitch or
  one app's odd toast, but two in a row give every banner back to Windows, and a notice says so, as a Windows
  notification. The taskbar gets another try after 5 minutes, then after twice as long each time it refuses, up to an
  hour; the first toast it shows ends all that. Cards and meter tooltips go in the nearest Grid above the tray, which is normally its parent; if not, the
  TAP's log names what's between them.
- **When something keeps failing.** Three failures in a row to set up or feed the meters raise a notice asking for a
  report: your Windows version, the logs and settings, and the taskbar's layout, redacted like the logs. *Save a report* in
  the tray menu makes the same file any time. Nothing is sent: the report is saved beside the logs, and a window explains
  that GitHub issues are public before offering to open GitHub.
- **Reports.** The daemon's log starts with the Windows version, then, for each explorer, the versions of what we hook
  (`explorer.exe`, `Taskbar.dll`, `Taskbar.View.dll`, `Windows.UI.Xaml.dll`), the taskbar software it knows, and every
  third-party DLL in explorer. File names and versions only, not paths. Both logs leave out your Windows user name
  (paths show `%USERPROFILE%` or `<user>` instead) and what your notifications say: a toast is logged by its app's name
  alone, and a link it opened by nothing more than its scheme.
- **Native banners out of the way.** `ShowBanner=0` under an app's `Notifications\Settings\<AUMID>` key takes effect
  live: the notification still reaches the center (and the listener), but the popup is gone. Set ahead of an app's
  first notification, it holds that one back too. So the daemon sets it for every app that has notified, and also for
  every app that could: the Start menu's apps (packaged ones, and shortcuts carrying an app id, like Telegram's or
  Discord's) plus the ids registered under `Classes\AppUserModelId` (Firefox's, Windows' own senders). It looks
  again every 10 minutes for newly installed apps. Restoring is as [docs/CHANGES.md](docs/CHANGES.md#what-it-touches) describes.
- **Every kind goes through one platform.** Modern toasts (WinRT, Windows App SDK, browsers' web push), Windows'
  own system toasts, and the old tray balloons (`Shell_NotifyIcon` with `NIF_INFO`, and `IUserNotification`),
  which Explorer turns into toasts. All of them show up in the listener and go to the taskbar. Try them all with
  `cargo run -p pms --example toast_lab -- register` once, then `-- everything` (or `all`, `shell`, or kinds by
  name; `--gap 4` first to space them out); `notif_probe` shows what the listener and the database hold.
- **Two exceptions.** A tray icon's balloons get an id Explorer makes up (`NotifyIconGeneratedAumid_<hash>`) at
  its first balloon, so each tray icon's first balloon still pops natively. And a toast an app sends silently
  (`SuppressPopup`, straight to the center) looks like any other to the listener, so it shows in the taskbar.
- **A deck.** A toast that comes while others show goes on top. The ones behind step back: shorter, fainter, their
  insides hidden, and clipped to a sliver that peeks out at the front card's left (the cards are translucent, so
  anything more would show through). When the front card goes, the next comes forward, with at most 4 s while more
  wait behind it. Up to 8 cards; older ones are let go (they're still in the notification center).
- **Swiping.** Drag the front card: it follows the pointer, fading as it goes right, and gives a little to the left.
  What's under it shows as it goes: the card behind comes forward, whole wherever the front card has moved off it,
  or, with none behind, the tray fades back in.
  Let go past 40% of its width, or flick it right, and it flies off at the speed it was thrown, slowing as it goes;
  that dismisses it, like its x. Otherwise it springs back (a composition spring, carrying the release speed).
- **Clicks and swipes** on a card are queued in the TAP with the card's id; the daemon collects them. A click on the card
  or a button activates the app the way Windows would: its `INotificationActivationCallback` COM activator, a protocol
  URI, or launching a packaged app with the toast's arguments; a swipe or the x just dismisses it. An unpackaged app
  with no activator can only hear of a click through a handler in its own process, which nothing outside it can reach,
  so it's started as its Start menu entry would be.
- **Asking first.** `confirm_clicks` under `[toasts]`: `"card"` turns the card itself into the question, with what it
  would open and NO and YES; `"window"` asks in a window at the corner, with room for every path and argument; `"off"`
  doesn't ask. *SHUT UP, COMPUTER* makes it `"off"`. A card that's asking stays until it's answered.
- The card leaves at once; the next one's countdown starts when the daemon says (`toast front`).
- Do not disturb and full-screen apps still hold toasts back (`SHQueryUserNotificationState`).

## The watchdog

PimpMyShell never brings back an explorer that was simply ended: Task Manager and `taskkill` leave exit code 1, and
people do that on purpose. A **crash** is another matter. The daemon holds a handle to the explorer it hooked:

1. Explorer exits with an exception code (`0xC...`, at least `0x80000000`): a crash.
2. The daemon looks up the matching **Application Error, event 1000** record in the Application log (same app, same
   pid) and reads the faulting module.
   - `pms_tap*`: bench at once.
   - XAML / composition modules the TAP drives (`Windows.UI.Xaml.dll`, `dcomp.dll`, `CoreMessaging.dll`, ...), where
     any of the taskbar's own bugs fail fast too: the next explorer is hooked once it has been up a minute. Another such
     crash within 30 minutes: bench.
   - Anything else: once is explorer's own business. Twice within 10 minutes: bench.
3. Hooking that keeps failing benches too, for a while: 3 failed injections in a row, a TAP that had to be replaced more
   than 3 times in one explorer within 10 minutes (not counting swaps for a new build), or something that isn't
   Explorer serving the TAP's pipe for 10 seconds. An Explorer that's going away, its taskbar gone and its TAP still
   serving, isn't taken for something else: that's "between Explorers", waited out (after 20 s its TAP is asked to
   `detach`, to free the pipe's name).
4. Windows normally restarts a crashed shell. If it hasn't within 12 seconds, the daemon starts explorer.exe, but only
   after a crash, never after it was ended.

**Benched** means: `reset` to the stock taskbar, native banners restored, the TAP told to `detach`, and no more
hooking until it's over. After a crash, that's until *Try again* in the tray menu (which forgets the strikes and starts
over) or the next sign-in, and a daemon started again after a crash of its own stays benched. After trouble that wasn't
a crash, it tries again by itself after 1, 5, 30 and then 60 minutes, and at once for a new explorer. A notification
says why, and until when (once a run for trouble that's tried again by itself; the tray says it after that).

## When the daemon itself dies

- **The supervisor.** `pmsd.exe` started as usual (the Run key, the installer) supervises: the daemon is `pmsd.exe
  --worker`, in a job that ends it with the supervisor (and lets what it starts go). Exit 0 ends both; exit 1 (Task
  Manager, `taskkill`) is left ended; anything else starts it again, `--restarted`, after 2 s, then 30 s, and a third
  time within 10 minutes gives up, putting back the banners and the stock taskbar, with a notification. Windows' own
  restart (RegisterApplicationRestart) was tried first and didn't fire after a panic or an access violation.
- **The record.** A panic on any thread is a line in daemon.log, with the thread's name and the stack as
  `module+0xoffset`; one on the main thread aborts the process, so that it's a crash. A crash that isn't a panic goes
  through the unhandled-exception filter. Either is written to `logs\crash.txt` (no paths, no data, no dump).
- **A daemon that's stuck** (`stuck.rs`). The main loop says at each job that it's getting on, and at what. A thread that does nothing
  else looks once a second: after 10 looks without that, a line in the log with the main thread's stack; after 60, it's written to
  crash.txt and the process ends itself with 77, which is a crash to the supervisor, so it's started again. Asked to stop (the
  event, the tray's Exit), a loop that isn't getting on has 20 looks, and one that is but never gets there 30: then the watcher puts the
  banners and the taskbar back, and ends the process with 0. Looks are counted, not time, so that sleep isn't taken for it.
  `daemon::stop_for_good` (the settings' Stop, `pms daemon stop`, so the installer too) asks, and waits until the process has gone; one
  that hasn't within that time and a little (it's held whole, or is a version without a watcher) is ended from there, by the pid in the run marker, and
  what it left is put back. `PMS_STUCK_DRILL=<seconds>` stops the loop for good, to try it.
- **The run marker**, `run.txt`: pid, version, start, last seen alive (every minute), and `running`, `stopped` or
  `ended` (WM_ENDSESSION: sign-out, shutdown). A start that finds `running` says *PimpMyShell stopped unexpectedly at
  …*, with what crash.txt or the event log says stopped it; a PC that went down without shutting down says nothing.
- **Threads** that would otherwise go quietly (pressure, the ISS, the TVs, Twatch, the update check) are started again
  after a panic, or count it as a failed check.
- **The TAP** tidies up after a daemon it hasn't heard from: after 30 s the cards slide out (the clock and tray back)
  and the hot-mic alert is put away; after 120 s, `reset`. `status` then says `dressed=no`, and a daemon that comes back
  dresses the taskbar again.

## The studio

The TVs are drawn in a process of their own, `pms-studio.exe` (`studio.rs`), which the daemon starts as a helper while a TV's on
the taskbar and ends 30 s after the last one goes. What they hold (the park, the city and its light, P&D's studio, NOVIDEO's room,
the graphics card's device: with PTV on, the daemon's 157 MB were 37 and the studio's 123; with the TVs taken off the taskbar, the
daemon kept 112 MB of them, and now 38) goes with it, and a crash in
the drawing ends the studio, which is started again, not the daemon. `PMS_STUDIO=0` keeps the TVs in the daemon, as they were.

- **What's there**: every set's thread, the feeds, and what runs the console (`tv::Screens`), and what feeds them: PTV's station,
  THC's weather, Earth's clouds. Twatch's sets stay in the daemon, with their network. The studio presents its sets' pictures and
  the Media Pimper's itself, on surfaces it makes, and the TAP takes them from `pms-studio.exe` as it does from Twatch's player.
  Twaterama and the Media Pimper's windows are handed them by the daemon (`surfaces.rs`).
- **Its sandbox** (`sandbox::Helper::Studio`, on unless the settings say): an AppContainer, but not an LPAC, as it draws on the
  graphics card. It may write in the TVs' own folder (`%LOCALAPPDATA%\PimpMyShell\studio`: PTV's light, the shaders), the console's
  games' folder (the game chosen, the demos) and the PIMPBOX's achievements, but not the console's compiled shaders (`vidya\boot`),
  as the console that loads them is in no sandbox; read NOVIDEO's room and ROCK's data; and nothing else of
  yours, the settings' folder least of all. It's told where `%LOCALAPPDATA%\PimpMyShell` is (`--data`), as a container's
  `LOCALAPPDATA` is its own, and given what's set for trying or training a build (`PASSED`) by name.
- **It never goes online.** What it fetches, the daemon fetches for it (`fetch::fetch` asks over the pipe) and hands back, so the
  proxy and its login never come there; anything but a plain fetch is refused in it.
- **It starts nothing, and makes nothing with a name.** What it would, it asks the daemon for (`ask`, answered by number), and is
  handed the handles: each set's screen, made by its name where Explorer will find it (one the studio named would be its container's
  own), with the event that pokes it; the console, which the daemon starts with its games' sandboxes (`tv::start_console`), handed
  over as its process, its job, its stderr and its screen, so that it ends with the studio's hold on its job, as it did when the
  studio started it; and `pms-poom --check`, for the demos, which the daemon runs and says what it said.
- **What it can't do itself**, it says, and the daemon does: open the settings at a TV's page (with your environment, not a
  helper's), raise a notice, save a setting, keep what the TVs are showing (`tv.txt`, beside the settings).
- **Between them**, on its stdin and stdout, messages: a line, `<verb> <length> [<word> ...]`, then that many bytes. To the studio:
  where the settings are, `tv.txt`, PTV's files of yours laid over their defaults, THC's place each time its file's written, the
  settings (their TOML, written as `pms.toml` would be: never the proxy, nor the favorites), each second's state (the session
  locked among it), the display going off, NOVIDEO's room handed over (the studio reads it from where NOVIDEO keeps it). From it:
  what the remotes asked, the notices' news, the achievements unlocked (by id), the sky under the station for PTV's cards, what's to
  be kept. Its log lines come on its stderr, and go into the daemon's log, each marked as the studio's, no longer than a
  line should be, and only so many a minute; and so does a crash, which writes no crash.txt: that's the daemon's.
- **Its job** has it alone, and no process of its own may it start.

## What a helper starts with

The helpers are the studio (`pms-studio.exe`), `pms-fetch.exe` (and its copy that's a relay), `pms-twatch.exe`, Twaterama (`pms-twaterama.exe`), channel 1's listener (`pms-ears.exe`), Streamlink's `python.exe`, NOVIDEO's
tracers `pms-novideo.exe` and `pms-novideo-gpu.exe`, `pms-pimpbox.exe` and the game it starts, `pms-poom.exe` or `pms-rock.exe`. Each is started by `pms-spawn`, in its sandbox or with that switched
off, and its environment is made for it there (`pms-spawn/src/environment.rs`), never handed on. The daemon's own is
yours: every variable Windows, an installer, a shell or you ever set, which can be a key or a token, and can be a
proxy, which Streamlink's requests would follow, around the one the settings chose or through one they didn't. A
container keeps a helper from your files, and does nothing about what it's handed as it starts.

| Variable | Whose | What goes wrong without it |
| --- | --- | --- |
| `SystemRoot` | Windows' own word (`GetSystemWindowsDirectory`), not the daemon's variable | Winsock won't start (10106) or look a name up (11003): the registry names its providers, half of all COM servers and some of Media Foundation's transforms by `%SystemRoot%` |
| `SystemDrive` | the same | Windows can't say where ProgramData or Public are (`SHGetKnownFolderPath` fails): the registry names them by `%SystemDrive%` |
| `PATH` | Windows' two folders, `System32` and the one above it: nothing but an administrator can write there | the lines that start Streamlink add its folder to it, and end there if there's none |
| `LOCALAPPDATA` | the daemon's | a process can't be made in a container at all (CreateProcess fails with 203): Windows works the container's own folder out from it, and puts that in its place |
| `TEMP`, `TMP` | the daemon's; in a container Windows makes them the container's own `Temp`, given or not | a helper that isn't in a container is told its temporary files go in the Windows folder |

And what it's given by name, which is one variable for one helper: Streamlink's `APPDATA`, a folder of PimpMyShell's
(`streamlink-home`) where its settings for the one run are, without which it can't tell where home is. That's six
variables, seven for Streamlink, where a daemon's own can have sixty or more. It's the list Chromium keeps for
its own sandboxed processes. `windir` isn't on it: it says what `SystemRoot` does, and nothing missed it. What each
needs was found by starting each with less until it broke: with `SystemRoot` and `LOCALAPPDATA` alone
pms-fetch fetched and the player played, the console ran with nothing, and its game with only `LOCALAPPDATA`; the
others are there for a helper that's somebody else's program, for what a graphics driver may ask, and for a helper
whose sandbox is switched off.

`pms-spawn` has no way to hand the parent's environment on, so a new helper gets this one without asking. Its tests
give it a parent with secrets, proxies, `PYTHON*`, certificate bundles and cmd's hidden `=C:` variables in it, and ask
a real child what it got. A name or a value that would make the block say something other than what it was given (a
NUL, an `=` in a name) is refused, and the helper isn't started.

What isn't a helper keeps your environment, as anything you start does: Explorer (a folder, a file, restarted after a
crash), Notepad, the browser for a link or a channel's page, whatever opens a notification's link, the installer of an
update, and PimpMyShell's own windows and daemon (the settings, their questions, NOVIDEO's window, the daemon under its
supervisor).
`cargo xtask check` counts those, file by file (`LAUNCHES` in xtask), and fails on one more: a new helper goes through
`pms-spawn`.

A helper's container (`pms/src/sandbox.rs`) is named for its kind and for the folder PimpMyShell runs from, and Windows
keeps its profile, and the permissions given to it on the folders every copy shares (the games, the saves, Streamlink's
settings), until it's deleted: a copy that's moved, deleted, or a new portable one each release would leave four behind
for good. So each container says which program folder it's for, in `pimpmyshell-folder.txt` beside its own folder under
`%LOCALAPPDATA%\Packages` (where its helper can't write, and which goes when the profile does), written whenever a helper
starts in it. A minute after the daemon starts, on a thread, and again at `pms sandbox off` (which uninstalling runs), the
sweep takes away the containers of other copies whose folder holds neither `pmsd.exe` nor `pms.exe` any more: their
permissions on the shared folders first, then the profile. It leaves alone this copy's own, one with no record (made before
there were records: a copy that still exists may be using it), one recorded on a drive that isn't there just now, and any
kind of container this version has no helper for, a test's among them.

## The updater

Nothing installs without you saying so: each version, or once and for all, with *Install updates by themselves* (off to begin with;
[below](#versions-that-install-themselves)).

- **When.** A minute into the first run, the daemon asks whether it may check by itself: *OK*, or closing the
  question, is yes; *No, don't check* is no. Unanswered, it checks nothing, and asks again next run. If yes, it checks
  a while after each start (1 to 30 minutes, at random) and then every 24 to 48 hours (2 to 6 after a failed check).
  The time of the last check is kept, so signing in again doesn't check again. *Check for updates* in the tray menu
  and the settings' *software update* checks right away.
- **Telling you.** A new version is downloaded and checked, then Upgrayedd says it's ready, on a card of his own
  (`notices::upgrayedd`; a click asks whether to install it), and the tray menu
  offers *Install PimpMyShell X…*, which asks first. Once it's in, he says that too, a minute into its first run (`update::tidy`). A check from the settings ends the same way, with *Install X and restart*.
- **What's new.** The *stable* channel (`update_channel = "stable"`, the default) reads a tag from `update/stable.txt`
  on the repo's main branch. The *latest* channel takes the newest release, its tag read off where GitHub's
  `/releases/latest` redirects (a HEAD request). Only a version newer than the running one counts, except for the
  settings' *Reinstall stable* and *Reinstall latest release*, which fetch that version whatever this one is (still
  only as its signed manifest describes it, and still asking before installing).
- **Signed manifest.** Each release carries `pms-update.json` (version, installer name, size, SHA-256) and
  `pms-update.json.sig`, an Ed25519 signature over the manifest's exact bytes. The updater believes the manifest only
  if a public key compiled into `pms/src/signing.rs` verifies it (`verify_strict`), it names the very version asked
  for, and the installer is named `pms-setup-<version>.exe`. The tag itself is unsigned: at worst it can hold updates
  back.
- **Download.** Into `%TEMP%\pms-update`, size capped, hashed while it streams. Kept only if the size and SHA-256
  match the manifest. Hashed once more right before it runs, since it sat in `%TEMP%` meanwhile, and held open
  against writing from that hash until the installer has started.
- **Network.** HTTPS only, to GitHub's hosts only (`github.com`, `raw.githubusercontent.com`,
  `objects.githubusercontent.com`, `release-assets.githubusercontent.com`). Redirects are followed by hand and each one
  is checked the same way: no other host, no user, no port. TLS against Mozilla's roots, bundled. Timeouts and a size
  cap on every response.
- **Install.** The Inno Setup installer runs `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`. It stops the daemon, installs
  over it, and starts it again if it was running, and the settings too if they were open. Start at sign-in stays as you
  left it. The new daemon swaps its TAP in for the old one (see the reconcile
  loop above). The version goes into `tried.txt` first: if the install didn't take, the next check by itself says so
  (once a run) instead of looping; one you ask for downloads it again.
- Only an installed copy (running from `%LOCALAPPDATA%\Programs\PimpMyShell`) updates itself. A portable or dev build
  just says whether a newer release is out.

### Versions that install themselves

With `update_itself` on, a new version takes over while nobody's looking, and goes back by itself if it doesn't work. There's no
service and no administrator in it: the supervisor (`supervisor.rs`), which starts the daemon anyway, picks which version of it to
start. No setting shows, and nothing installs itself, in a build with no approval key in it. It's on for somebody new, whose first
question says so, as a line in the file an installed copy starts them with (`config.rs`'s `begin`): settings from before say nothing of
it, which means no, and a reset leaves it as it is. And it does nothing unless checks by themselves are on too (`installs_updates`,
which the supervisor reads for itself: `updates_itself`).

- **The installed folder is never written to**, but by the installer. A version that comes by itself is a whole PimpMyShell in a
  folder of its own, `versions\0.1.14`, and `versions\state.txt` says which one runs, which ran before, which is ready, and how
  the one running is doing if it's on trial (`versions.rs`). No file, one that makes no sense, or one naming nothing newer than what's
  installed: then what's installed runs. (One that's there but can't be read just then: what's installed runs that once, and nothing's
  written over it, or deleted.) The state is written whole, and only the supervisor switches, between two runs of the daemon.
- **Whose supervisor** (`handover.rs`). What starts is always the installed folder's, which nothing but an installer writes to. Every
  version has a supervisor in its `pmsd.exe`, though, and once a version's proven the installed one starts that version's (while the next
  is on trial, the one's before it), which does everything from then on: so a fault in a supervisor is mended by an update. The installed
  one waits, a few MB of a process. If the later one can't start, crashes, or hasn't said within three minutes that it has a daemon
  running, the installed one goes on in its place, and that version's isn't used again; the next version's may be. The same goes for one
  that's ended within five minutes, however well it said it was, three starts in a row: with no daemon to look for an update, nothing
  else would ever mend that. Nor is it used while it leaves undone, three starts in a row, what's a supervisor's to see to (a version
  that's ready, settings to be put back, a trial that gets nowhere), or once it's gone back from two versions newer than itself. The
  installed one keeps count in `versions\supervisor.txt`, before each start, so that a power cut counts too. What no update can mend is
  that file, what the two say to each other (`--supervise`, an event to set, and what's installed), and what an installed supervisor
  goes by to do it all itself: `state.txt`, a version's list of files, and some names and exit codes, which its tests hold still.
- **Two signatures.** Each release has a list of what's in its portable zip, `pms-package.json` (every file's size and SHA-256, and the
  zip's), signed by the release key as the manifest is. That's GitHub's to sign, so it isn't enough: a second key, the approval key, has
  to have signed that very list too (`update/v0.1.14.sig` on the main branch; `package.rs`). That one is made and kept by hand, sealed
  with a passphrase, and never on GitHub (`pms-approve`). It signs only what GitHub vouches (a build attestation, made by a job of its
  own in `release.yml`) was built of the commit the tag is on its owner's PC, so whoever got into the GitHub account couldn't have a
  version of their own put itself on anybody's PC. What they could do is with versions that were approved before: an approval is for
  good, so they could point `stable.txt` at an older approved one, faults and all, and PCs with one older still would take it. No PC is
  taken back to an older one. A version without an approval is downloaded and offered, as ever. The `.sig` can have several keys'
  signatures, one a line, any of which will do: so the approval key can be changed for another without leaving behind the copies that
  know only the old one.
- **Unpacked and checked** (`unpack.rs`): each file is hashed as it's written and is on the disk before the next, and the list gets its
  real name last: a version with a list was whole when it got it. It's looked through again, every byte, right before it's switched to,
  and the sizes at every start: of all of it on trial, and once it's proven only of what there's no PimpMyShell without.
- **Rehearsed** (`rehearsal.rs`): the new version's `pmsd.exe --rehearse` reads a copy of the settings (not the network's), then starts each of the
  others with `--rehearse`, which each answer by ending with a code of their own. An antivirus that won't have one, or a file that's
  missing, is found while the old version is still running. It gets one more rehearsal, with a later check, and then that version isn't
  tried again: checks go on, and say no more of it.
- **The moment** (`switching.rs`): ten minutes with nobody at the keyboard or mouse, and nothing asking for the display to stay on,
  filling the screen or playing with its sound on, and none of PimpMyShell's own windows or cards up; or two minutes with the display off
  or the session locked. Or the next sign-in, before anything's started. Or when you say so. The settings are asked once more, right then,
  and a copy of them is kept, one for each `config_version` there's been (`before-update-2`, beside them).
- **On trial.** A version just switched to that crashes, or that Explorer crashes with, is gone back from at once; so is one that says it
  doesn't work here (exit code 76), one that hasn't been well half an hour after it started, and one that's been started three times
  without ever being well. The settings go back too, if it had converted them, and that's written down as owed till it's done. It isn't
  tried again, and Upgrayedd says so. It's *well* once the taskbar's been ours for ten minutes. Its trial's over once somebody has also
  been at the PC with it for five minutes (or it's been up for a day), and it has looked for an update and found its own release good,
  with every signature a newer one would have to show: one that couldn't would be the last its PC ever got. Ten such looks that go
  wrong with the internet there, and it's gone back from. That may be the network's doing and not the version's, so for that alone it
  gets one more go, once the version before it has looked for an update and been answered; the second time is like any other.
- **Proven**, its crashes are crashes like any other, till it's one too many: then it's gone back from rather than given up on. One that
  Windows won't start makes way for the one before it, that once. Being ended by somebody, or with the session, isn't held against a
  version, unless it's on trial and that's in its first minute: an antivirus does that.
- **Taking one back.** `update/stable.txt` naming an older version again is enough: one that's ready, but hasn't taken over, is dropped at the
  next look. That's for a mistake of one's own: it's no help against somebody in the GitHub account, who can write that file too.
- **The rest of it goes by the installed folder**, whichever version runs: starting at sign-in, the shortcuts (its settings and command line
  hand over to the running version's), the sandboxes' names. An installer run since, whatever its version, is what runs from then on
  (it leaves `versions\installed.txt` to say so); if that's older than what ran, the settings go back with it.
  Versions nothing needs any more are deleted, each file by its own list, one version back being kept to go back to: not while one's
  being got ready, by the daemon or the settings, which only one program does at a time (`unpack::Hold`).
- **Trying it out.** `cargo run --release -p pms --features trial --example switching_drill` kills a stand-in PimpMyShell at any moment of
  all this, over and over, and checks that something whole always starts. A build with that feature takes versions signed with keys that are
  no secret, from a folder (`PMS_UPDATE_SOURCE`), in a hurry: never a release's (`cargo xtask check` looks).
