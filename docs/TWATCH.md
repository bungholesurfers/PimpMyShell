# Twatch TV and Twaterama

Back to the [README](../README.md).

A Twatch TV is a 16:9 flat-screen set that keeps an eye on your favorite Twitch channels, in the order you put them,
and plays the best one that's live as live video in the taskbar. It's off until you turn it on in Settings > Twatch
TV, and there's no sign-in, API key or client ID.

Pointing at the set brings up its remote: what's on and how well it's playing, power, sound (off to begin with),
channel up and down, and your favorites, live ones lit. Its Twitch page key opens the channel in your browser.

## Your favorites

- Your favorites live beside your settings, in `pms-twatch-watchlist.txt`: one channel per line, best first, as names,
  @names or twitch.tv links, with `#` for comments. A line that can't be a channel is skipped and pointed out, and the
  rest carry on.
- Finding out who's live is one small request for a channel's preview picture on Twitch's CDN. Every favorite gets one
  about every 10 minutes, plus a random wait of up to 5 minutes picked afresh each time, whatever its place in the
  list. They go in no order, one at random of those due, spread out so that no two come together, and nobody's looked
  at again before their wait is up. At the start, those never looked at go a few seconds apart, so the sets know who's
  live within moments. Settings can change both, and it's all twice as long on battery.
- A notification says when a favorite goes live, unless you turn that off.
- Your favorites' own pictures, the ones Twitch shows beside a channel's name, go beside theirs: on that notification,
  in the remote and in Settings. For each favorite PimpMyShell reads the start of its channel's page on www.twitch.tv,
  which says where the picture is, and fetches it small from Twitch's CDN: one favorite at a time, when it's new to
  your list and every 14 days after, the same way the looks at who's live go (the proxy too, if those use it). What's
  kept, in `faces` in PimpMyShell's data folder, is a picture PimpMyShell made itself from the pixels its sandboxed
  helper decoded, never a file from the internet. `faces = false` under `[twatch]`, or the switch in Settings, and
  none is fetched or shown.

## The sets

- Each set follows your favorites, stays on its channel until that ends, or only ever shows one channel, with no
  signal until it's live. Its remote has a key for each, and says what'll happen, in so many words: "Switches if crab
  goes live", or "Only ever shows crab: no signal until they're live". Settings says what sets do by default. Picking
  a channel from the remote stays on it until it ends; on a set kept to one channel, it changes which. The remote also
  sets the highest quality, for every set.
- With more favorites live than sets, more sets come by themselves, three unless Settings says otherwise, and go when
  those streams end. An A beside them says that's on, and selecting it switches it off; dim, it stays there to switch
  it back on. With no more to come, a purple plus beside the sets says there are favorites left over, and adds a set
  for good.
- When a stream has a problem, the set shows No Signal and keeps trying.
- Each set starts with a second of its logo.

## The video

