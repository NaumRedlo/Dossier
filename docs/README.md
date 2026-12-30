# Dossier documentation

Navigation map for Dossier's active documentation, engineering plans, tool guides and research logs. For downloads, platform notes and building from source, see [README.md](../README.md) ([Русский](../README.ru.md)).

## Getting started and reviews

| Topic | Document | Language |
| --- | --- | --- |
| Downloads, setup and building | [README](../README.md#run-dossier), [Build from source](../README.md#build-from-source) | EN / [RU](../README.ru.md) |
| Choosing a beatmap slot in the catalogue | [Catalogue rules for reviewers](pooling-rules.md) | RU |
| Interface design contract and golden checks | [Interface rules](../DESIGN.md), [Golden frames](../native/tests/golden/README.md) | EN |
| Signing release updates (Ed25519) | [Update signing](update-signing.md) | RU |
| Player skins and bot render workers | [Player skins for renders](worker-skins.md) | EN |

## Duels and Kamerton

| Topic | Document | Language |
| --- | --- | --- |
| Full duel specification, timers, rating and client flow | [Duel system](duels.md) | EN |
| Probing the catalogue and running a closed duel test | [Closed duel testing](duel-testing.md) | EN |
| Kamerton slot model architecture and OWC benchmarks | [Kamerton v2](kamerton-v2.md) | EN |

## Witness and in-game overlays

| Topic | Document | Language |
| --- | --- | --- |
| Memory reader architecture, Wine/yawl containers and transmitter | [Witness](witness.md) | EN |
| Overlay protocol v1 and client integration contract | [Witness overlay foundation](witness-overlay.md) | EN |
| HUD plates, hotkeys, fullscreen OpenGL caveats and layout | [Witness overlay plates](witness-hud.md) | EN |
| Windows testing checklist for Witness and window behaviour | [Checking Witness on Windows](windows-check.md) | EN |
| Alternative overlay via tosu counters | [Plates through tosu](tosu-counter.md) | EN |
| Experimental Windows in-process overlay host | [overlay-host README](../tools/overlay-host/README.md) | EN |
| Experimental native macOS lazer HUD host | [macos-overlay README](../tools/macos-overlay/README.md) | EN |

## Rendering, highlights and performance

| Topic | Document | Language |
| --- | --- | --- |
| Highlight reel selection (`dossier exhibit`) | [Exhibit](exhibit.md) | EN |
| GPU replay renderer plan (milestones R01 to R18) | [Render 2 plan](render-v2.md) | RU |
| Desktop UI frame-time and memory measurement plan | [iced and wgpu performance plan](iced-wgpu-plan.md) | RU |
| Bundled fonts and hit-sound fallback rules | [assets README](../assets/README.md), [Hit sounds](../assets/hitsounds/README.md) | EN |

## Simulation, corpus checks and tools

| Topic | Document | Language |
| --- | --- | --- |
| Reproducing osu!standard corpus checks and history | [Render corpus status](corpus-status.md) | EN |
| osu!mania playback and judgement foundation | [osu!mania simulation](mania-simulation.md) | EN |
| osu!mania corpus measurements | [Mania corpus status](mania-corpus-status.md) | EN |
| Manual reference checks for remaining mania differences | [Mania reference checks](mania-reference-checks.md) | EN |
| Running danser's ruleset on the corpus (Linux only) | [danser-judge README](../tools/danser-judge/README.md) | EN |

## Project tracking and archives

| Topic | Document | Notes |
| --- | --- | --- |
| Open technical debt and audit findings | [Debt register](debt.md) | Active |
| Release roadmap toward 0.100.0 | [Roadmap](roadmap.md) | Active plan (partially shipped) |
| Release notes per version | `docs/releases/v*.md` | Published changelogs |
| Original native app design spec (2026-09-15) | [Historical design spec](design.md) | Archive; superseded by [DESIGN.md](../DESIGN.md) |
| Evidence log for stable vs. lazer judgement rules | [Stable fidelity log](stable-fidelity.md) | Forensic archive |
| Asset and skin vocabulary extracted from stable b20231023.3 | [Reading osu!stable](stable-client.md) | Forensic archive |
