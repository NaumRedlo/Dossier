# Roadmap to Dossier 0.100.0

Drawn up on 6 November 2026. Open compromises and audit items live in [debt.md](debt.md) (labels `S*`, `P*`, `C*`). Acceptance criteria `M*` and `V*` refer to section 23 of [duels.md](duels.md).

**Status note:** Releases `0.98.0` through `0.99.0` have shipped (see `docs/releases/` for final changelogs). Sections `0.99.1` through `0.100.0` and the engine track remain active work items.

## Release discipline

Reworking existing behaviour carries higher risk than adding new features because it affects players' habits and local data. Every release follows five steps:

1. **Single theme.** Non-fix work outside the release theme waits for its own release.
2. **Priorities:** **must** blocks the release; **should** ships if ready or moves to the top of the next release; **if time allows** moves without hesitation.
3. **Behavioural changes.** Every change to existing behaviour is written down explicitly: what the player sees, effect on settings/files, and rollback path.
4. **Server compatibility.** Deploy `1984` first so it accepts both current and previous desktop versions. New fields stay optional, and features requiring new server endpoints stay gated until advertised.
5. **Debt accounting.** Record which [debt.md](debt.md) items are paid off and log any new debt in the same commit that introduces it.

### Pre-release checks

- CI is green on the tagged commit (the release workflow refuses otherwise).
- `cargo deny check advisories` reports no new vulnerabilities.
- GPU `wgpu` gallery frames inspected visually at 980 and 1920 widths in Russian and English.
- Long-session check by a tester for memory, cache or network changes.
- Windows tester pass via [windows-check.md](windows-check.md) for Witness or overlay changes.

### Standing rules

- Never reuse a version number; post-release fixes increment the version (`P2`).
- Maintain per-version release notes in `docs/releases/` as work lands.
- Split oversized screen files only alongside work on that screen, in separate behaviour-preserving commits (`C1`).
- Never revoke earned titles, badges or saved settings when rules change.

## Release sequence

| Release | Theme | Rationale |
| --- | --- | --- |
| `0.98.0` | Fixes, holes and foundation | Security fixes, advisories CI and pinned FFmpeg before further feature work (`0.97.9` merged here and never shipped) |
| `0.98.1` | Connection and training fixes | System proxy support for VPN users, gzip answers, training balance batches |
| `0.98.2` | Library control | Everyday library actions: safe trash deletion, hotkeys, strict server wire checks, memory work |
| `0.98.3` | Renders through the bot | Worker render controls, faster map preparation and video length verification |
| `0.98.4` | Overlay | Legible plate grid and typography over real game resolutions |
| `0.99.0` | Profile and titles | Rebalanced rarity, holder share, closest titles and showcase |
| `0.99.1` | First real duel | Closed live test on the VPS |
| `0.99.2` | Community interactions | Opt-in following, chat titles, feed reactions and weekly highlight reels |
| `0.99.3` | Balance desk and Kamerton | Prioritised review queue, double labelling, M04/M05 metrics and skill profile |
| `0.99.4` | Play breakdown and video | Accuracy/miss breakdown on score sheet and ghost replay overlay |
| `0.100.0` | Duels for everyone | Open rated duels and foundation sign-off |

## Parallel engine track: lazer, replays, skins and judging

Started 7 November 2026. Runs independently alongside desktop releases; completed steps ship in the next release without blocking anything else.

Baseline snapshot (7 November 2026):

- **osu!standard:** 181/191 available corpus replays match hit counts and max combo (12 lazer); see [corpus-status.md](corpus-status.md).
- **osu!mania:** 161/204 match all six counts (112/153 lazer, 49/51 stable); stable hold-tick combo matches on 25/33 maps; see [mania-corpus-status.md](mania-corpus-status.md).
- **taiko / catch:** not judged.
- **lazer library:** Dossier detects lazer's data folder, reads replays by content hash and loads exported `.osk` skins; it does not read maps/skins directly from lazer's file store or parse `client.realm`.

Planned order:

1. **Server corpus expansion:** Collect donated/shared bot replays (deduplicated by content, maps from MD5-verified mirrors), split by client and ruleset, keep replays/maps outside Git, update manifests and status docs.
2. **osu!standard judging:** Classify every remaining mismatch (engine bug, missing input or client quirk). Track lazer separately once the corpus holds at least 100 lazer replays. Never key corrections to replay headers.
3. **mania judging:** Resolve the 41 lazer count mismatches and 8 stable hold-tick combo mismatches under the same discipline.
4. **Read-only lazer maps:** Index `.osu` files inside lazer's content store by MD5 so lazer replays play without a stable `Songs` folder, without modifying lazer's storage.
5. **lazer skins:** Render classic `.osk` skins the way lazer draws them, documenting each difference from stable against upstream source lines (mirroring [stable-fidelity.md](stable-fidelity.md)). Note: rendering lazer's built-in skins (Argon, Triangles) requires a licence check first.
6. **lazer mod coverage:** Inventory unsupported or ignored lazer mods/settings in the corpus and close gaps by frequency.

