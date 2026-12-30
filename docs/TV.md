# The TVs, and what's on

Back to the [README](../README.md).

## The set

The last thing on the strip is a `screen`: a little TV, on by default, in the spirit of WindowMaker's dockapps. Point
at it for its remote: channel up and down, Smart-o-Matic™, and power.

Smart-o-Matic™ Channel Intelligence knows when you've seen enough: a TV left to itself gives each channel as long as
it deserves (a glance at the test card, a good long look at THC and P&D), and a random while more, so no two sets keep
step.

On channel 304 it never cuts away in the middle of a race or a demo: it waits for the end, five minutes more at the
most. It hears a whole pitch out on 99. When the space station's tank goes up, it cuts to channel 37 for the news
flash.

For the discerning viewer, Settings > TV has its expert controls: how long each channel gets, how much longer at
random, and whether it waits on 304 (`[smart_o_matic]`).

Add as many sets as you like in Settings > TV, and move them along the taskbar on Settings > Widgets.

On starting, each set flips up through its channels, from Captain Midnight's 1295 round to channel 304, and
Smart-o-Matic takes it from there. Settings > TV changes where it starts and stops, or turns that off.

On battery a TV you leave alone sleeps, holding its last picture and sending nothing, and wakes for 30 seconds when
you touch it. A sleeping TV costs what no TV does. On mains it runs at 60 frames a second, 30 while the machine stays
busy, for a few percent of one CPU thread in Explorer.

Turned off, any set stays for seven seconds, then shrinks to a small button: click it to turn the set back on.

## The channels

