# Releasing Keeper

Keeper updates itself from this repository's GitHub releases: every installed copy reads
`https://github.com/tracverse-development/keeper/releases/latest/download/latest.json`
(`plugins.updater.endpoints` in `src-tauri/tauri.conf.json`) and installs only bundles signed with the
updater key whose public half is `plugins.updater.pubkey`.

## Release a version (in-house: no release is built on GitHub's runners, which only run the checks)

Founder, 2026-11-25: every build and test runs in-house (this Mac, the tart VMs, DigitalOcean
droplets); GitHub CI runs only the basic Linux checks on push (`.github/workflows/check.yml`).

1. Raise the version in all three places, identically: `src-tauri/tauri.conf.json`, `package.json`,
   `src-tauri/Cargo.toml` (then `cargo check` so `Cargo.lock` follows). Commit and push to `main`.
   Before tagging, `scripts/release.sh` runs `scripts/proof.sh`: every memory test for real against this Mac's memory node, in a
   sub-graph (the shape real memory has), on scratch graphs. A failure, or no node, stops the release (FIX-0026: 0.10.0 shipped
   unable to read a keeper's level because no test ran in that shape). It then runs `scripts/bench/smoke.sh`: a test copy of the
   real app (its own folder and memory) is sent real messages through its test link and every reply is checked,
   then the same through a real mind (the build Mac's Claude Code sign-in, made-up messages only; `KEEPER_NO_MODEL=1`
   skips it on purpose). The proof and the smoke refuse to start on a busy computer (`scripts/bench/load.py`: a 1-minute
   load average over twice the cores, after waiting up to 10 minutes for it to fall, `KEEPER_LOAD_WAIT` seconds; `KEEPER_ALLOW_LOAD=1` runs anyway, and its timeouts then read like a broken
   Keeper), and the proof's tests keep their small files in a scratch home, never this Mac's real Keeper folder (FIX-0090).
2. Run `bash scripts/release.sh`: it checks the three versions agree, the tree is clean, the tag is new and the commit is on
   `origin/main`, runs the gates of step 1, then tags `vX.Y.Z` and pushes the tag. It builds nothing.
3. On the build Mac, with the tag checked out: `bash scripts/release-mac.sh`. It builds Apple silicon and
   Intel (voice helper included), signs the updater archives with `~/.tauri/umoja-desk-updater.key`,
   creates the draft release if needed, uploads the `.dmg`, `.app.tar.gz` and `.sig` files, merges both
   Macs into the draft's `latest.json` (the `darwin-<arch>` and `darwin-<arch>-app` entries both name
   the new build), checks the platforms in `REQUIRE` are signed, and publishes. With `NO_PUBLISH=1` it
   does everything but publish, leaving the release a draft to check on GitHub first.
4. Prove it: an installed older copy in a fresh VM updates itself:
   `bash scripts/update-proof.sh <previous> <new>` clones the test VM, wipes Keeper from it, installs the
   previous release from GitHub, opens it, and passes only when it has replaced itself with the new one
   (0.11.1 → 0.11.2 took about 10 s). It deletes its VM copy at the end.
5. Release notes are the version's CHANGELOG.md entry: write it before raising the version
   (`scripts/changelog.py --check <version>` is run by release.sh, and the suite fails without it).

Linux and Windows: built in-house on a VM or droplet (Windows cross-built from Linux with
cargo-xwin) once that build host exists; until then a release carries the Mac builds, and Linux and
Windows copies stay on their last version (founder decision pending, docs/plans/ten-rounds.md).

What each platform gets: macOS `Keeper_X.Y.Z_<arch>.dmg` (+ the `.app.tar.gz` updater archive). Once the in-house
Windows and Linux build exists, Windows will get `Keeper_X.Y.Z_x64-setup.exe` (NSIS, also the updater bundle) and
`Keeper_X.Y.Z_x64_en-US.msi`, and Linux `Keeper_X.Y.Z_amd64.AppImage` (also the updater bundle) and `.deb`.

### From this Mac only (the old path)

`LOCAL=1 bash scripts/release.sh "What changed"` builds the macOS bundle here and publishes a release
whose `latest.json` lists only this Mac's architecture. `SKIP_BUILD=1` publishes the build already in
`src-tauri/target`. It skips the gates and replaces the feed with one naming only this Mac's architecture, so
the other Mac's copies stop finding updates: use `release-mac.sh` instead.

## The signing key

`scripts/release-mac.sh` signs the updater archives on the build Mac. Nothing signs on GitHub today; these
repository secrets were set for a GitHub build that has since been removed, and stay only so one can return
(run by a maintainer, signed in to `gh` as Tracverse-Development):

```bash
export GH_TOKEN="$(gh auth token -u Tracverse-Development)"
gh secret set TAURI_SIGNING_PRIVATE_KEY --repo tracverse-development/keeper < ~/.tauri/umoja-desk-updater.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo tracverse-development/keeper --body ""
```

The key has no password, so the password secret is empty. The private key lives at
`~/.tauri/umoja-desk-updater.key`; its backup is in umoja-ark's `/secure` folder. Losing it means installed
copies can never update again (they trust only this key), so restore it from `/secure`, never make a new one.

## Configuration

`src-tauri/tauri.conf.json` is platform-neutral. Tauri merges the platform file on top when building:
`tauri.macos.conf.json` (targets `app` + `dmg`, the `keeper-voice` sidecar), `tauri.windows.conf.json`
(`nsis` + `msi`), `tauri.linux.conf.json` (`appimage` + `deb`). The voice helper is macOS-only, so only the
macOS file names it; `scripts/build-voice-helper.sh [<target triple>]` builds it before a macOS build.
