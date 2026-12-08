# ROCK

ROCK is Cro-Mag Rally © 2000 Pangea Software, Inc., ported by Iliyas Jorio, under CC BY-NC-SA 4.0. Cro-Mag Rally is a
trademark of Pangea Software, Inc. Not affiliated with or endorsed by either.

ROCK is the PIMPBOX's second game: `pms-rock.exe`, which the console (`pms-pimpbox.exe`) starts and plays on a TV in the
taskbar. It's Iliyas Jorio's port of Pangea Software's Cro-Mag Rally, changed to run hidden and sandboxed, with no SDL, and
to speak the console's interface. This folder holds those changes and what's needed to build it; the game's own source
isn't kept here, but fetched at the commits below when it's built.

**This folder is the one part of PimpMyShell under neither its MIT License nor the GPL of the PIMPBOX around it.** Everything
in it, and `pms-rock.exe`, is under the **Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International Public
License** (CC BY-NC-SA 4.0), as the game is: `LICENSE.md` beside this, installed as `pms-rock-LICENSE.md`, and
<https://creativecommons.org/licenses/by-nc-sa/4.0/>.

## Where it comes from

- **Cro-Mag Rally**, the port: <https://github.com/jorio/CroMagRally>, at commit
  `370fc175466d6ced3612afb7b171c958cb6b76e1` (master, 2025-08-26, "Improved Atlantis-specific CPU behaviour"; version 3.0.2,
  not yet released there). Its copyright notice, as its build has it: "© 2000 Pangea Software, Inc., © 2025 Iliyas Jorio."
  Its legal information, as its README gives it:

  > Cro-Mag Rally © 2000 Pangea Software, Inc. Cro-Mag Rally is a trademark of Pangea Software, Inc. This version was made
  > and re-released here (https://github.com/jorio/CroMagRally) under permission from Pangea Software, Inc.
  >
  > This version is licensed under CC-BY-NC SA 4.0.

  The port is itself a modification of Pangea Software's game, by Iliyas Jorio: see its README and CHANGELOG.
- **Pomme**, the port's Mac Toolbox: <https://github.com/jorio/Pomme>, at commit `69ee58bd06d4e9ab76b472c15ca5b6e06672be73`
  (the port's submodule). MIT, with parts under other licences: below.
- **SDL 3.2.8's headers** (zlib), from <https://github.com/libsdl-org/SDL/releases/download/release-3.2.8/SDL3-devel-3.2.8-VC.zip>:
  ROCK's stand-in for SDL is written against them, and nothing of SDL's is built into it.

`cargo xtask rock` (and `build`, which ROCK is part of) fetches each by its address, checks it against its length and SHA-256,
and what's unpacked of it against a hash of its own (GitHub may pack the same files again, differently); applies the patches
below, each only where Git's blob ids in it say the file is just as the patch expects (`xtask/src/rock.rs`); builds it with
CMake and Visual Studio's compiler; and checks the exe imports only what it should and has ASLR, DEP and Control Flow Guard.

## What's changed

Changes © 2026 bungholesurfers (PimpMyShell's author), under CC BY-NC-SA 4.0, as ShareAlike asks of anything adapted from
the game. The changes to Pomme are under the same licence, as the rest of ROCK's (Pomme itself is MIT).

**Patches to the game** (`patches/game`, in order; each says what it does and why):

1. `CMakeLists.txt`: an option, `PIMPBOX`, that builds ROCK: SDL's package is our stand-in, `PimpBox/Boot.cpp` takes the
   place of `Source/Boot.cpp`, Pomme has no shell and silent sound decoders, the exe is `pms-rock.exe` with a version
   resource of its own and no icon, and no data or DLLs are copied beside it. Visual Studio builds everything of it with
   Control Flow Guard, and leaves out of the exe what nothing calls.
2. `Source/System/Main.c`, `Misc.c`: the console hears when a race begins (`pms-rock: racing`), and a game that's resting
   waits there; the game's fatal alert ends it with 1, not 0.
3. `Source/Headers/file.h`, `Source/System/Main.c`: `--attract`, the self-running demo again and again, from the first
   second, on any of the eight race tracks, ten cars and six skins, saying `attract: shown <n>` after each; `--seed`.
4. `Source/Headers/file.h`, `Source/System/Sound.c`: silent, so no song is loaded (`--with-music` would).
5. `Source/3D/OGL_Support.c`, `MetaObjects.c`, `Source/Headers/ogl_support.h`, `Source/System/File.c`,
   `Source/Terrain/Terrain.c`: drawing with OpenGL 1.1 too, for Microsoft's software renderer (GDI Generic), where a PC has
   no OpenGL driver: 16-bit textures made 32-bit, textures resampled to powers of two, `GL_CLAMP` for `GL_CLAMP_TO_EDGE`.
6. `Source/Screens/MiscScreens.c`: the help screen's small print names OpenGL's version and vendor, not the graphics card
   (GL_RENDERER) or its driver's version.
7. `Source/Terrain/Checkpoints.c`, `Source/Player/Player_Weapons.c`, `Source/System/Main.c`: for the PIMPBOX's achievements,
   what the first player at the keys does in a race of their own or the tournament's is said on stderr ("pms-rock: event
   ..."): each lap, a race finished and its place, a weapon used, the wrong way, an age of the tournament conquered and the
   tournament won. Never the self-running demo, a computer's car, or a race a cheat's keys were pressed in.

**Patches to Pomme** (`patches/pomme`):

1. `src/Platform/Windows/PommeWindows.cpp`, `.h`: preferences in a folder the game is given (the one its sandbox may
   write); with `POMME_NO_SHELL`, nothing of shell32 or ole32, and no beep.
2. `CMakeLists.txt`, `src/SoundFormats/SilentDecoders.cpp` (new): with `POMME_SILENT_DECODERS`, IMA4 and MACE decode to
   silence, and Pomme's `IMA4.cpp` and `MACE.cpp` (derived from FFmpeg, LGPL 2.1) aren't built. ROCK plays no sound, so
   nothing under the LGPL is in it. A ROCK that plays sound would want them back, and the LGPL's terms with them.

**New** (`PimpBox`, the platform layer, written for ROCK; `Boot.cpp` is based on the port's `Source/Boot.cpp`, © 2025 Iliyas
Jorio):

- `sdl_stand_in.c`: the 80-odd SDL functions the game and Pomme call. A hidden window, never shown, for an OpenGL context:
  the graphics card's, drawing 640x400 into a framebuffer object, read back through two pixel-pack buffers, or without
  either where the card's OpenGL hasn't got them (or they give nothing back); or Microsoft's software OpenGL at 320x200
  where that's all there is. Paced at 30 frames a second. The keyboard as the console says it. No sound device, gamepads,
  mouse or message boxes.
- `link.c`: the console's interface, as the console documents it (the PIMPBOX's games interface: its pictures in shared
  memory, what's done at its window on stdin, Rest and Wake, its words on stderr).
- `Boot.cpp`: the start (`--data`, `--save`, `--pictures`, `--attract`, `--seed`, `--gl`, and `--dev-*` switches for trying
  each way it draws), `pimpbox.h`, `rock.rc.in`, and
  `cmake/SDL3Config.cmake`, which puts the stand-in where SDL's package would be.

## How it stands beside PimpMyShell

- `pms-rock.exe` is a program of its own. It contains the game, these changes, Pomme and the two small libraries noted
  below, and **nothing of PimpMyShell's** (MIT) **or the PIMPBOX's** (GPL): no code of theirs is linked or included in it,
  and none of it in them. The console starts it and the two share a block of memory (its pictures) and a pipe (what's done
  at the console's window, and what the game says), as separate programs do.
- `PimpBox/link.c` was written from the interface's description, not from the console's code (`pms-pimpbox/poom/src/link.rs`,
  GPL), whose author, PimpMyShell's, documented the interface for this.
- `xtask/src/rock.rs` (MIT, PimpMyShell's) only fetches, patches and builds ROCK: a build tool, not part of the game.
- **No game data comes with PimpMyShell.** The data is the port's 3.0.1 release's, fetched from the port's own releases when
  you ask in the PIMPBOX's settings, under the same licence.
- **NonCommercial**: PimpMyShell is free of charge. Whoever passes ROCK on, with PimpMyShell or without, may do so only for
  non-commercial purposes, whatever the MIT License lets them do with the rest of PimpMyShell; and must keep this notice and
  the licence with it.
- **Trademarks**: the licence grants none (its section 2(b)(2)), so the game is called ROCK in PimpMyShell, and "Cro-Mag
  Rally" appears only to say what ROCK is.
- **No warranties**: the game and these changes are offered as-is, as the licence's section 5 says.

## The libraries in it, and their notices

**Pomme**: built without its graphics, input, MP3, QD3D and video parts, and without the FFmpeg-derived decoders (above).
Of the parts its licence lists, `cmixer.cpp` is built; Quesa's maths, `filesystem_implementation.hpp`,
`span_implementation.hpp` and `minimp3.h` aren't (no QD3D, no MP3, and the compiler's C++20 has its own filesystem and span).

> Copyright (c) 2020 Iliyas Jorio
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

**cmixer**, by rxi (in Pomme, as `cmixer.cpp`, changed there):

> Copyright (c) 2017 rxi
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to
> deal in the Software without restriction, including without limitation the
> rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
> sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in
> all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
> FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
> IN THE SOFTWARE.

**stb_image**, by Sean Barrett (in the game's source), under the second of the two licences it offers: public domain
(www.unlicense.org).

**SDL's headers**: zlib, "Copyright (C) 1997-2025 Sam Lantinga"; headers only, for the types and numbers the game and the
stand-in use.
