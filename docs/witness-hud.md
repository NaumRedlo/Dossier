# Witness overlay plates

Specification for `crates/dossier-hud` (sprite renderer) and `crates/dossier-witness-overlay` (`witness-overlay.exe`, external layered-window overlay host).

Visual style (agreed 10 October 2026, simplified 30 October 2026): flat dark panels with one shared corner radius and no borders, sentence-case labels, accent red plus chat-leaderboard medal colours only, and no avatars, mod chips or pulsing dots.

## Architecture: two binaries and one renderer

1. **Witness Core (`witness.exe`, `dossier-witness`):** Reads osu!stable memory, records replays and emits protocol frames (`--frames` alongside Dossier lines, each starting with `{"event":"overlay"`). Also forwards client display settings (`display`) so the overlay never opens game files.
2. **Witness Overlay (`witness-overlay.exe`, `dossier-witness-overlay`):** Receives frames and context from Dossier over stdin and renders layered, click-through, non-activating topmost windows over the game (`panes.rs`, `hud.rs`). It never opens the osu! process and loads no DLL into the game.
3. **HUD Sprite Engine (`crates/dossier-hud`):** Given `dossier_overlay::View`, a `Context` packet and an animation `Stage`, outputs premultiplied RGBA sprites with window coordinates.

For the separate experimental in-process Windows `asdf-overlay` host, see [tools/overlay-host/README.md](../tools/overlay-host/README.md).

## Plates by screen

Nothing is drawn without a valid telemetry view (expired telemetry, disconnect or a new session clears all plates and cancels any pending send hold). Watched replays never show live PP or UR.

| Context / Plate | Switch name | What is shown |
| --- | --- | --- |
| Common tile (bottom-right, every screen) | always on | Dossier mark. Shows *Witness is on* for 5 s on first attach, then folds to the mark. Shows an animated green tick for 3 s when a play is kept (requires `--keeps`, and `--keeps-failed` for fails). Never displays "recording" |
| Menu notices (top-right) | `notices` | Up to 2 unseen Dossier notices from the last 24 h (green tick, grey `i` or red `!`, title and one line). Hidden while the Dossier panel (`Ctrl+Shift+D`) is open |
| Song select: chat top | `card` | Top 3 chat scores on the current map (`GET /render/maps/{id}/board`): medal-coloured rank, name, accuracy, tinted row for the current player. Hidden when no scores exist; pool is not shown |
| Song select: max PP ceiling | `maxpp` | Maximum PP for a perfect play with currently ticked mods (`Beatmap::max_pp`, `max_pp_mods`), shown when the PP switch is on. Uses `MENU_MODS` signature (not yet measured on all live builds; falls back to NoMod on invalid reads) |
| Song select: max combo | `maxcombo` | Maximum combo for the map with ticked mods (`Beatmap::max_combo`), placed to the right of max PP so it never shifts when neighbouring plates toggle |
| Playing: PP & UR | `pp`, `rate` | Live PP and unstable rate above osu!'s hit error meter. During active notes, PP shows only the live counter and the common tile shrinks to the mark; during breaks, both unfold and PP adds the player's local record and FC ("clean") PP |
| Results: send offer | always on (`--offer`) | Prompts to hold `Tab` to post the kept passed play to Telegram. Disappears after sending or leaving Results (re-opening an old score from song select never triggers it) |
| Duel queue timer (top-centre) | `duel` | Elapsed search time (`packet.duel_since_ms`), ticked locally by the overlay without extra packets; does not interrupt gameplay |
| Profile card (top-left) | `profile` | Player name, global/country rank, PP, accuracy, play count and level from `osu-profile.json` (`packet.profile`). Toggled by `Ctrl+Shift+P` and also shown while `Ctrl+Shift+D` is open for repositioning |

## In-game hotkeys and drag layout

Active only while osu! is the foreground window (`dossier_hud::hold::Chords`). Chords require `Ctrl+Shift` with no `Alt` or `Win`:

| Key | Works during gameplay? | Behaviour |
| --- | --- | --- |
| `Ctrl+Shift+=` / `Ctrl+Shift+-` (or numpad `+`/`-`) | No (stable uses `+`/`-` for offset) | Steps scale through `SCALES` (`70`, `80`, `90`, `100`, `115`, `130`%), shows top-centre tuning bar for 8 s, emits `{"event":"look","scale":N}` to Dossier (retaining local value up to 3 s until echoed back) |
| `Ctrl+Shift+D` | Yes | Toggles the read-only Dossier panel (recent notices) and unlocks **drag/close mode**: drag any plate with LMB (clamped inside the game window), reset its offset with RMB, or click its top-right `x` to turn it off (`{"event":"off","plate":"<name>"}`; reverts after `SHUT_FOR` if Dossier does not acknowledge). Positions save to `%LOCALAPPDATA%/Dossier/witness-overlay-layout.txt` (inside the Wine prefix under Wine) |
| `Ctrl+Shift+P` | Yes | Toggles the profile plate (click-through) |
| `Ctrl+Shift+H` | Yes | Hides or restores all plates (including the Dossier panel) and disables the `Tab` send hold while hidden |
| Hold `Tab` (`HOLD_SECONDS`) | Results screen only | Bare `Tab` with no modifiers while osu! stays focused fills `Outcome::holding` (`0..1`) and emits `{"event":"send"}`. Dossier waits for Witness upload, then calls `POST /render/me/play/send` (prefers official osu! API score within 10 minutes, otherwise Witness data; failures show a Dossier notice) |

