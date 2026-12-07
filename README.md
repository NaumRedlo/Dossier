<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/dossier-wordmark.png">
    <img src="docs/dossier-wordmark-light.png" width="252" alt="Dossier">
  </picture>
</h1>
<p align="center">
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/v/release/NaumRedlo/Dossier?include_prereleases&style=flat-square&label=release&labelColor=18181b&color=d94a4a" alt="Latest release"></a>
  <a href="https://github.com/NaumRedlo/Dossier/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/NaumRedlo/Dossier/ci.yml?branch=continuum&style=flat-square&label=build&labelColor=18181b" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-27272a?style=flat-square&labelColor=18181b" alt="Windows | macOS | Linux">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/NaumRedlo/Dossier?style=flat-square&labelColor=18181b&color=27272a" alt="MIT license"></a>
  <a href="https://github.com/NaumRedlo/Dossier/releases"><img src="https://img.shields.io/github/downloads/NaumRedlo/Dossier/total?style=flat-square&label=downloads&labelColor=18181b&color=27272a" alt="Downloads"></a>
</p>
<p align="center">An osu! desktop companion for watching replays, rendering videos and building tournament pools.</p>
<p align="center"><a href="https://github.com/NaumRedlo/Dossier/releases"><strong>Download Dossier</strong></a> · <a href="#build-from-source">Build from source</a> · <a href="docs/README.md">Documentation</a></p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screens/astral-quantization.png">
    <img src="docs/screens/astral-quantization.webp" width="880" alt="Dossier follows Welter’s cursor on the OKSY difficulty of Astral Quantization, updating the combo and hit judgements.">
  </picture>
  <br>
  <em>Rendered from the replay by Dossier.</em>
</p>

## Run Dossier

