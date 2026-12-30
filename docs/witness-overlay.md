# Witness overlay foundation

Shared telemetry protocol (`crates/dossier-overlay`), bounded stream reader, latest-state mailbox and graphics-host contract. osu!stable telemetry is produced by `crates/dossier-witness/src/overlay.rs`.

Scope note: this crate defines the protocol and host interface only. In-process client rendering lives separately (see [tools/overlay-host](../tools/overlay-host/README.md) for experimental Windows `asdf-overlay` transport and [witness-hud.md](witness-hud.md) for the external `witness-overlay.exe` host).

## Running the stable telemetry stream

Build Witness for Windows and run it beside osu!stable (natively on Windows or inside its Wine prefix):

```sh
witness.exe --overlay
```

Behaviour:

- Explicit telemetry-only mode: stdout emits only overlay JSON lines, capped at 10 snapshots per second. Does not record or transmit replays.
- `--leash` works with both `--overlay` and `--serve`; existing `--serve` behaviour is unchanged.
- Inspect the decoded stream locally with the monitor example (pipe Witness's stdout into its stdin on the same OS/prefix):
  ```sh
  cargo run -p dossier-overlay --example monitor
  ```

Host threading rule: production hosts must read the pipe on a dedicated worker thread, clear their mailbox on EOF or error, and never block a game or render thread on pipe I/O.

## Protocol version 1

Framing: UTF-8 JSON lines, maximum **16 KiB** per line including the trailing newline. Every message carries `event: "overlay"`, `version: 1`, a non-zero `session`, a strictly increasing `sequence`, and `kind`. Unknown versions, malformed values or oversized lines close the transport immediately without attempting recovery.

Message kinds:

- **`hello`:** `client` (`stable` or `lazer`), `pid`, `build`. Required before any data; starts an empty view. `session` increments on client reattachment within the same producer process.
- **`snapshot`:** `snapshot.screen`, optional `beatmap`, optional `gameplay`, nullable `watching_replay`, optional `meter` and `display`. Each snapshot replaces the previous state completely.
- **`disconnected`:** Clears the active view and closes that session. Further snapshots require a new `hello` with a higher `session`.

Ordering and producer rules:

- Reset the receiver whenever launching a new producer process (whose `session` counter starts over). Never multiplex independent producers into one receiver.
- Sequence gaps are permitted; duplicates and stale/foreign sessions are rejected.
- No replay frames, account tokens or raw memory addresses cross this protocol. Stable caps beatmap text lengths before publishing.

### `gameplay` and `snapshot` fields

Standard gameplay fields: `ruleset`, `map_time_ms` (negative lead-in allowed), `score`, `combo`, `max_combo`, `misses`, optional `accuracy` (computed by stable for osu!standard only; other rulesets report unknown rather than applying the standard formula), `legacy_mods` (stable bitmask) and `mods` (lazer acronyms with per-mod settings including custom clock rates).

Optional live metrics (backward-compatible additions to v1, logic in `dossier_overlay::live` and `crates/dossier-witness/src/pace.rs`):

| Field | Scope | Behaviour and caveats |
| --- | --- | --- |
| `gameplay.unstable_rate` | All rulesets | `10 * stddev(hit_errors)` at played rate, emitted once at least 2 hits are recorded |
| `gameplay.resting` | When `.osu` is readable | `true` during lead-in, breaks or outro; absent if the beatmap file cannot be read |
| `gameplay.pp` | osu!standard, readable `.osu` | Live PP over objects judged so far (computed via `dossier-assay` as classic score without total score); recalculated on hit changes at most once every 250 ms (timed at <= 6 ms) |
| `gameplay.pp_clean` | osu!standard, readable `.osu` | Full-combo PP for the whole map keeping current 100s/50s and turning misses into hits |
| `gameplay.pp_record` | osu!standard, local `scores.db` | Best local PP by the player on this map (filtering out other usernames when config names the player), refreshed on play start and retry; online-only records are unknown |
| `snapshot.meter` | stable config | `shown` and `scale` for the client's hit error meter. Config file is polled every 2 seconds and re-read on modification (unconfirmed whether stable flushes settings changes before exit) |

### Mailbox and expiry

- `Mailbox` retains only the single latest snapshot.
- Render-side `try_view()` never blocks on its mutex: if the reader holds the lock, that frame sees no view.
- Snapshots expire **2 seconds** after receipt even without an explicit `disconnected` event; hosts must clear/hide widgets when no valid view is present.
- In `--overlay` mode, stdout writes are synchronous: a stalled consumer back-pressures the producer instead of growing an unbounded buffer.

## Client integration contract

`Host::draw` receives the current view, viewport size in physical pixels and UI scale. Hosts own their graphics context, draw on the appropriate render thread, handle resize and device loss, and invoke `release` before unloading. Zero IPC, disk/network I/O or blocking waits are allowed inside `draw`. The initial HUD is passive (no input capture or game control commands in the protocol).

- **osu!stable:** Keep Witness Core independent of any graphics host. In-process rendering and renderer detection require live Windows/Wine validation.
- **osu!lazer:** Implement a client-side component emitting the same protocol using osu!framework's update/draw separation, never stable offsets or bitmasks. `Client::Lazer` validates the wire contract only, not compatibility with unmodified lazer releases. Reference: [osu!framework threading](https://github.com/ppy/osu-framework/wiki/Threading) and [OsuGame.cs](https://github.com/ppy/osu/blob/master/osu.Game/OsuGame.cs).

Integration verification must cover fullscreen/windowed modes, DPI/resizing, graphics context loss, client restarts, stalled/dropped transports and clean unloading without gameplay stutter.

## macOS stock lazer boundary (2026-10-11)

`tools/macos-overlay` reads lazer's runtime log and optionally connects to stock lazer's localhost WebSocket (`OSU_WEBSOCKET_SERVER=1`, verified on version `2026.1005.1.0`). That WebSocket publishes beatmap metadata, mods and map maximum PP/combo, but **not** live combo, accuracy or hit offsets. It is therefore not a protocol v1 gameplay producer, and map limits must never be mapped into `Gameplay`. See [tools/macos-overlay/README.md](../tools/macos-overlay/README.md).
