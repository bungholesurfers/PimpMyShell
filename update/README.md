# The updater's pointer

`stable.txt` holds the tag of the release PimpMyShell's updater moves copies to. It's read from the `main` branch
(`https://raw.githubusercontent.com/bungholesurfers/PimpMyShell/main/update/stable.txt`, see `pms/src/update.rs`), and
when it names a version newer than a copy's own, that copy fetches the release's signed `pms-update.json`, then its
installer.

To roll a release out:

1. Push its tag; the release workflow builds it and drafts the release, with `pms-update.json` and its signature
   (the workflow needs the secret `PMS_UPDATE_KEY` for that; `installer/INSTALLER.md` says how to make it).
2. Before it's installed anywhere, the draft will do: `cargo xtask approve --check 0.1.1`. It looks whether GitHub vouches that it
   built the installer and the portable zip of the commit the tag is on your own PC, and leaves the installer it looked at in
   `target/checked`. It needs no key. If it says no, don't install the release: what's in it may be somebody else's.
3. Publish the release, and try it, with the installer from `target/checked`.
4. When you're happy with it, approve it to install itself where that's switched on, if it's to
   (`cargo xtask approve 0.1.1 KEY_FILE`, which writes `v0.1.1.sig` here; `installer/INSTALLER.md` has the key). It has to be
   the installed copy you've tried: that's compared with the release, byte by byte. One that GitHub doesn't vouch for can't be
   approved. Keep the key's file off the PC, on a USB stick, till the moment of signing. Once the `.sig` is on `main` it counts for the
   latest channel, whatever `stable.txt` says, and for good.
5. Put its tag here (`v0.1.1`, say) and push, with the `.sig` if there is one. Without it, the version is offered and
   installs once it's clicked.

A `.sig` can hold several keys' signatures, one a line, for when the approval key is changed for another. The new key's public half
goes in `APPROVAL_KEYS` (`pms/src/signing.rs`), and the first version that has it is approved with both: `cargo xtask approve` with
the new key's file, then again with the old one's. Copies that know only the old key take it by that one's signature. The same goes
for every version after it, for as long as there are such copies.

Setting an older tag holds updates back. Updates by themselves never move anyone backwards: only a version newer than
a copy's own is offered. (The settings' *Reinstall stable* can install an older stable, on request.)