- Live video needs [Streamlink](https://streamlink.github.io/), which Settings downloads on request from the project's
  [Windows builds](https://github.com/streamlink/windows-builds): the newest stable release, taken only if GitHub says
  its own runners uploaded it, and only if it hashes to the digest GitHub keeps for it. That proves it's the file the
  project published, not that it's safe, so nothing newer is ever installed unasked. Streamlink reads Twitch's
  website, which changes without warning, so if it can't open a channel that's live, PimpMyShell asks GitHub whether
  there's a newer release, at most every six hours, and tells you: getting it is your call, in Settings. Prefer no
  extra program? Turn on pictures, and the set shows a still every minute instead.
- Off the mains, a set shows a new picture every minute instead of video, and goes back to video when you plug in.
- It plays 160p by default, where a stream has it (the lowest it has, where it hasn't), and up to 1080p60 if you ask.
  A stream that has nothing as low as you've asked (Twitch doesn't make the lower ones for every channel) plays the
  lowest it has. While your PC stays busy, or the stream keeps stalling, it steps down, a very small light shows on
  the set, and the remote says why. The network can lower it too, by itself.
- A muted set's sound isn't played at all, not even silently: it's left out of what the player's given, which takes a
  third off what the set costs your processor. Unmuting brings it back in a moment.
- An ad break that Twitch puts in a stream plays like the rest of it.
- Pictures can stand in for video, only when RAM or VRAM is low (the usual), until you click a set, always, or never.
  Pictures need no Streamlink, and show on battery whatever you've chosen.
- If Windows' Media Engine can't play a stream, Windows' older player does, which costs more: a small blue light shows
  in the set's top right corner, and the remote says so.
- When Windows turns the display off, muted sets stop streaming and keep their last picture, and pick up again a few
  seconds after it's back. A set with its sound on keeps playing, as sound only. The console carries on as it was.
- A TwaTV's sound comes up over a second or so and goes down in about half of one, never all at once.

The player is `pms-twatch.exe`, one process for all your sets. It fetches each stream's playlists and video itself and
has Windows' Media Engine decode them on its own graphics device, and puts every set's picture up at the same moment,
which is far less work for Windows than each at its own. A stream the Media Engine can't play gets a player of its
own.

The video never touches a window: frames are scaled down on the GPU and shown by Explorer straight from there, or
handed over in shared memory, like the console's.

## Making way for everything else

- The streams make way for what you're doing. With a game in front, or anything else that draws a lot, and the PC busy
  with it, the players, the TVs' drawing and Twaterama go second to it on your processor and your graphics card, which
  you wouldn't see on them. If that isn't enough (video memory fills up, or your processors stay busy), the streams
  drop to their smallest at 15 frames a second, 30 where you see them big, and muted ones nobody can see stop. It's
  all back as it was about 20 seconds after the PC has room again, or at once when you come back to Twaterama.
  Settings can have a game make no difference.
- When memory's nearly gone (90% of RAM in use or committed, or 92% of a card's own video memory), the players are
  evicted, and each set says so, under a very sad little TV. With RAM low the console goes too, unless it's been
  played since it last started: closing that could lose a game, so it stays until it's restarted, and a notification
  says so. It doesn't use the GPU, so VRAM is nothing to it. Everything comes back by itself once things have been
  fine for a minute.

## Twaterama

Twaterama shows every TwaTV that's playing big, over everything, and the TVs with them (a TV's channel 4:3, with the
set itself small in the corner): they fly up out of the taskbar while the rest of the screen fades to black, into a
dark room, the one you picked with its sound on: in a mosaic that covers the screen edge to edge at first (the one you
picked the biggest, where they can't all be one size).

Tab sees them another way: floating, in a row, or in a grid (Settings says which it opens as). The arrow keys or the
mouse wheel go along them, Enter or a click fills the screen with one, and Esc goes back.

Right-click a TV and its remote comes up there, to change the channel with; right-click a TwaTV and a card says who's
on, what they're playing, and how it's coming in: its quality, why it's lower than it could be, and what's decoding
it.

Go to another window (Alt+Tab, say), or press M, and it's minimized: the TVs fly home, everything in it keeps playing,
and it's back at once from its button on the taskbar. Leave it, and the taskbar's streams just carry on.

Other displays show the ones either side of it. Every set keeps playing, a set that goes off leaves, and one that
comes on joins.

Moving the mouse brings up a bar with the views, whether every live favorite's to play, and the ways out, and beside
it how many of your favorites are live, how fast the video's coming, in megabytes a second, and how many streams are
decoded in hardware (your graphics card) and in software (your processor).

There's room for 32 at once (Settings can make it fewer): your graphics card decodes as many as it can, and your
processor the rest. Each stream plays as well as its size on your display needs, from Twaterama's quality up, the one
you picked a step better, and drops below it only while your PC or your connection can't keep it up.

It opens from a TwaTV's remote, a double click on a TwaTV or a TV, keys of your own from anywhere (Settings > Twatch
TV; there are none at first, as every other program would lose them), and `pms twaterama`.

While it's open, the streams play at 720p60, or what Settings says, and go back as you leave.

It's `pms-twaterama.exe`, a sandboxed program of its own, shown the pictures the player and the TVs draw, so no video
goes through it.