Download the ZIP for your machine from [Releases](https://github.com/NaumRedlo/Dossier/releases), extract it, then open the application.

| System | Archive suffix | Open |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | `dossier.exe` |
| macOS · Apple silicon | `macos-arm64.zip` | `Dossier.app` |
| macOS · Intel | `macos-x64.zip` | `Dossier.app` |
| Linux x64 | `linux-x64.zip` | `dossier` |

Add your osu! game folder to find local replays. For MP4 export, install FFmpeg and make sure `ffmpeg` is on your path. The interface is available in English and Russian.

## From the draft to the round

| Pick the map | Watch both players |
| --- | --- |
| [![Captains ban and pick from a nine-map duel pool](docs/screens/duel-draft.jpg)](docs/screens/duel-draft.jpg) | [![Two playfields in the duel spectator view](docs/screens/duel-watch.jpg)](docs/screens/duel-watch.jpg) |

The desktop previews use sample players. Open either image for the full-size view.

## In the app

- **Replays and video.** Watch a play with your skin, hear the hit sounds, export a video or send it to another Dossier player. [Replay library](docs/screens/replay-library.jpg) · [How highlights are selected](docs/exhibit.md)
- **Pools and collections.** Import beatmap links, IDs or game collections. Arrange maps by slot, publish a pool under a short code or export it as a collection. [Pool editor](docs/screens/pool-editor.jpg) · [Catalogue guide for reviewers (Русский)](docs/pooling-rules.md)
- **Duels.** Challenge another player or join the rated queue, then ban and pick maps from the generated pool. [Duel rules](docs/duels.md)
- **Community.** Sign in with osu! to share videos and follow other players. Link Telegram for chat integration with the [1984 bot](https://github.com/NaumRedlo/1984).
- **Witness.** Follow a live osu!stable play, keep its replay and display an experimental overlay. [What Witness reads](docs/witness.md)

## Build from source

With a stable Rust toolchain installed, launch the desktop app from the repository root. On Debian or Ubuntu, install `libasound2-dev` for desktop audio.

```sh
cargo run --locked --release --manifest-path native/Cargo.toml --bin dossier
```

The command-line tools live in the root workspace. To read a replay header, you only need the replay file.

```sh
cargo run --locked --release -p dossier-cli -- inspect "path/to/replay.osr"
```

<details>
<summary>CLI commands for rendering and analysis</summary>

```
dossier assay   [OPTIONS] <map.osu>          star rating and pp of a map, with mods and a play
dossier inspect [--json] <replay.osr>...     read the header alone, no map needed
dossier judge   [OPTIONS] <replay.osr>...    judge, and compare with the header
dossier corpus  [OPTIONS] <replay.osr>...    judge a folder of them, against expectations
dossier sliders [OPTIONS] <replay.osr>...    break slider verdicts down by part
dossier errors  [OPTIONS] <replay.osr>...    how hits fall around the windows
dossier score   [OPTIONS] <replay.osr>...    the score, term by term
dossier health  [OPTIONS] <replay.osr>...    where the drain would have killed the play
dossier debug   [OPTIONS] --from <ms> --to <ms> <replay.osr>   one span, object by object
dossier frame   [OPTIONS] --at <ms> <replay.osr>   one frame to PNG
dossier video   [OPTIONS] <replay.osr>       the whole play to MP4
dossier exhibit [OPTIONS] <replay.osr>       the few seconds worth watching, and why
dossier sounds  [OPTIONS] [-o kit.wav]       audition a hit-sound kit
dossier skin    [OPTIONS] -o <folder>        write the skin out for osu! itself
```

</details>

## Inside the engine

An `.osr` stores cursor positions, button presses and the final totals. Dossier reads the beatmap alongside the replay to reconstruct individual judgements, including slider ticks, reverses and tails. The renderer and audio mixer use those judgements to draw each frame and play its hit sounds.

The October 2026 corpus check reproduced both the hit counts and maximum combo for **181 of 191** distinct replays. Of the 187 plays with a score comparison, 186 were within 0.5% of the recorded score. [Measurements and reproduction steps](docs/corpus-status.md) · [Known differences from stable](docs/stable-fidelity.md)

<details>
<summary>Browse the Rust crates and desktop source</summary>

| Where | What is there |
|---|---|
| [crates/dossier-replay](crates/dossier-replay) | `.osr` — the compressed cursor track and what was pressed |
| [crates/dossier-beatmap](crates/dossier-beatmap) | `.osu` and `.osz` — hit objects, timing, slider curves, storyboards |
| [crates/dossier-sim](crates/dossier-sim) | replay against beatmap: what actually happened, verdict by verdict |
| [crates/dossier-assay](crates/dossier-assay) | star rating and pp, after osu!'s own difficulty and performance calculators |
| [crates/dossier-render](crates/dossier-render) | frames — skins, cursor, sliders, judgements, the HUD |
| [crates/dossier-audio](crates/dossier-audio) | hit sounds, the song, and the mix of the two |
| [crates/dossier-produce](crates/dossier-produce) | the scene: finding the map and the skin, drawing it, encoding it |
| [crates/dossier-exhibit](crates/dossier-exhibit) | picking the moments worth showing |
| [crates/dossier-cli](crates/dossier-cli) | the `dossier` program |
| [crates/dossier-witness](crates/dossier-witness) | Witness: reads what a running osu! client holds in memory, and writes nothing |
| [crates/dossier-overlay](crates/dossier-overlay) | the messages Witness tells an overlay with, and the rules for live values |
| [crates/dossier-hud](crates/dossier-hud) | lays out and paints the overlay's plates |
| [native/](native/) | the application — the engine linked in, with a window |
| [tools/](tools/) | the harnesses: danser's own judge, the corpus check, and experimental overlay hosts |

</details>

## Licence and credits

The code is under the **MIT** licence. See [LICENSE](LICENSE).

Some files in this repository are somebody else's work and keep their own
terms:

- **The typefaces.** Varela Round, Commissioner, IBM Plex Mono, M PLUS Rounded 1c
  and JetBrains Mono, all under the SIL Open Font License 1.1, each with its licence text
  beside it in `assets/fonts/`.
- **The application's marks.** The system logos from Simple Icons (CC0 1.0), the
  flags from flag-icons (MIT) and the player's glyphs from Lucide (ISC), each
  with a note beside it in `native/assets/`.
