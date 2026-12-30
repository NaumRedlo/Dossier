# Witness

Witness (`witness.exe`, crate `crates/dossier-witness`) is Dossier's read-only telemetry helper for a running osu! client. It reads game state from process memory and forwards events to Dossier. It writes nothing to the client, injects no code and sends no input.

Keeping Witness as a separate small executable lets it run inside the same OS or Wine environment as osu!, isolates crashes or antivirus interference from the desktop app, and feeds both Dossier and overlays from one source.

## Purpose

- **Capture every play for the journal:** osu!stable saves replays automatically only on request or when a score enters local rankings, whereas it keeps live replay frames in memory during every attempt (including fails). Witness exports those frames as `.osr` files as soon as a play ends.
- **Compare engine verdicts against the client:** Reads the client's hit counts and hit errors so simulation mismatches can be traced to the exact diverging object (`ENG-04`).
- **Live features:** Feeds the in-game overlay, live presence, duel spectating and instant play reports to the bot.

## Platform support

| Host environment | osu!stable | osu!lazer |
| --- | --- | --- |
| Windows | Direct | Possible later |
| Linux (Wine / osu-winello) | Inside the client's prefix or yawl container | Possible later |
| macOS (Wine / CrossOver) | Inside the client's prefix only | Not possible (SIP + hardened runtime) |

