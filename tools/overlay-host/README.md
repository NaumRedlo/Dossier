# Experimental Windows overlay host

Separate workspace implementing an in-process Windows transport for Witness's tile, PP and unstable rate plates inside osu!stable's graphics surface.

Status: experimental prototype. It is not enabled by Dossier settings and is not shipped in releases. Witness Core (`witness.exe`) remains a strictly read-only telemetry process; this companion explicitly loads an `asdf-overlay` DLL into the target game process.

## Build

Requires Windows with Rust 1.92 or newer and the MSVC toolchain:

```sh
cargo build --manifest-path tools/overlay-host/Cargo.toml --locked --release --target x86_64-pc-windows-msvc
```

You also need x86 and x64 `asdf-overlay` DLLs built from upstream revision `c057c2a4b469d8079dbce39f41fdfeedf5060f86` (the exact revision pinned by this workspace). DLLs are neither bundled nor downloaded at runtime.

## Run

osu!stable is a 32-bit process, so the x86 DLL is required while the host itself can run as x64. With osu!stable running, pass its current PID in `cmd.exe`:

```bat
witness.exe --overlay | dossier-overlay-host.exe 1234 C:\overlay\asdf-overlay-x86.dll C:\overlay\asdf-overlay-x64.dll
```

### Passing Dossier context

When Dossier is running with Witness attached and the overlay switch enabled, it writes `witness-context.json` into its `.dossier` directory. Pass that path as an optional fourth argument:

```bat
witness.exe --overlay | dossier-overlay-host.exe 1234 asdf-overlay-x86.dll asdf-overlay-x64.dll "%USERPROFILE%\.dossier\witness-context.json"
```

Context details and limits:

- Supplies the UI language and the first matching non-collection pool from Dossier's loaded pool list, matched by beatmap MD5 (open *Pools* in Dossier first to load the list). Only NM slot measurements provide star ratings; modified difficulty is not assumed to match the client's current selection.
- Replaced atomically every 5 seconds, contains no credentials, and is read by the host at most once per second.
- Scoped to the attached PID (map cards also require matching MD5). Context files over 64 KiB, malformed payloads, unsupported versions, future timestamps, or snapshots 15 seconds old or older are ignored. Expiry triggers a redraw even when telemetry is unchanged.
- The schema reserves fields for a daily summary, saved replay outcomes and bot-send acknowledgements, none of which are populated yet.

## Runtime behaviour and caveats

- **Attach and rendering:** Waits for a fresh stable snapshot matching the given PID before loading the DLL, picks the GPU adapter by surface LUID, respects its mutex mode, composites premultiplied RGBA plates into a cropped transparent BGRA texture, and uploads at up to 20 updates per second.
- **Caching and caps:** Animation state persists per surface; unchanged static scenes skip rasterisation and upload, while resizes force a redraw. Composite allocation is capped at 64 MiB (oversized scenes are hidden rather than showing stale pixels).
- **Read-only scope:** No input interception, network access, replay recording or bot sending. PP and UR appear only when present in telemetry and are never invented.
- **Shutdown and isolation:** Telemetry older than 2 seconds hides the plates. EOF, malformed input or `Ctrl+C` exits the host after a best-effort hide request. IPC calls have timeouts, though an upstream GPU texture lock can still block indefinitely; keeping this host in a separate process isolates that hang from Witness and Dossier.
- **DLL lifetime and restart:** Disconnecting does not unload an already injected DLL; restart osu!stable to remove it completely. If osu!stable restarts under a new PID, restart the host command with the new PID.

## Validation gate before integration

Cross-compilation for Windows MSVC and portable tests pass, but real GPU presentation on Windows has not been verified yet. Before integrating into Dossier:

1. Verify plates in osu!stable menus, gameplay and results across windowed and fullscreen modes, after `Alt+Tab` and after resizing.
2. Check live PP/UR updates, plate folding during breaks and clean transparency between plates.
3. Stop Witness and verify plates hide within 2 seconds; close osu!stable and verify the host exits.
4. Compare frame times with and without the host, and test on hybrid-GPU laptops before considering automatic startup.

Note: CrossOver 26.3 on macOS lacks the shared-texture path needed by `asdf-overlay` (see [docs/witness-hud.md](../../docs/witness-hud.md)) and cannot validate Windows presentation. osu!lazer telemetry and deployment are separate later steps.