## Lifecycle, IPC and animations

- **Starting and stopping:** Dossier runs Witness Core with `--frames`. When *Show over the game* (`Settings::witness_overlay`, experimental, off by default) is enabled, Dossier spawns `witness-overlay.exe` with `--lang en` (when UI is English), `--keeps`, `--keeps-failed` (`Settings::witness_keep_failed`, off by default) and `--offer` (when paired to the bot). Changing those flags restarts the overlay; changing scale or plate switches applies live via context packets. Switching the overlay never restarts Witness Core.
- **Handshake and packets:** On startup the overlay writes `{"event":"ready","version":2}`. Only after seeing `ready` does Dossier forward `{"event":"context","packet":{...}}` (`dossier_hud::context::Line`) on changes and every 5 seconds. A bounded writer thread drops frames instead of stalling Witness Core. Closing stdin shuts the overlay down (force-killed only if still alive after 2 seconds).
- **Layout scaling and animation:** Base layout targets 720p scaled by `height / 720 * SIZE` (`SIZE = 0.86`; viewport DPI `scale` is not applied yet; `METER_HIGH` still needs live client measurement). `Stage::advance` drives break folding (`UNFOLD_SECONDS`), kept-play tick (`TICK_SECONDS`), exponential smoothing for UR (`RATE_HALF_LIFE`) and PP, and panel/profile glides (`GLIDE_SECONDS`, `SLIDE`). While dragging, the overlay loop ticks every 8 ms.
- **Diagnostics:** Stderr lines prefixed `witness overlay:` are captured in `~/.dossier/witness-overlay.log` (reset on every overlay launch). On startup the overlay logs OS build, GPU drivers, monitor topology/HDR, fullscreen optimizations, Game Mode, GPU scheduling and `osu!.exe` compatibility flags, plus window chrome/monitor-mode changes and throttled z-order elevation notices (at most once per 30 s).

### Local visual tests

```sh
cargo run -p dossier-hud --example frames -- /tmp/hud
cargo test -p dossier-hud
```

Set `DOSSIER_HUD_REVIEW=/path/to/dir` during `cargo test -p dossier-hud` to inspect current output against `tests/golden`.

## Display modes and known platform limits

### osu!stable window modes (verified on Windows 10 22H2 + RTX 3070, 17 October 2026)

| `Fullscreen` | `CompatibilityContext` | Client presentation | External plates visible? |
| --- | --- | --- | --- |
| `0` | any | Windowed or borderless (`screen height + 1 px`) | Yes |
| `1` | `0` | OpenGL exclusive/direct-scanout fullscreen (`ChangeDisplaySettingsEx`, topmost on focus) | **No on NVIDIA** (bypasses Windows composition) |
| `1` | `1` | ANGLE over Direct3D 9 (`eglToggleWindowed`) | Yes |

Witness Overlay checks z-order every frame and re-raises plates above osu! without stealing focus (`Panes::keep_above`). When `display` reports OpenGL fullscreen (`Fullscreen=1`, `CompatibilityContext=0`), Dossier warns under the settings switch to enable Compatibility Mode or Windowed/Borderless mode. For an alternative that works in NVIDIA OpenGL fullscreen via `asdf-overlay`, see [tosu-counter.md](tosu-counter.md).

Still unverified: AMD/Intel behaviour in OpenGL fullscreen, frame-time impact under PresentMon, and why windowed CrossOver plates draw without appearing over the game window.

### Why `asdf-overlay` cannot be tested on macOS CrossOver

Measured 10 October 2026 in CrossOver 26.3 (32-bit and 64-bit probes):

- Requesting a shared handle on a Direct3D 11 shared texture returns `E_NOTIMPL` (`0x80004001`), with or without keyed mutexes.
- Apple's OpenGL 2.1 over Metal exposes neither `GL_EXT_memory_object_win32` nor `WGL_NV_DX_interop2`.
- `asdf-overlay`'s DLL links Frida's devkit and requires MSVC (cannot link with MinGW).

In-process Windows overlay hosts must therefore be built and validated directly on Windows.

## Remaining gaps

- No shipped in-process graphics host (Witness Overlay remains external).
- Avatars and beatmap covers are not rendered inside HUD plates.
- `MENU_MODS` signature and `METER_HIGH` offset need live client verification across builds.
