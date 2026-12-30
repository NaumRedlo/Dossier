# Technical debt register and audit findings

Maintained since 6 November 2026. Records deliberate tradeoffs, audit findings, their cost, the consequence of leaving them open, and target payoff releases. Entries are removed in the commit that closes them.

Severity scale:

- **high:** players or their data can be harmed.
- **medium:** development, releases or checks break.
- **low:** ongoing friction or future maintenance cost.

## Security

### S6. Release update signing keys not yet enabled in Actions (low)

Code and workflow support for Ed25519 manifest signing (`SHA256SUMS.sig`) are implemented in `native/src/updates/verification.rs` and `.github/workflows/release.yml` (see [update-signing.md](update-signing.md)), but signing stays inactive until the key pair is configured. Without it, the updater checks archives only against `SHA256SUMS` from the same release, protecting against corrupt downloads rather than a compromised GitHub account.

- **Remaining work:** Generate an offline Ed25519 key pair and configure `DOSSIER_UPDATE_PUBLIC_KEY_HEX` and `DOSSIER_UPDATE_SIGNING_KEY` in repository Actions settings before shipping.
- **Pay off:** 0.100.0.

### S8. Device token stored in plain text (low)

Stored in `settings.json` with mode `0600` on macOS/Linux and default profile ACLs on Windows. Copying the profile directory exposes the token.

