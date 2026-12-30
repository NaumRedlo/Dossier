# Plates through tosu (alternative overlay plan)

Why this exists: Witness Overlay draws external topmost windows over osu!. Testing on 17 October 2026 confirmed that in **osu!stable fullscreen without Compatibility Mode** on NVIDIA GPUs, the OpenGL driver scans out directly to the display and hides all external windows (see [witness-hud.md](witness-hud.md)).

Because Dossier does not inject DLLs into osu!, players who want plates in OpenGL fullscreen can instead run a Dossier counter inside [tosu](https://github.com/tosuapp/tosu), an open-source memory reader with an opt-in in-game overlay.

Technical notes below were verified against `tosu` commit `a4da331` (7 October 2026, LGPL-3.0). Dossier copies no `tosu` code and communicates only over localhost HTTP/WebSocket, so LGPL imposes no obligations on Dossier.

## How tosu works

`tosu.exe` reads osu!stable or osu!lazer memory and serves state on `http://127.0.0.1:24050` (configured via `SERVER_IP` and `SERVER_PORT` in `tosu.env`):

- `/websocket/v2`: full state every ~150 ms (`POLL_RATE`).
- `/websocket/v2/precise`: key presses and hit errors every ~10 ms (`PRECISE_DATA_POLL_RATE`).
- `/json/v2`: one-shot state snapshot.
- `/files/beatmap/background`, `/files/beatmap/file`: current beatmap files.

### Field mapping (`/websocket/v2`)

| Plate requirement | tosu field |
| --- | --- |
| Current screen | `state` (`number`, `name`) |
| Window focus and pause | `game.focused`, `game.paused` |
| Live PP and FC PP | `play.pp.current`, `play.pp.fc` |
| Unstable rate and hit errors | `play.unstableRate`, `play.hitErrorArray` |
| Hit error meter style and scale | `settings.scoreMeter.type`, `settings.scoreMeter.size` |
| Break state | `beatmap.isBreak` |
| Beatmap identity (pool/chat lookup) | `beatmap.checksum`, `beatmap.id`, `beatmap.set` |
| Pass or fail | `play.failed`, `resultsScreen` |
| Player identity | `profile`, `play.playerName` |
| Ruleset and client | `play.mode`, `client` (`stable` or `lazer`) |

Dossier-only data that tosu does not know: pool membership, Dossier star ratings, chat leaderboard ranks, daily summaries, local map record and saved-replay outcomes. `dossier_hud::context::Packet` already covers the first four (`Card` and `Day`; daily summaries, records and outcomes are not populated yet).

## Counter format and tosu's in-game overlay

- A counter is a directory under tosu's `static` folder (`STATIC_FOLDER_PATH`, default `./static` beside `tosu.exe`) containing `index.html`, served at `http://127.0.0.1:24050/<folder>/`.
- Optional `metadata.txt` declares `Name`, `Version`, `Author`, `Usecase: ingame`, `Resolution: <w> x <h>` and `CompatibleWith: tosu`; optional `settings.json` exposes dashboard controls.
- tosu's in-game overlay is opt-in (`ENABLE_INGAME_OVERLAY=true` in `tosu.env`), built with Electron + `asdf-overlay` (OpenGL for stable/lazer, D3D9 for stable Compatibility Mode, D3D11 for lazer). Players open its editor with `Ctrl+Shift+Space` (`INGAME_OVERLAY_KEYBIND`) and position counters per profile.

## Implementation plan

1. **Local context endpoint in Dossier:** Serve `GET /tosu/context` on `127.0.0.1` returning the same packet written to `witness-context.json`, with `Access-Control-Allow-Origin: http://127.0.0.1:24050`.
2. **Full-window counter (`dossier/index.html`):** Subscribe to `/websocket/v2`, poll Dossier's context endpoint, and draw the agreed plates (dark glass, bottom-right tile, UR above osu!'s meter, PP counter). Covers the full game canvas so the player places it once.
3. **One-click install from Settings:** Ask for the tosu folder path, copy the counter into `static/`, and document enabling `ENABLE_INGAME_OVERLAY=true`.
4. **Validation:** Test in CrossOver if supported, then verify on Windows + NVIDIA in OpenGL fullscreen without Compatibility Mode.

Witness Core remains responsible for saving every play's replay to Dossier's journal, which tosu does not do.

## Open questions to verify before shipping

- Whether tosu's in-game overlay runs inside the macOS CrossOver bottle (if not, testing starts directly on Windows).
- Whether tosu's embedded Electron overlay allows `fetch()` to Dossier's localhost port with only the CORS header above.
- Fallback behaviour when Dossier is closed (most likely displaying only tosu-provided live PP/UR plates).