On macOS with System Integrity Protection enabled, reading memory of hardened-runtime binaries without the debugging entitlement (including osu!lazer and CrossOver's loader) is blocked (verified 2026-10-01). Inside a Wine prefix, however, one Windows process can read another via wineserver, so the same `witness.exe` works on Windows, Linux Wine and macOS CrossOver.

## Memory reading mechanics

osu!stable is a 32-bit managed (.NET Framework) executable, so object addresses move dynamically at runtime:

- **Code anchors:** Four byte patterns in JIT-compiled code point to static fields (base, screen, play time and rulesets), plus an optional fifth pattern for the replay-mode flag (`[anchor + 0x46]`). These patterns match the client layout documented by open readers such as `tosu` (LGPL-3.0) and `gosumemory`.
- **Object traversal:** Strings store length at `+4` and UTF-16 data from `+8`; lists store their backing array at `+4` and count at `+0xC`. Field semantics are confirmed against ILSpy inspection ([stable-client.md](stable-client.md)), while live offsets are always verified on a running client.
- **Sanity validation:** Every read is validated (32-hex MD5 hash, non-negative lengths, known screen enums). Unrecognised layouts are reported cleanly and ignored.

Verified bench findings (2026-10-01, stable `20251102` under CrossOver, offline):

- Anchors become available only after the main menu loads (before then, JIT code is not compiled yet, so Witness reports "not ready" rather than "unknown").
- Active score object offsets: replay frames list at `+0x34` (each frame: `x` at `+4`, `y` at `+8`, `keys` at `+0xC`, `time` at `+0x10`, starting with the client's sentinel `(0, 256, -500)`), life bar time/health pairs at `+0x24`, hit errors integer list at `+0x38`.
- The GC relocates the score object mid-play, so plays are tracked by their frame sequence rather than object pointer.
- A play ends when leaving the Play screen; entering Results confirms a pass (and exposes the final score frames). A memory-dumped replay judged by Dossier's simulator matched stable's counts exactly (`84 / 14 / 1 / 0`, combo `188`, `89.73%`).

Standalone recording CLI:

```sh
witness.exe --record DIR --player NAME
```

Writes every play with at least 120 frames as an `.osr`. Player name falls back in order: score object -> client config -> `--player`.

### Client configuration and failed plays

Witness locates the client's executable folder and reads only five keys from `osu!.<user>.cfg` (preferring `USERNAME`, falling back to the most recently modified `osu!.*.cfg` excluding shared `osu!.cfg`):

- `LastVersion` (e.g. `b20260924cuttingedge`; the leading 8 digits become the replay client version instead of fallback `20250401`)
- `Username`
- `ScoreMeter` and `ScoreMeterScale` (for overlay meter alignment)
- `BeatmapDirectory` (for reading `.osu` files)

No authentication or token keys from the config file are ever read or transmitted.

Distinguishing a fail from an early quit:

- Reads health (`double`, `0..200`) from `rulesets -> gameplay (+0x64) -> life bar (+0x40) -> health (+0x1C)`.
- A play is marked `failed` when health was observed above `0` and later reached `0` without NoFail, Relax or Autopilot, and did not reach Results. Failed replays append a zero-health tail sample.
- **Nuance:** The two life-bar offsets were taken from `tosu` and still need live Windows confirmation (`--report`). Out-of-range or NaN reads are ignored and treated as a plain non-pass.

Note: stable also exposes `InterProcessOsu` (.NET Remoting `GetBulkClientData`) with screen, beatmap hash/ID and audio time, though it reports scores only in tournament mode.

## macOS CrossOver development bench

Requires a 64-bit Windows 10 CrossOver bottle named `osu-stable` with genuine .NET Framework 4.8 (Mono uses different memory layouts):

```sh
wine --bottle osu-stable --ux-app /bin/sh -c 'WINE="$CX_ROOT/bin/wineloader" winetricks -q dotnet48'
```

Cross-compile with `mingw-w64` (`x86_64-pc-windows-gnu`, linker configured in `.cargo/config.toml`) and test inside the bottle:

```sh
cargo build --release -p dossier-witness --target x86_64-pc-windows-gnu
wine --bottle osu-stable target/x86_64-pc-windows-gnu/release/witness.exe --watch 20
```

Useful diagnostic flags: `--process NAME` (target another process), `--regions` (inspect memory regions). For the separate overlay binary (`witness-overlay.exe`), see [witness-hud.md](witness-hud.md).

## Integration inside Dossier

Dossier runs one Witness Core instance whenever the app runs (the Settings switch controls whether replays are saved to the journal, off by default; pre-2026-10-01 configs migrate seamlessly):

- **Binary packaging:** Releases bundle `witness.exe` inside Dossier and unpack it to `~/.dossier/bin` on first use. Override with `DOSSIER_WITNESS_EXE` (build time) or `DOSSIER_WITNESS` (runtime).
- **Process discovery:** On Windows, Witness launches directly and waits for osu!. On macOS/Linux, Dossier scans for `osu!.exe` every 4 seconds and derives its Wine prefix (CrossOver `wine --bottle`, or Linux `WINELOADER` -> `WINE` -> `wine` on `PATH`) so Wine is never launched unnecessarily. Spawn errors display the loader and OS error separately from missing-binary notices.
- **Line protocol:** Witness writes one JSON event per line to stdout (`waiting`, `attached`, `loading`, `state`, `playing` every 1 s, `kept` carrying hex-encoded replay bytes, `gone`, `alive`), avoiding cross-platform path translation.
- **Saved replays:** When saving is enabled, validated replays are written to `~/.dossier/Witnessed`, automatically added as a journal source (*Witness replays*).
- **Leash and session lifetime:** Under Wine, wineserver can keep stdout pipes open after Dossier exits. Dossier touches `witness.alive` beside the binary every 5 seconds, and `--leash` causes Witness to exit if the file disappears or ages past 20 seconds. Dossier also passes `--one-session`, so Witness emits `gone` and exits after a client disconnects (manual `--serve` keeps reconnecting). Release archives must always update Dossier and `witness.exe` together.
- **Overlay restart policy:** Each Witness session or manual toggle gets one overlay launch attempt. If the overlay exits or its pipe breaks, Dossier does not spam restarts every 5 seconds; toggle the switch off/on to retry and inspect `~/.dossier/witness-overlay.log`.

### Linux `osu-winello` (`yawl`) containers

`osu-winello` runs osu! inside a Steam Runtime `pressure-vessel` container via `yawl`. Launching Witness via the wrapper directly created a second container, which broke stdin for the overlay, dropped `WINEFSYNC`/`WINEESYNC`/`WINENTSYNC`, and left orphan processes when Dossier killed `yawl` (observed 2026-10-30 on `yawl` 0.8.2).

When the client's `WINE` is a `yawl` wrapper, Dossier invokes `yawl` with `enter=<pid>` (`yawl` 0.6.6+) to join the game's namespaces in place:

- Selects the real container `osu!.exe` process (ignoring host wrapper and `pressure-vessel` helper processes, and requiring Wine mappings).
- Uses the client's own `bin/wine` next to its `lib/wine/`.
- Inherits the client environment (`WINEPREFIX`, sync flags, display) while stripping per-process Wine internals (`WINELOADERNOEXEC`, `WINEPRELOADRESERVE`, `WINESERVERSOCKET`) and setting `WINEDEBUG=-all`.

Both Witness Core and Witness Overlay use this path. On Linux tester setups, verify:

1. Witness attaches inside the game's `/proc/<pid>/ns/mnt` without a system `wine` on `PATH`.
2. Restarting osu! three times cleanly exits the old Witness and spawns a fresh one without crashing the game.
3. Overlay stays up or stays stopped after failure (retain `~/.dossier/witness-overlay.log`).
4. Log any game crash or Bancho rejection separately with Witness/overlay state noted.

## Local databases, time zone and sessions

- **Time zone and sessions:** Paired devices send their IANA time zone (e.g. `Europe/Moscow`) and session stats (`started_at`, `ended_at`, `play_seconds`, `plays`) to `POST /render/me/session` at session start, every 5 minutes, and on exit (or after 24 hours). `play_seconds` counts 1 s `playing` ticks (clamping any gap at 5 s). Server rows are monotonically merged by start time.
- **`osu!.db` beatmap facts (`beatmaps.rs`):** Parses client `osu!.db` (supporting pre-20191106 entry sizes and pre-20250107 double vs post-20250107 float star ratings across all 36 mod combinations). Re-checked on modification at most every 30 s. Attaches `facts` (IDs, status, modded and NoMod stars, AR/CS/OD/HP, dominant BPM, length, object count) to live states and kept plays so the bot can display unsubmitted or local maps accurately.
- **Local score history:** With *Use local scores for titles* enabled (off by default), Dossier joins `scores.db` with `osu!.db` and uploads passed osu!standard scores with beatmap IDs in batches of 500 to `POST /render/me/history` (on startup, client exit, and at most every 10 minutes, incrementally). Because `scores.db` holds passed plays only, titles use them only for single-play achievements, never streaks or fails.

## Instant play transmitter

Witness itself never opens network connections. When it emits `kept`, Dossier sends metadata (`POST /render/me/play`: map hash/ID, replay hash, mods, score, six hit counts, combo, pass flag; never replay bytes) under these guards:

- **Own live plays only:** The replay-mode flag (`watched`) must be readable and `false` throughout the entire play (verified on a live client 2026-10-02). Replay player name must match the user or be empty (offline), autoplay is rejected, and quit plays require at least 30 judged objects. If the fifth signature is missing, transmission silently disables itself while local features continue working.
- **Separate server table (`witnessed_plays`):** Witnessed plays appear in feeds and recent plays with server-computed accuracy, grade and estimated PP, but never enter leaderboards, records or titles. When the official osu! tracker imports the matching play within 15 minutes (same player, map, score/counts), the official play replaces the witnessed row.
- **Rate limits and retention:** At most 1 report per 5 seconds and 600 per day per player; rows older than 2 weeks are pruned automatically.

## Diagnostics, unit tests and overlays

- **Windows user diagnostic:** `witness.exe --report [SECONDS]` prints executable path, build, username, signature counts and live state changes (see [windows-check.md](windows-check.md)).
- **Unit tests:** Mock the `Memory` trait to test signature scanning across read boundaries, live play snapshots and corrupt-hash rejection without launching osu!.
- **Overlay protocol:** See [witness-overlay.md](witness-overlay.md) for the `--overlay` stream and host contract, and [witness-hud.md](witness-hud.md) for the external overlay plates.
