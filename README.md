<div align="center">
  <img src="assets/art/app-icon.png" width="120" alt="">
  <h1>Keeper</h1>
  <p><em>by Umoja Ark</em></p>
  <p><strong>A personal assistant you talk to, whose memory lives on your own OriginTrail DKG node.</strong></p>
</div>

Keeper is a desktop app with a 3D character you can speak to. Everything it learns about you,
everything you talk about and everything it does is a **Knowledge Asset in a private Context Graph on
your own DKG node**, and every answer is made from **SPARQL queries over that graph**, which the app
shows you. There is no other database.

## What it does

- **Remembers you, on your DKG.** Facts, conversations, actions and reminders are Knowledge Assets in your node's private working memory. You can have several keepers, each with its own graph. Nothing is shared or published.
- **Forgets when you ask.** "Forget that" or the Forget button removes a fact, the chat that taught it (where Keeper knows which one; otherwise it says an older chat may still mention it) and any answer that quoted it; if the memory node can't be reached, nothing forgotten is shown and the erase is finished later (Settings, health).
- **Thinks with the engine you choose, switchable any time.** Claude Code, Codex or the Gemini CLI with your own subscription, the Hermes agent guarded by [Agent Blackbox](https://github.com/famousamos-chillzone/agent-blackbox), a local model through Ollama, or the built-in mind that needs no model. Say "switch your brain to Claude" or change it in Settings.
- **Acts on your computer, when you allow it.** Agent engines can run commands and work with your files; every tool call is recorded on your graph, so "what did you do?" is a query.
- **Talks.** On-device speech recognition, the Mac's voices or ElevenLabs, a mouth that moves with the words, an always-listening wake word if you want it.
- **Feels alive.** A robot (the default), a puppy, an owl and more; its eyes follow your pointer; click it and it answers, stroke its head and it enjoys it.
- **Goes with you.** Scan a QR code and talk to it from your phone on the same Wi-Fi.
- **Keeps itself current.** Signed automatic updates on macOS from this repository's releases.
- **Tells you when something is wrong.** Settings has a health list (the memory node, writes waiting, the mind, voice, the calendar, spending) with a fix where Keeper has one, and a support report you can copy. Settings it can't read are kept aside, never overwritten.

## Install

Download the latest `.dmg` from [Releases](../../releases), open it and drag Keeper into Applications.
Releases carry macOS builds only, for Apple silicon and Intel. Windows and Linux builds are not built yet.
Voice is macOS only.
On first run it finds your DKG node (or installs one), creates your memory graph and introduces your assistant.

## Build from source

```bash
npm install
npm run voice        # the Swift voice helper (macOS)
npm run app:build    # → src-tauri/target/release/bundle/{macos,dmg}
npm run check        # typecheck + tests (Rust and TypeScript, including structure guards)
bash scripts/check.sh  # everything npm run check does, plus the release scripts' own tests
```

Releases (maintainers): `bash scripts/release.sh` runs the release gates, then tags and pushes the version. Then `bash scripts/release-mac.sh` on the build Mac builds, signs and publishes the Mac builds. No release is built on GitHub: its workflow only runs the checks, on Linux ([docs/RELEASING.md](docs/RELEASING.md)).

See [ARCHITECTURE.md](ARCHITECTURE.md) for the module map and [docs/SECURITY_LOG.md](docs/SECURITY_LOG.md) for the security design.

## Licence

MIT for the code. The Umoja Ark name and mark are trademarks of Tracverse L.L.C. (see [LICENSE](LICENSE)).