| Channel | |
|---|---|
| 1 | pH1, MUSIC FIRST: a music video to whatever your PC's playing |
| 2 | The test card |
| 3 | The crab, bouncing around and changing color, as a DVD player's logo does when it's left alone |
| 4 | Static |
| 5 | THC, The Hustle Channel: local weather around the clock, after Weatherscan (The Weather Channel's local forecasts, looped all day by an IntelliStar at the cable company), off a PimpCast box that crashes now and then. Your own weather once you've chosen your place; until then, it's always going to rain |
| 37 | Number One: the International Space Station's urine tank, live |
| 99 | H$N, Hood Shopping Network: a shopping channel where everything's $0.00 |
| 304 | The PIMPBOX: a game console plugged into your TVs. POOM (room) plays Doom's games on it, and ROCK, Cro-Mag Rally's port, races on it |
| 401 | P&D, Pump & Dump: business news of the 2000s, only crazier, and its show BAD MONEY, whose host is wrong on purpose |
| 1295 | [Captain Midnight](https://en.wikipedia.org/wiki/Captain_Midnight_broadcast_signal_intrusion), who took over HBO's satellite feed in April 1986 over the price of scrambling |

## 1: pH1

Channel 1 is a music video channel, and it plays the music you're playing. Whatever's on in Spotify, your browser or
anything else that tells Windows what it is gets videos that move to its beat, most of them full of mice: a disco, a
country hall, a stadium, a techno basement, the inside of a fridge, a coal mine in broad daylight, a festival up to
its ears in mud, an opera whose soprano won't stay dead, a podcaster whose guest never gets a word in, a choice of two
pills.

Each song's idents, credits and true facts ("There's no letter E anywhere in this title.") are one of fourteen design
houses' work, and they've never met. Now and then there's the song's weather, its halftime or its headlines instead.

The remote's tape deck keys go back, play and pause, and skip, and a card beside it says what's going on behind the
picture: whose look it is, which video that is and when it cuts, the tempo, the kicks and snares, and how acid it all
is. With nothing playing, it does what music channels do: anything but play music.

The videos hear the beat through `pms-ears.exe`, which hears what comes out of your PC, never a microphone, in a
sandbox with no network and nowhere to write, and passes on only figures; it's there only while a TV has a video on,
and Settings > TV switches it off. What's playing is told to your TVs and nobody else: not kept, not logged, not sent.

## 5: THC

THC shows real weather once you choose your place on Settings > TV: type your city or town, search, and pick it from
the list (Open-Meteo's geocoder finds it; only the name, coordinates and country of the one you pick are kept, in
`pms-thc-place.toml` beside your settings, never in `pms.toml` and never in the logs).

Until then nothing's fetched, and it shows its own forecast. The conditions and the forecasts come from
[Open-Meteo](https://open-meteo.com/) about every half hour, in °F or °C as Windows' region has it unless you say; in
the US the National Weather Service adds its alerts and its text forecast. Only while there's a TV on your taskbar,
half as often on battery or while you're away, and not at all after an hour away.

Weather data by [Open-Meteo.com](https://open-meteo.com/), under [CC BY
4.0](https://creativecommons.org/licenses/by/4.0/); place names from GeoNames, by way of Open-Meteo.

In the Media Pimper, THC's box plays its whole programme, at the 720 by 480 the real boxes put out: what it's like
now, the forecast in words, the week ahead, the next hours, the radar, the almanac, around the hood, and the weather
service's bulletins when there are any, with the crawl and the line of conditions along the bottom.

The radar is drawn from the hourly chances of rain, as there's no radar to be had, and it says so. The box runs
PimpBSD, and now and then it crashes: its card says which of its parts the bits flipped in.

## 37: Number One

Channel 37 is the ISS's urine tank. An astronaut skates a park on the moon, a flag of his own planted beside it, and
Earth over him as the station sees it from where it is right now, lit by the real sun, its cities lit at night, a ring
world of Halo's size hanging over Illinois.

The tank's number is big in the corner over a sight glass that fills with it: amber when it's nearly full, a mug of
FRESH BREW while the urine processor is distilling it, grey with LOS while the station's between ground stations
(TECHNICAL DIFFICULTIES first, then how long it's been gone, and a tin can on a string), and he answers a rise and a
flush.

It's a skating game playing itself, the kind there was in 2001: two minutes against the clock in a park of ramps,
bowls, ledges and rails, a combo of tricks named and counted as he strings it together and lost when he bails; then he
rolls home to goof off on the spot, or gets off his board for a drink at the kiosk, and goes again.

A dozen others skate the park with him, and though they mostly leave a rail to whoever's on it, they do run into each
other. Every few hours a ship comes for a sample of the tank.

PTV's shows open with a title card of their own and carry a TV rating, as a network's did, and whatever PTV plays
hands back to the skater with a sweep of the channel's colours.

Click the picture for the station's other water, the waste water and the drinking water, five seconds each. The remote
has the rest beside it: what the processor's doing and for how long, and when it last heard.

### The town

The park is in a town near the moon's south pole: a road with its shops and its traffic, cars on wheels and flying
ones crossing the sky at every height, the space agencies' buildings (parodies, JPEEL's among them), screens the size
of skyscrapers across the city, and people about, a class on a school trip among them.

The sky's the real one there, this minute: the stars, the earth with its phase, never setting and never far up, and
the sun going round the horizon once a month, its light always low and its shadows long. When there's an eclipse of
the moon, that's the earth going in front of the sun there, at the same minute.

A night there lasts two weeks; the floodlights, the streetlights and the windows are never off, his helmet's lamps
come on in the dark corners, and the light of the lamps, the sun and whatever glows (the windows, the signs) bounces
off the park as it would.

Everybody on a board casts a shadow, from the sun and from each lamp near enough to show one. That's worked out on
your graphics card (on the processor if it can't be), a few seconds after the TV comes on and again as the light
moves, and kept for the next start, with a meter up under the clock while it's at it. The remote says what it's doing,
and has a key to switch it off.

### Changing the town

The town's yours to change. Beside your settings, in `%APPDATA%\PimpMyShell\ptv`, are four pairs of files: the far
city, the park's floodlights, the traffic, and the skate park's level, where everything in it is and how big.

`city.defaults.toml` and the others like it are PimpMyShell's own, with every setting there is and a word on each;
they're written again whenever they're not what this version has built in, so don't edit them.

`city.toml` and the others like it are yours: what you put there is used in place of the same setting in the defaults,
and PimpMyShell never writes them once they're there.

A change shows a few seconds after it's saved (after a change to the park or the level, once its light's worked out
again). One that can't be used is left out, its defaults taken, and the log says why.

### Where the numbers come from

The numbers are NASA's own ISSLive! telemetry, by way of [Lightstreamer](https://lightstreamer.com/), and the idea is
[pISSStream](https://github.com/Jaennaet/pISSStream)'s, by Jaennaet (none of its code).

It's on unless you switch it off in Settings > TV; it goes online for them, in the background, through the proxy if
you say so on Settings > Network.

How often follows the tank: it fills for most of a day and then drains for a few hours, a percent every five minutes
or so, so it looks every 15 minutes while it fills, more often as it drains, and live (each change as it comes) for
the last few minutes, to catch the flush as it happens. Half as often while you're away or on battery. Each look is
one request: about 100 to 150 a day.

A notification tells you when the station flushes, unless you switch it off.

### When the station goes over your house

And once THC has your place (above), PTV knows when the station goes over your house: after dark, with the Sun still
on it, it's the brightest thing up there that isn't the Moon. THC forecasts it with the weather, a notification two
minutes before says which way to look, how high it gets and how full the tank going over is, unless it's clouded out,
and PTV's skater stops and waves at it.

It's worked out on your PC, from where the station says it is: nobody's asked, or told, anything more for it, and the
logs don't mention it.

### Bumps, shows and ads

Now and then PTV, the channel, plays a bump in place of the tank: a few seconds of software-rendered 3D, as a
channel's idents were in 1985.

Eleven idents (the P tumbling in, lifting off its pad, going down the toilet, built from blocks over a neon grid,
changing skins, falling on the astronaut, sprayed through a stencil onto the station's urine tank, raining down as
code, holding still in a dolly zoom, flying as a starfighter, stomping through a city at night) on the quarter hour,
and seven homages to a video of the day (a showroom of TVs, a spacewalk, a throne, a throne in orbit, two movers
carrying the tank, a song into the toilet's funnel, a burst pipe in bullet time) on the hour; one when you're back
after ten minutes away, and one on a toilet when the station flushes.

Its shows are on the clock too (the news, a makeover, a house tour, a true-mystery show on the night's readings, metal
late at night), three episodes of the makeover and the tour dealt round, and so are its ad breaks, six an hour and one
in the makeover, the tour and the mystery: two ads each from PTV's own sponsors, a 1-800 lawyer, a psychic who reads
the telemetry, a used-water lot on the moon, a car commercial for the Soyuz, a sports drink and a board game.

Whatever interrupts the tank begins with WE'LL BE RIGHT BACK over its picture, frozen at the worst moment, but for the
tank's own news.

Only while you'd see them, and never on battery. Settings > TV makes them quarterly (the homage on the hour and an
ident each quarter, no shows or ads) or turns them off; PLAY A PTV BUMP on the remote, or `pms bump [name]` (`pms bump
break` for the ads), plays one now.

In the Media Pimper, PTV doesn't leave the tank for its breaks: whatever it plays shrinks into a big box, and the tank
zooms out to a small box beside it and goes on live there, the skater still skating, as sports broadcasts kept their
races on through the ads. That's PEE-BY-PEE, and it's only in the Media Pimper: the TVs in the taskbar play the breaks
whole.

PTV's logo in the corner has a life of its own. Every six minutes or so it shines, flips over to the tank's level,
fills with pee, hops, floats, tries on skins or drips; nearly full, it walks off the picture to go, and late at night
it headbangs.

It fills with the tank when somebody goes, crosses its legs when he does, glints as the ISS goes over and goes down
the drain with a flush. Half a minute before a bump it jumps up into the UP NEXT tab and stays there, and after it
drops back into its corner; and the shows say YOU ARE WATCHING.

## 99: H$N

Channel 99 is a shopping channel, and the crab's the host. It sells PimpMyShell's own settings, which nobody's ever
found (Redneck, a comb filter, a key for Twaterama, the microwave); things for PTV's skate park, like a tube man, six
flamingos, a gold statue of the host, and a hot tub of pre-owned water, as full as the station's tank is; and things
nobody needs, like hydraulics for the Media Pimper, one bug, more RAM (it's the same RAM), a rat in a hard hat who
reads your meters once a day, and a minute's peace and quiet.

BUY NOW, on the TV's remote while it's showing the channel, has it on right away, and RETURN IT puts back what was
there before.

Everything's $0.00, or four easy payments of $0.00. There's no shop, no account and no order: nothing leaves your PC.

## 304: the PIMPBOX

Give the console a game on Settings > PIMPBOX and it's on channel 304. (It was on 6 until 0.1.8; a TV left there, and
Settings > TV's run through the channels, are moved for you.) It comes on with a boot animation of its own, and then
its game's demos play in the taskbar: POOM's, or ROCK's self-running races.

Click the picture to pop its display out into a window and play (Smart-o-Matic stays as it was: its key's on the
remote).

In POOM, W, A, S and D or the arrows to move, the mouse to turn and shoot, E or space to open doors; in ROCK, the
arrows steer and drive, Ctrl throws what you've picked up, Alt throws it backward, and Space brakes.

The window has the keys and the mouse only while there's a game to play, and Ctrl+Alt+G lets go of them. It stays when
a game ends (the console comes back on by itself, with a shorter animation, and plays it again) and when the console's
switched off, and it has the TV's remote and the console's own little settings window beside it.

The console keeps running when you change the channel, as a console does, and has a power button of its own. With
nobody watching, it rests.

### What it runs

The console's settings window, beside the remote, chooses what it runs, POOM or ROCK, and which of that one's games it
plays, from two drop-downs, and how big a picture it puts out: 480p, which is what nearly everything of its day used,
or 720p, when the taskbar's set goes wide to match.

Settings > PIMPBOX has 1080i too, and ATTRACT's: whether the console goes from game to game by itself while nobody's
playing, from the moment PimpMyShell starts, which games it goes round, and how much of each is a round (two of POOM's
demos, two of ROCK's races, unless you say). Each game has a page of its own under it.

Settings > PIMPBOX > POOM fetches [Freedoom](https://freedoom.github.io/) or the Doom shareware episode, on request,
or you can add your own IWAD; Settings > PIMPBOX > ROCK fetches ROCK's data, from the 3.0.1 release of [Iliyas Jorio's
port](https://github.com/jorio/CroMagRally) of Cro-Mag Rally, once you've read its license.

No game data comes with PimpMyShell. Sound is off, and no audio device is opened.

### Achievements

Yes, the PIMPBOX has achievements: 41 of them, worth $1,000 in all (its mark is a dollar sign, so its points are
dollars), POOM's 20, ROCK's 13, and 8 of the console's own. Nearly all are earned by your own play: finish a level
under par, punch something big to death, win a race, drive the wrong way.

Demos, ATTRACT and ROCK's self-running races never count, nor does a game you've cheated in. A few are for watching,
as a joke: sit through an hour of ATTRACT, say.

One unlocked is said over the console's picture, gold, and on a card in the taskbar; Settings > PIMPBOX lists the
console's own and the total, with a button to start over, and POOM's and ROCK's pages list theirs. Locked ones are
greyed, and the secret ones are ??? until you've done them. They're kept beside the console's other things, in
`vidya\pimpbox\achievements.toml`.

### Speedruns

With POOM's speed demos on (Settings > PIMPBOX > POOM, on unless you switch them off), when nobody's playing, POOM
shows real speedruns of its game from the [Doom Speed Demo Archive](https://dsdarchive.com) in place of the game's own
demos. Each is played here first, unseen, in the game's sandbox, and shown only if it leaves its level at the very tic
the archive says it did: a demo goes out of step on a map that isn't quite the one it was recorded on, and that one's
never shown. A check takes about a tenth of a second.

How much the archive is asked of, and when, is up to you: whenever PimpMyShell runs or only while the console's on,
how many hours between looks, how many demos a look, how many seconds between downloads, how many demos a game in all,
and how often its list is asked for.

By default, only while the console's on, a look a day, four demos at most, five seconds apart, sixty-nine in all, and
then no more.

It's somebody else's site, so PimpMyShell keeps out of its way: the first look comes up to half an hour after
starting, starting again isn't another look, the list is asked for once, and when the archive can't be reached or says
no it's left alone for a day, then a week, then a month at a time.

### How it's made

The console is `pms-pimpbox.exe`, its own process, so a crash can't touch your taskbar. What plays Doom's games on it
is POOM: the engine from [room](https://github.com/sunsided/room), in `pms-poom.exe`, a program of its own that the
console starts, so that the console and its window outlive a game that ends or falls over (when it falls over, the
console says so, and why goes in the log).

It has no window, and sandboxed it runs without any way to make one, or to draw. So it's under the GPL version 2,
unlike the rest of PimpMyShell: its source is in [`pms-pimpbox`](../pms-pimpbox), and it shares nothing with the MIT
parts but frames in shared memory (`pms-screen`).

Its boot animation ([`pms-pimpbox/boot`](../pms-pimpbox/boot), MIT) is drawn by the graphics card with Direct3D 11,
from arithmetic alone: there's no picture, model or font file in it. Its one shader is compiled the first time and
kept, and Settings > PIMPBOX can clear it.

ROCK is the console's other game: Pangea Software's Cro-Mag Rally, as Iliyas Jorio ported it, in `pms-rock.exe`, a
program of its own the console starts as it does POOM, and that speaks to it the same way. Its data isn't
PimpMyShell's to give: Settings > PIMPBOX > ROCK shows its license (CC BY-NC-SA 4.0) and then downloads the port's
3.0.1 release (132 MB, written to disk as it comes, and carried on where it stopped if it's cut short), checks it
against its SHA-256, and keeps only its `Data`, songs and all (162 MB: ROCK is silent for now).

It draws with your graphics card's OpenGL, so its sandbox lets it have windows and drawing, in a container of its own
that isn't the stricter kind (the card's driver doesn't load in one), with no network, no fonts but Windows' own and
no low-label images. On a PC with no OpenGL driver it draws with Microsoft's own, in software, at 320 by 200. With
nobody playing, it runs its own self-running races.

## 401: P&D

Channel 401 is P&D ("PUMP & DUMP"), and its show is BAD MONEY with MAX BULLION, who is wrong on purpose: whatever THE
TV GUY SAYS is struck out, and Max stamps the opposite over it. A loop of about nine minutes, the same moment on every
set: the open, a desk rant with the sound board's buttons as words on screen, THE STAMPEDE (every camera in the studio
in turn, each crash-zooming into his face, faster and faster), THE FRIGHTNING ROUND (callers, verdicts, and I'D BUY
THAT FOR A DOLLAR! on the day's cheapest stock), AM I DIVERSIFRIED? (no), BAD MAIL, BEAR STIR-FRY, OFF HIS CHARTS,
HOSTILE TAKEOVERS, THE INTERVIEW, THE DARTBOARD, the market wrap as a scoreboard, and between them cutaways, idents
and two ad breaks. Its ticker scrolls stupidly fast.

HOSTILE TAKEOVERS is about your PC, and its figures are true: which of your programs took memory lately, gave some
back, turned up or went away, each announced as a deal in the papers ("CHROME HAS ACQUIRED 412 MB OF YOUR MEMORY.
SHAREHOLDERS (YOU) NOT CONSULTED") and stamped HOSTILE, SPIN-OFF, IPO!, CHAPTER 11 or MONOPOLY. Then Max tells you to
sell the biggest of them. It looks once a minute, only while there's a TV on and somebody there, keeps the last few
minutes in memory, and none of it is written down or sent.

THE INTERVIEW is with Jetsung Wang, the boss of NOVID (made up, as everyone on P&D is), who struts off in a swag
jacket that reflects a ray-traced room: a Cornell box, closed all round, with the Utah teapot, Turner Whitted's glass
and mirror balls, a disco ball, a TV, and Lena on every wall under a gallery's picture light. P&D also shows a
photograph of the room beside the same room drawn without ray tracing: RAY SEX OFF, RAY SEX ON. That room is traced on
your PC. Until it is, the jacket reflects pink and black checkers, as a game with a texture missing does.

NOVIDEO's window asks you once, a few seconds after a TV first appears (and a notification reminds you whenever
Jetsung's on while it's still missing).

Lena is the test image of image processing; with your yes she's downloaded from the Internet Archive's copy of
`lena_std.tif` (checked against its length and SHA-256), opened only in a sandboxed helper, given a black bar over her
eyes, and the room is traced: on your graphics card where it can be (on its ray tracing cores where it has them, once
they're proven to work), on the processor where it can't, and on an NVIDIA card the processor races it, for a bar
chart.

The window shows the trace filling in. What it makes is in `%LOCALAPPDATA%\PimpMyShell\novideo`, with PNGs beside it
to look at; Settings > TV > P&D opens the window again.

It's all made up, and it never goes online: its market is the PIMPMYSHELL EXCHANGE, made-up stocks whose prices follow
the clock (the same on every set, open when Wall Street is, the last close when it isn't), and the indexes are
look-alikes. The top bar and the corner box say SIMULATED. Nobody real is named, and nothing on it is investment
advice: it's the opposite of investment advice. It's a taskbar.

The ticker moves every frame by design: at 60 a second where a set's picture goes straight to the taskbar on the GPU,
which costs Explorer nothing, and at 20 where it goes through Explorer. The rest of the picture is made only as often
as it changes. With nobody at the PC for a minute, it holds still.

The studio and Max are 3D, as blocky as a 1985 music video: the desk, the monitor wall, the squeeze toys and his
pompadour, filmed from five cameras round the set, and drawn again only when he moves.

## The Media Pimper

Rest the pointer on any TV and, beside its remote, the Media Pimper plays what it's showing, as a PC's TV tuner card
of the day captured it: the channel drawn again for 4:3 inside its safe areas, sent as NTSC, and captured at 720 by
480 with a touch of analog on it. It goes from channel to channel with the set. It's drawn in a helper, only while
it's open, and goes to the screen straight from the graphics card, so it costs Explorer nothing.

It goes when the pointer does, unless you press the pin in its title bar: then it's a window like any other, with its
own button on the taskbar, and it stays. Move it, pull it to any size (the picture stays whole), keep it on top, or
give the picture the whole display (Alt+Enter, or a double click on it). Its Favorites menu has the channels. It's
back where you left it when PimpMyShell starts again, until you close it. Covered up or put away, it draws nothing.

## What gets into the picture

### The cable guy

When your internet goes out, the TVs go to snow and the cable guy pulls up on them: "BETWEEN 8 AND 5". He says how
long it's been and what's actually wrong (the cable, the Wi-Fi, the router, a page to sign in on, a DNS server of your
own, or their end), and the Media Pimper has his work order, with a box ticked for everything that isn't.

A click sends him away until the next time, and a notification says when it's back, and what it was.

Windows says whether the internet's there, so nobody's asked; what's wrong, PimpMyShell finds by asking your own
router whether it's there, which goes no further than your house. Settings > TV has a switch for him, and a button to
see him without pulling the cable.

### The crab

Every few hours the crab on channel 3 climbs out of the TV, walks along the taskbar to your busiest meter and sits on
it for a while: hopping, if it's hot; asleep, if there's nothing on. Channel 3 has a sign up till he's back. Point at
the meter he's on, and he runs home. Settings > TV lets him out right away, or keeps him in.

### Captain Midnight

When something on your PC needs you, Captain Midnight breaks into whatever's on: a disk that's nearly full, memory
running out, a battery at 5%, or a program that's stopped answering. "GOODEVENING C: / 2% FREE ? / NO WAY !" Once each
time it happens, and never over a game.
