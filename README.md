<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/dossier-wordmark.png">
    <img src="docs/dossier-wordmark-light.png" width="252" alt="Dossier">
  </picture>
</h1>

<p align="center">
  <strong>English</strong> | <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  An osu! desktop companion for watching replays, exporting videos, building mappools and playing 1v1 duels.
</p>

<p align="center">
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/v/release/NaumRedlo/Dossier?include_prereleases&style=flat-square&label=release&labelColor=18181b&color=d94a4a" alt="Latest release"></a>
  <a href="https://github.com/NaumRedlo/Dossier/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/NaumRedlo/Dossier/ci.yml?branch=continuum&style=flat-square&label=build&labelColor=18181b" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-27272a?style=flat-square&labelColor=18181b" alt="Windows | macOS | Linux">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/NaumRedlo/Dossier?style=flat-square&labelColor=18181b&color=27272a" alt="MIT license"></a>
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/downloads/NaumRedlo/Dossier/total?style=flat-square&label=downloads&labelColor=18181b&color=27272a" alt="Downloads"></a>
</p>

<p align="center">
  <a href="https://github.com/NaumRedlo/Dossier/releases"><strong>Download latest release</strong></a> |
  <a href="#what-dossier-does">What Dossier does</a> |
  <a href="#run-dossier">Run Dossier</a> |
  <a href="#build-from-source">Build from source</a> |
  <a href="docs/README.md">Documentation</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screens/astral-quantization.png">
    <img src="docs/screens/astral-quantization.webp" width="880" alt="Dossier follows Welter's cursor on the OKSY difficulty of Astral Quantization, updating the combo and hit judgements.">
  </picture>
  <br>
  <em>Rendered directly from the replay file by Dossier's own engine.</em>
</p>

## What Dossier does

Dossier reads your local osu!stable and osu!lazer installations, simulates plays from `.osr` and `.osu` files, and pairs that engine with desktop tools for mappoolers and players.

### Replays and video export

Open a local replay, watch it with your own skin and hit sounds, inspect accuracy and hit counts, export an MP4 clip, or send a rendered video to another Dossier player. The engine can also pick highlight moments automatically (`exhibit`).

<p align="center">
  <a href="docs/screens/replay-library.jpg">
    <img src="docs/screens/replay-library.jpg" width="820" alt="Dossier replay library showing a list of local replays on the left and accuracy, PP, combo and hit counts on the right.">
  </a>
</p>

Read more: [How highlights are selected](docs/exhibit.md)

### Mappools and collections

Assemble pools from your local song library, beatmap links, in-game collections, or slot suggestions from Kamerton. Create custom slot categories with your own colours, drag maps between slots, publish pools or collections publicly, privately or on a schedule under a short code, export PNG pool cards or `.pool` files, and write collections straight to osu!'s `collection.db` (with an automatic backup first).

| Pool overview | Pool editor |
| --- | --- |
| [![Pool overview with mod spectrum, star ratings and slot cards](docs/screens/pool-detail.jpg)](docs/screens/pool-detail.jpg) | [![Pool editor with slot list, drag reordering and slot inspector](docs/screens/pool-editor.jpg)](docs/screens/pool-editor.jpg) |

Read more: [Catalogue rules for reviewers (Русский)](docs/pooling-rules.md)

### 1v1 duels and live spectating

Challenge another player directly or join the Glicko-2 rated queue in osu!standard. Dossier generates a nine-map pool for the match, runs the ban and pick draft, handles Bancho rooms for osu!stable and official realtime rooms for osu!lazer, and lets spectators watch both playfields side by side.

| Draft: bans and picks | Live duel spectator view |
| --- | --- |
| [![Captains ban and pick from a nine-map duel pool](docs/screens/duel-draft.jpg)](docs/screens/duel-draft.jpg) | [![Two playfields in the duel spectator view](docs/screens/duel-watch.jpg)](docs/screens/duel-watch.jpg) |

Read more: [Duel rules and room flow](docs/duels.md)

### Community and Witness