## Shipped milestones (0.98.0 to 0.99.0)

### 0.98.0: Fixes, holes and foundation

No new features. Landed:

- Fixed missing Community avatars, lost replay feed covers, score-sheet header light arc and video leaderboard rank overlap.
- Updated TLS crates and `zip` 9; unified update and map unpacking in `unzip.rs` (bounded, no symlinks or path traversal); unified external URL opening in `links.rs` (`https`, `http`, `mailto`, `osu`).
- Full `Dossier.app` signing in release workflow (verified across zip/unpack); CI timeouts, package install retries, `continuum` advisories gate, pinned FFmpeg 9.0.2 SHA-256 downloads (replacing dead `evermeet.cx`).
- Bot worker scope restriction (`S1`), unified `ui::under_veil` wrapper (`C2`) + vendored `iced_wgpu` per-corner radius fix, picture cache tests (`P5`) and full 261-frame golden refresh (`P4`).

Behavioural notes: rehearsed update unpacking from `0.97.8` to `0.98.0` via `a_release_archive_replaces`; macOS first launch prompts in Privacy & Security instead of reporting a damaged bundle (in-app updates do not re-prompt); existing downloaded FFmpeg binaries stay untouched. Paid off `S1` (deploy), `P4`, `C2`, and `P5` tests.

### 0.98.1: Connection and training fixes

Inserted 8 November 2026:

- Enabled reqwest `system-proxy` so VPN system proxies (v2rayN, Hiddify, Clash) route Dossier reliably; added gzip compression for JSON responses ≥ 1 KiB.
- Kamerton training now fetches and analyses missing maps from balance batches (~540 maps across 26 batches) with a dedicated progress phase.
- Evenly spaced presence dashes centred on card corners.

Bot compatibility: deploy server first; older clients treat the fetch phase as waiting for training and read uncompressed responses.

### 0.98.2: Library control, wire checks and memory

Landed 8–13 November 2026:

