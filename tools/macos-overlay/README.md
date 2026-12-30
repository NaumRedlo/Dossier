# Native macOS HUD prototype

Experimental overlay host that shows the current map and screen for **native macOS osu!lazer**.

Scope and boundaries:

- Strictly read-only: reads no lazer memory, injects no code, saves no replays, sends no scores and makes no cloud requests.
- Ordinary mode shows only real state (never demo statistics).
- Live PP, UR, accuracy and current combo are **not** available from either data source on stock macOS lazer.

## Build and run

Requires macOS with Rust and Xcode Command Line Tools installed. From the repository root:

```sh
./tools/macos-overlay/run.sh
```

The script builds `Dossier HUD Demo.app` and launches it via Launch Services, printing build progress and the diagnostic log path (`tools/macos-overlay/target/hud.log`). The first build takes longer while Swift populates its module cache.

Start osu!lazer and bring it to the foreground. The host matches bundle ID `sh.ppy.osu.lazer`, tracks its largest visible normal window, and hides whenever another app becomes active or the window is minimised. It reads only window bounds and PID (no titles, screenshots, Accessibility or Screen Recording permissions).

The first menu bar item (**Dossier HUD** in ordinary mode) reports whether the host is waiting for lazer, cannot find a visible window, or is rendering plates.

### Preview and demo modes

- **Standalone preview (no lazer required):** opens a resizable test window and activates it.
  ```sh
  ./tools/macos-overlay/run.sh --preview
  ```
- **Demo over lazer:** pass `--demo` to `./tools/macos-overlay/run.sh` to enable sample scenes via the **HUD Demo** menu (`menu`, `select`, `play`, `rest`, `results`, `hold`, `sent`). Demo scenes do not track actual gameplay.

Ordinary overlay mode never activates the host or steals keyboard/mouse focus.

## Data sources

### 1. Runtime log reader

Follows `~/Library/Application Support/osu/logs/*.runtime.log` (override with `DOSSIER_LAZER_LOGS`), selecting the log whose filename timestamp matches the running lazer process launch time (2 seconds clock-rounding tolerance, up to 120 seconds startup delay).

Behaviour and limits:

- Resets on process change, reads complete lines only, handles truncation, and caps catch-up at the last 2 MiB.
- Polls at most 4 times per second while the game is visible.
- Missing or unsupported events display as waiting/unknown rather than fallback demo data.
- Log formatting is not a stable API and may require updates after upstream lazer changes. Previously selected map metadata can persist while browsing menus.

### 2. Stock lazer WebSocket API (optional)

Verified against locally installed lazer **2026.1005.1.0**: `osu.Desktop.Program` enables `OsuWebSocketProvider` on localhost port **49727** only when `OSU_WEBSOCKET_SERVER=1` is set. No client patch, custom build or macOS security change is needed.

Launch steps:

1. Quit osu!lazer completely (the launcher refuses to run if an `osu!` process is already running).
2. From the repository root, start lazer with `./tools/macos-overlay/start-lazer.sh`. The script sets `OSU_WEBSOCKET_SERVER=1` only for that single process and modifies no system or game settings.
3. In another terminal, run `./tools/macos-overlay/run.sh`.
4. Select another map or change mods after connecting. Stock lazer broadcasts only changes and does **not** emit an initial state on connect.

What it provides and its limits:

- `BeatmapStateWebSocketMessage` supplies artist, title, difficulty, mods, adjusted star rating/BPM, maximum combo and maximum PP (calculated by lazer directly rather than reconstructed from stable's bitmask). These are displayed as **map limits**, never live play values. A zero max PP or max combo means unavailable.
- Stock lazer's two registered sources (`BeatmapStateWebSocketDataSource` and `UserActivityWebSocketDataSource`) do not publish current combo, accuracy, hit offsets or live PP, so neither UR nor live PP can be derived. The stable memory reader cannot fill this gap on macOS.
- Transport limits: asynchronous, read-only, localhost-only, 64 KiB max message size, 3-second ping deadline, 3-second reconnect delay. State clears on process change, disconnect or invalid replacement map events. If unavailable, the card falls back to the runtime log. Upstream messages lack sequence IDs, so ordering is best-effort.

## Architecture and known caveats

- AppKit manages a transparent, non-activating, click-through `NSPanel`, polling window geometry at 20 Hz and mapping CoreGraphics coordinates to AppKit (including displays left of or above the primary screen).
- Demo mode requests physical-pixel sprites from the Rust HUD renderer over a PNG pipe (converting premultiplied alpha to straight alpha before encoding), allowing at most one pending request and exiting on EOF, invalid replies or a 2-second stall. Ordinary mode renders a native AppKit card from small status messages. CPU cost and latency of the PNG pipe have not been benchmarked for production use.
- Fullscreen Spaces use `canJoinAllSpaces`, `fullScreenAuxiliary` and (on macOS 13+) `canJoinAllApplications`. Visibility over exclusive fullscreen is **not** confirmed; Stage Manager, multi-monitor setups and click-through during gameplay still need verification on real hardware. Removing per-frame window reordering does not by itself prove fullscreen visibility is solved.
- Completely independent of the Windows `asdf-overlay` host.

## Checks

```sh
cargo test --manifest-path tools/overlay-host/Cargo.toml --bin hud-preview
./tools/macos-overlay/run.sh --build-only
"tools/macos-overlay/target/Dossier HUD Demo.app/Contents/MacOS/macos-overlay" --self-test
"tools/macos-overlay/target/Dossier HUD Demo.app/Contents/MacOS/macos-overlay" --probe
python3 tools/macos-overlay/test-socket.py
```

- `--probe` checks whether a running lazer process and usable window bounds are detected without showing an overlay or activating the game.
- `test-socket.py` feeds a fixture map over localhost and verifies receipt and clearing on disconnect. It does not prove live gameplay telemetry or fullscreen support.
