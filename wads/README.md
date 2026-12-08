# Game data

`pms/src/wads.rs` and `pms/src/rock.rs` fetch what a TV's console can play, only when someone asks in Settings, and keep it only
if its SHA-256 is exactly what's expected. None of it is in this repository or in the installer.

- **Freedoom** comes from its own release, <https://github.com/freedoom/freedoom/releases>. It's free content under the 3-clause
  BSD licence, which is kept beside it.
- **The Doom shareware episode** comes unmodified from Debian's archive (`doom-wad-shareware`), once its licence has been read.
- **ROCK's data** is the `Data` of the 3.0.1 release of Iliyas Jorio's port of Pangea Software's Cro-Mag Rally,
  <https://github.com/jorio/CroMagRally/releases>, unmodified, once its licence has been read. Only its `Data` and its licence are
  kept, never its program.

`doom-shareware-license.txt` here is id Software's licence for that episode, as it came with it, which the settings show first.
`cro-mag-rally-license.txt` is the port's licence, Creative Commons Attribution-NonCommercial-ShareAlike 4.0, as its release has it
(`License.txt`) and its repository (`LICENSE.md`), which the settings show first too.

Neither Freedoom nor PimpMyShell is affiliated with id Software, Bethesda or Microsoft, and "Doom" is their trademark. Cro-Mag
Rally © 2000 Pangea Software, Inc.; Cro-Mag Rally is a trademark of Pangea Software, Inc. PimpMyShell isn't affiliated with or
endorsed by Pangea Software or Iliyas Jorio.