- **Fix:** Store in the OS keychain (Keychain, Credential Manager, Secret Service).
- **Cost:** One additional dependency plus a settings migration.
- **Pay off:** Not before 0.100.0 (owner's decision).

### Accepted risk: Witness memory reading

osu! support did not approve memory reading. On 23 October 2026 the owner formally accepted this risk; Witness remains opt-in behind an explicit switch. Recorded here so the decision is not revisited without new context.

## Process

### P2. Release number reuse (medium)

On 6 November 2026, `0.97.8` was rebuilt in place with a fix, leaving users on the first `0.97.8` build without an auto-update prompt.

- **Standing rule:** Every post-release fix gets a new version number.

### P6. Golden frames drift without an automated GPU runner (medium)

The CI GPU job runs only on manual dispatch. Between 30 October and 7 November 2026, 261 main-screen goldens drifted alongside accepted UI work before being reviewed and updated by hand.

- **Standing rule until a runner is attached:** Run `cargo test --manifest-path native/Cargo.toml --test golden` locally on a hardware GPU and visually inspect every diff before cutting a release.
- **Pay off:** Connect a self-hosted GPU runner (not before 0.100.0).

### P5. Memory footprint and cache budgets (medium, mostly paid off)

Unmeasured cache caps added on 5 November 2026 broke avatars and covers in testing. Regression tests now guarantee that visible pictures survive a full Community cache and that the frame cache handles repeated draws within a frame and more reels than its slot count.

#### 20-minute soak baseline (10 November 2026)

Measured with `dossier --soak <minutes> --open` (7 rounds across feed, people, replays and videos; signed-in account with 43 people, 138 friends, 600 replays, 16 videos; Apple Silicon Mac at 1960x1440):

| Build | Median | Min | Max | 15 s after launch |
| --- | ---: | ---: | ---: | ---: |
| Before | 1553 MB | 1252 MB | 2017 MB | 1023 MB |
| After | 1123 MB | 946 MB | 1615 MB | 741 MB |

A 1-hour run (20 rounds) showed no leak: 10-minute interval medians after warmup were 984, 946, 935, 937 and 932 MB (final sample 936 MB; initial 10 minutes excluded due to concurrent test runs queueing up to 1414 MB).

Fixes landed from this measurement:

- **Community picture cache (298 MB -> 128 MB):** Stopped prefetching all 512 map cards and 181 user covers at startup; only avatars and initial feed rows prefetch now, and drawn pictures stay pinned for 10 s. The 128 MB cap stays because the heaviest screen (*People*) draws 123 MB at once.
- **Lazy CJK HUD font (saved 98 MB at startup):** M PLUS now parses on first missing glyph instead of eagerly rasterising on live-scene start.
- **Balance desk thumbnails (109 MB -> 12 MB):** Row covers shrunk from 768x432 to 256x144; only the last 8 opened detail covers stay high-res.
- **Idle redraw elimination (13 November 2026):** Removed four redundant background timers (rest-screen check now fires once at 2 minutes; library scan runs on a background thread and notifies only on signature change; map fetch backs off from 3 s to 60 s when idle; presence heartbeat pauses while `/render/events` is connected; rank-tile wave capped at 30 Hz when alone). Result without library: 340 MB at 2 FPS -> 166 MB at 1 frame per 30 s.
- **Unfocused pause (13 November 2026):** After 5 s without focus, live scene, rest screen and animated Community elements ease into pause (active replay player and watched duels keep running). Measured behind Finder: 121 FPS -> 6 frames in 70 s, footprint dropped from 710 MB to 317 MB as Metal returned its driver pool.
- **List windowing (30 November 2026):** *People* tracks scroll offset (`people_window`) and renders only visible rows plus one-screen overscan with top/bottom spacers. *Feed* (`chronicle::by_day`) collapses off-screen spacers, skips unmeasured rows past 2.5 viewports, removes duplicate top-fade builds, and caps cover pinning to `FEED_PAGE`.

#### Metal memory attribution (13 November 2026)

Idle main screen with library open and live scene active (980x720 pt at 2x, `footprint -v`, ~520 MB total):

| Component | Size | Source |
| --- | ---: | --- |
| Metal driver pool | 164 MB | 41 x 4 MB blocks held by the driver during active drawing (released ~1 s after last frame; a minimal 40-line Metal app takes 96–164 MB) |
| MSAA targets | 56 MB | One 4x attachment (45 MB) + resolve target (11 MB), ~14 MB/MP |
| Window drawables | 44 MB | Swapchain surfaces |
| Image atlas and frames | ~70 MB | 2048x2048 atlas layers (16 MB each) + live scene frames |
| Heap | ~170 MB | Thumbnails 62 MB, skin sprites 22 MB, banners 15 MB, fonts 15 MB, UI 14 MB |

Note: An earlier reading claiming 200 MB of freed allocator memory was an artefact of `MallocStackLogging`; `malloc_zone_pressure_relief` returns 0 KB.

#### Remaining P5 tradeoffs

- 68 MB of the Metal driver pool comes from per-frame vertex buffer copies; switching to `MAPPABLE_PRIMARY_BUFFERS` would require rewriting vendored `iced_wgpu` for a single OS.
- Dropping MSAA from 4x to 2x saves ~45 MB at 980x720@2x (~133 MB at 4K) but changes canvas edge quality and needs visual sign-off.
- Windows and Linux footprints have not been measured directly (the timer fixes are cross-platform; the driver pool behaviour is macOS Metal-specific).

## Code

### C1. Large screen modules (low, slowly improving)

Current sizes of the largest UI files: `main_screen.rs` (9,553 lines; picture loading moved to `main_screen/pictures.rs`), `ui.rs` (6,092), `pools_screen.rs` (3,580 plus submodules), `desk_screen.rs` (2,798; partially split into `desk_screen/` submodules), `gallery.rs` (2,635). Wide edits in these files increase merge conflicts across screens.

- **Rule:** Extract submodules incrementally alongside feature work on that screen, using separate behaviour-preserving commits verified by unit tests and the GPU gallery. Avoid risky big-bang reorganisations.

### C3. Unmaintained transitive iced dependencies (low)

`paste`, `pin-utils`, `rustybuzz`, `ttf-parser`, `zbus_names` and `zvariant` are transitive dependencies of `iced` and `wgpu`. CI (`unmaintained = "workspace"` in `deny.toml`) flags unmaintained direct dependencies only while still failing on all vulnerabilities. Upgrading `iced` requires rebasing our vendored `native/vendor/iced_wgpu` patches.

### Date library status (27 November 2026)

`RUSTSEC-2026-0543` marks `chrono` as unmaintained (no vulnerability or patched release). Direct date code in `native/` migrated to `jiff` (`native/src/clock.rs`), removing `chrono` from `native/Cargo.toml` and letting `cargo deny check advisories` pass without an exception. `trash` 5.2.9 still pulls `chrono` transitively; watch future `trash` updates. `RUSTSEC-2026-0592` (`url`) was resolved in 0.98.2 via lockfile update to 2.5.9.