- **Library deletion and hotkeys:** Move single or Shift/Cmd-selected batches of replays to OS trash with count and size confirmation (explicitly warning on stable `Data/r`, never touching lazer's internal store, reporting OS-locked files). Global `Enter` (render), `Delete`/`Cmd+Backspace` (delete), `Cmd+A` (select group), `Esc` (clear); *Pools* retains its editor shortcuts.
- **Strict server contract & events:** Reject incomplete duel responses instead of rendering empty duels; contract fixtures synced via `tools/sync-wire.sh` (`tests/contract/wire` -> `native/tests/fixtures/wire`). Added `/render/events` WebSocket reducing poll intervals (2 s -> 6 s in duel/queue, 10–15 s -> 60 s idle) and pausing 5 s presence posts while connected. Routed both WebSockets through the system HTTP/SOCKS5 proxy (direct only for localhost, explicit error on unsupported proxy schemes).
- **Memory & idle redraw fixes (`P5`):** Lazy Community pictures, lazy CJK HUD font, smaller desk row covers, timer cleanup and 5 s unfocused pause. Soak median dropped 1553 -> 1123 MB; unfocused footprint dropped 710 -> 317 MB. See [debt.md](debt.md) for full breakdown.

Deferred / remaining from this area: right-click card menu, `?` hotkey sheet, `Cmd+1..4` section shortcuts, first-launch wizard, and incremental syncing for full-list endpoints (people, desk, duels home).

### 0.98.3: Renders through the bot

- **Must:** `sts` switches (PP counter, difficulty graph, leaderboard); worker beatmapset cache with configurable disk cap and pre-fetching while queued (goal: < 10 s from `.osr` to drawing for cached maps); verify output video length against replay length before posting (`S1`).
- **Should:** Dynamic mirror ranking by refusal/stale-archive rate (MD5 check protects against stale mirrors); render stage indicator in bot message.
- **If time allows:** Telegram video cover chosen from the play's peak moment.
- **Compatibility:** Switches travel in job payloads; older workers ignore unknown fields.

### 0.98.4: Overlay

- **Must:** Canvas mockup before coding; resolution-scaled typography tested at 1080p and 1440p; fix tight word spacing in the overlay font.
- **Should:** Unified plate grid (notices, PP/UR, chat leaderboard, Tab send offer); in-place fade transitions matching the desktop app.
- **If time allows:** In-app overlay preview beside settings.
- **Compatibility:** Preserves saved scale (70–130%), plate toggles and `Ctrl+Shift+H/=/-` hotkeys. No server changes.

### 0.99.0: Profile and titles

- **Must:** Rebalance title rarity from real holder shares (verified via `scripts/recheck_titles.py` without `--apply`); show holder share ("held by 4% of players"); show 3 closest titles with remaining progress.
- **Should:** Up to 3 showcased titles on profile cards; multi-week form (PP, accuracy, play count, trend); pinned play with video.
- **If time allows:** Personal goals, head-to-head shared maps comparison, unified bot/app profile card design.
- **Compatibility:** Existing earned titles are never removed; server computes holder shares and closest titles; older clients show one title.

## Upcoming milestones (0.99.1 to 0.100.0)

### 0.99.1: First real duel

- **Must:** Bot runs Bancho rooms under `NaumRedlo`; run `scripts.duel_probe` at 4.5, 5.5, 6.5 and 7.5★ (with and without `--human-only`) and log slots under 5 maps; run a live closed two-player test covering normal finish, mid-map surrender, closing osu!, bot restart mid-map and closed room (every edge case must resolve cleanly without corrupting rating).
- **Should:** Witness live spectating and logging discrepancies against official match results.
- **Scope:** Duels section remains restricted to test participants.

### 0.99.2: Community interactions

- **Must:** Opt-in player following (bell notifications for records, titles, session start; default off); shared weekly chat titles.
- **Should:** Single reaction on feed plays (no comments); pool rating, copying and map suggestions; weekly chat highlight reel via `dossier-exhibit` (built overnight only for opted-in chats).
- **If time allows:** Live Witness spectating of opted-in friends.
- **Compatibility:** Server-stored; older clients ignore new fields.

### 0.99.3: Balance desk and Kamerton

- **Must:** Impact-ordered review queue; 10% double labelling; per-slot M04 and M05 report.
- **Should:** Player skill profile from plays on labelled maps (strictly limited to slots with open auto-admission); richer analyser features (rhythm, triplets, sliders, hardest section, mods, similar maps).
- **Upgrade note:** Bumping `FEATURE_VERSION` keeps existing analyses live until `reanalyse`, `train` and publish complete so duels are not interrupted.
- **Exit criterion:** ≥ 30 checked maps per working slot and auto-admission open in ≥ 6 of 9 slots.

### 0.99.4: Play breakdown and video

- **Must:** Score-sheet breakdown showing accuracy drops and miss locations alongside the difficulty graph.
- **Should:** Ghost overlay comparing two replays on one playfield (player vs record).
- **UI check:** Verify taller score sheet at 980 and 1920 widths.

### 0.100.0: Duels for everyone

- **Must:** M10 (1,000 real-catalogue pool generations at ≥ 95% success); V07 (server restart recovery in every duel state); Glicko-2 calibration on pilot duels; zero high-severity items in [debt.md](debt.md).
- **Should:** Duel titles (first win, 0:2 -> 3:2 comeback, TB win, upset win); enable Ed25519 release signing keys (`S6`, code already built).
- **Launch note:** Duels open publicly with explicit calibration explanation on first entry.
- **Exit criterion:** Under 5% technical cancellations across two weeks of open duels.

## Open owner decisions

- Apple Developer ID ($99/year).
- Subscription perks beyond map background, badge and title (candidates: profile themes, avatar frame, animated banner, priority render queue, 1440p, more personal skins, unlimited video length; strictly cosmetic/convenience, never gameplay or duel advantage).
- Moving the device token to the OS keychain (`S8`).

## Deferred until after 0.100.0

Do not start without explicit sign-off from the owner:

- Settings layout redesign (equal-height panels, thick bars, sound panel experiments).
- Post-launch Glicko-2 rebalancing after the first month of open duels.
- Server-hosted tournament pool archives with custom categories.
- Fullscreen OpenGL overlay via tosu ([tosu-counter.md](tosu-counter.md)).
- Training Kamerton on match outcomes and a pretrained map encoder.
- `iced` upgrade and non-incidental screen file splits.
- **Duel ranks** (shelved indefinitely on 7 November 2026; tentative draft had threshold ranks with a 30-point demotion buffer, no divisions, no calibration rank and no initial season resets).