- **Community and Telegram.** Sign in with osu! to share clips, browse player dossiers and publish pools. Linking Telegram connects Dossier with the [1984 bot](https://github.com/NaumRedlo/1984) for match notices and chat commands.
- **Witness.** A separate read-only helper (`witness.exe`) watches live osu!stable memory without writing, injecting or sending input. It saves live plays (fails included) as replays and feeds an experimental live overlay. [What Witness reads](docs/witness.md)

*Desktop previews above use sample data. Click any screenshot to open the full-size image.*

## Run Dossier

Download the archive for your platform from [Releases](https://github.com/NaumRedlo/Dossier/releases), unpack it, and open the app.

| System | Archive suffix | Launch file |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | `dossier.exe` |
| macOS (Apple silicon, 11+) | `macos-arm64.zip` | `Dossier.app` |
| macOS (Intel, 11+) | `macos-x64.zip` | `Dossier.app` |
| Linux x64 | `linux-x64.zip` | `dossier` |

First-time setup:

1. Point Dossier to your osu!stable or osu!lazer folder in Settings to index local maps, skins and replays.
2. For MP4 export, Dossier can download a pinned, SHA-256-verified FFmpeg build automatically inside the app, or use an existing `ffmpeg` on your `PATH`.
3. Switch between English and Russian or Classic and Winter themes in Settings at any time.

## Engine accuracy

An `.osr` file stores cursor samples, key presses and final totals, not per-object results. Dossier parses the matching `.osu` beatmap alongside the replay to reconstruct every judgement, including slider ticks, reverses and tails, then drives both the frame renderer and hit-sound mixer from those verdicts.

In the October 2026 corpus check, the engine reproduced both hit counts and maximum combo for **181 of 191** unique replays. Across the 187 plays with a score comparison, **186** landed within 0.5% of the recorded score (largest difference: 0.57%).

See [Measurements and reproduction steps](docs/corpus-status.md) and [Known differences from stable](docs/stable-fidelity.md).

## Build from source

Requires a stable Rust toolchain. On Debian or Ubuntu, install `libasound2-dev` for desktop audio.

```sh
cargo run --locked --release --manifest-path native/Cargo.toml --bin dossier
```

The CLI tools live in the root workspace. Reading a replay header requires only the `.osr` file:

```sh
cargo run --locked --release -p dossier-cli -- inspect "path/to/replay.osr"
```

<details>
<summary>CLI commands for analysis and rendering</summary>

```
dossier assay   [OPTIONS] <map.osu>           star rating and pp of a map, with mods and a play
dossier inspect [--json] <replay.osr>...      read the replay header alone, no beatmap needed
dossier judge   [OPTIONS] <replay.osr>...     judge a replay and compare with its header
dossier corpus  [OPTIONS] <replay.osr>...     check a folder of replays against expectations
dossier sliders [OPTIONS] <replay.osr>...     break slider verdicts down by part
dossier errors  [OPTIONS] <replay.osr>...     inspect hit timing around the windows
dossier score   [OPTIONS] <replay.osr>...     break score calculation down term by term
dossier health  [OPTIONS] <replay.osr>...     check where HP drain would fail the play
dossier debug   [OPTIONS] --from <ms> --to <ms> <replay.osr>   step through one span, object by object
dossier frame   [OPTIONS] --at <ms> <replay.osr>               render a single frame to PNG
dossier video   [OPTIONS] <replay.osr>        render the full play to MP4
dossier exhibit [OPTIONS] <replay.osr>        pick and optionally render highlight moments
dossier sounds  [OPTIONS] [-o kit.wav]        audition a hit-sound kit
dossier skin    [OPTIONS] -o <folder>         export the built-in skin for osu!
```

</details>

<details>
<summary>Workspace crates and desktop source</summary>

| Path | Role |
| --- | --- |
| [crates/dossier-replay](crates/dossier-replay) | `.osr` parser: compressed cursor frames, key presses and header metadata |
| [crates/dossier-beatmap](crates/dossier-beatmap) | `.osu` and `.osz` parser: hit objects, timing points, slider curves and storyboards |
| [crates/dossier-sim](crates/dossier-sim) | Replay simulation against a beatmap, producing per-object verdicts |
| [crates/dossier-assay](crates/dossier-assay) | Star rating and pp calculation following osu!'s difficulty and performance models |
| [crates/dossier-render](crates/dossier-render) | Frame renderer: skins, cursor, sliders, judgements and HUD |
| [crates/dossier-audio](crates/dossier-audio) | Audio mixer for song playback and hit sounds |
| [crates/dossier-produce](crates/dossier-produce) | End-to-end video pipeline: locating maps and skins, drawing frames and encoding |
| [crates/dossier-exhibit](crates/dossier-exhibit) | Highlight selection from simulated play events |
| [crates/dossier-cli](crates/dossier-cli) | The `dossier` command-line binary |
| [crates/dossier-witness](crates/dossier-witness) | Read-only memory reader for live osu!stable sessions |
| [crates/dossier-witness-overlay](crates/dossier-witness-overlay) | Windows overlay process driven by Witness |
| [crates/dossier-overlay](crates/dossier-overlay) | Protocol messages and live value rules between Witness and overlays |
| [crates/dossier-hud](crates/dossier-hud) | Layout and drawing for live overlay plates |
| [native/](native/) | The desktop application built with iced and linked to the engine crates |
| [tools/](tools/) | Corpus runner, danser reference harness, design preview script and utilities |

</details>

## Licence and credits

Dossier's own code is released under the **MIT** licence. See [LICENSE](LICENSE).

Third-party assets included in this repository keep their respective licences:

- **Typefaces:** Varela Round, Commissioner, IBM Plex Mono, M PLUS Rounded 1c and JetBrains Mono under the SIL Open Font License 1.1 (licence texts live beside each font in `assets/fonts/`).
- **Icons and marks:** platform logos from Simple Icons (CC0 1.0), country flags from flag-icons (MIT) and interface glyphs from Lucide (ISC), each credited in `native/assets/`.
