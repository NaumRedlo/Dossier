# Exhibit: highlight reel selection

`crates/dossier-exhibit` selects the most informative moments of a replay and states why each moment was picked. `dossier exhibit` prints the selection as JSON or renders the stitched highlight video.

## CLI usage

```sh
dossier exhibit [OPTIONS] <replay.osr>
    --for <seconds>    maximum reel budget in video seconds (default ceiling: 120 s; legacy default 30 s)
    --worth <0..1>     minimum score floor for a clip (default: 0.25); decides actual reel length
    --clip <seconds>   base clip length in video seconds (default: 6)
    --json             print chosen spans and reasons without rendering
    -o <path>          render the stitched highlight video
    --survey <replays> measure scorer and facet distributions across a corpus
```

Key unit nuance: `--for` and `--clip` are specified in **video seconds**, whereas returned spans are in **beatmap milliseconds**. Under Double Time (`1.5x`), 6 seconds of video equals 9 seconds of map time (`(to - from) / rate`), so returned spans can be pasted straight into `dossier video --from / --to` while preserving consistent watching duration across mods.

## Core design principles

Unlike replay judgement (which can be checked against osu!'s header score), highlight selection has no objective ground truth. Exhibit enforces four testable invariants instead:

1. **Every clip carries its reason:** Reasons are part of the output, not hidden heuristics.
2. **Deterministic selection:** The same replay always yields identical spans.
3. **Inspectable without rendering:** `--json` exposes spans and reasons in milliseconds for tests and review; `--survey` measures distribution shifts across a corpus.
4. **Tests assert behaviour, not taste:** Tests verify concrete rules (for instance, a late choke beats a quiet stretch), never subjective aesthetics.

## Input signals

All signals come from data the simulator already computes:

| Signal | Source |
| --- | --- |
| Kiai sections and musical meter | `Timeline::timing` |
| Breaks and hit objects (circles, sliders, spinners) | `Timeline::breaks`, `Timeline::objects` |
| Combo runs and break points | `GameState::combo_chains` |
| Cursor path over time | `GameState::cursor_track` |
| Judged hits, misses, slider parts and signed hit error | `Judge::events`, `Event::error_ms` |
| Refused clicks (notelock / shakes) | `Judge::shakes` |

## Scorers and facets

Each scorer is an independent function emitting `(from_ms, to_ms, score, reason)` plus an anchor placement hint (where inside the clip the moment belongs, such as 2/3 into the clip for `choke` or on the final frame for `peak`). Scorers belong to one of three facets tracked by `--survey`:

- **Run facet** (outcome of the play):
  - `choke`: combo break ending a long run, weighted by run length and proximity to the end. Highest weight ceiling.
  - `finale`: how the play ended (moment of death for fails, or arrival of a strong pass; weak low-accuracy finishes receive no clip). Second in weight table under `choke`.
  - `peak`: end of the longest combo run.
  - `scramble`: cluster of misses and refused clicks.
- **Hand facet** (how the player moved and clicked):
  - `travel`: actual cursor distance from replay frames (catches sparse cross-screen jump maps where object density is low). Spinners are excluded so 200 spinner revolutions never masquerade as the hardest jump section.
  - `tapping`: actual key-press rate from replay inputs (catches stacked bursts that look flat to `travel` and differs from long-slider `storm`). Spinners excluded.
  - `precision`: sustained run of clicks with unusually low absolute timing error relative to the player's own average.
- **Map facet** (same timestamps for every player):
  - `kiai`: mapper-marked musical peaks.
  - `storm`: local object density (weighted for sliders).
  - `opening`: beginning of the play, graded on opening density and placed last in the weight table so it fills spare room without displacing stronger moments.

## Selection algorithm

1. **Absolute 0 to 1 scoring with saturating curves:** Each scorer outputs an absolute strength in `0..1` rather than normalising against its own best candidate (self-normalisation forced a flawless play to emit a "choke" clip and inverted the weight table). Play-side scorers pass through saturating curves with explicit half-points so real achievements (such as a third-of-map combo or a cluster of 3 misses in 70 notes) compete fairly against map-side maxima.
2. **Facet-wide and scorer repetition decay:** Taking a clip discounts further candidates from the same scorer, from the same time neighbourhood, and from the same **facet** (`run`, `hand`, `map`), except at play edges (`opening` and `finale`). Across 123 surveyed reels, adding saturating curves and facet decay shifted clip mix from 19% run / 40% hand / 42% map (with 16% of reels showing zero run clips) to 31% run / 41% hand / 28% map (down to 1% before merging, and 0% after merging), while cutting near-duplicate `storm`/`travel` pairs from 59 to 38.
3. **Worth floor and importance-scaled length:** Selection stops when candidates fall below `--worth` (`0.25` default), rather than padding short clean plays or truncating marathons to a fixed timer. `--for` acts as a safety ceiling (default 2 minutes). More important moments receive longer clips (up to `1.75x` base length, computed from pre-decay score). Measured across 70 replays, reel lengths naturally ranged from 19 s to 76 s.
4. **Controlled overlap merging:** When a candidate overlaps an already-chosen clip, instead of dropping it, Exhibit merges the two into one extended clip carrying both reasons if all three rules hold: it overlaps **exactly one** clip, comes from a **different scorer**, and its anchor sits at least **1/3 of a clip away** (preventing duplicate `peak` + `choke` captions at the exact same instant). Across 123 reels this produced 239 dual-moment clips and eliminated reels with no run clip.
5. **Chronological order and musical snapping:** Chosen clips are sorted chronologically so the reel never jumps backwards. Start cuts snap to a **bar** (falling back to a beat) within `1/10` of the clip's length (landing on a bar in 64% of cuts across 123 reels). Clips clamped to either edge of the play (`opening`, `finale`) are never snapped so the finale is not clipped before the final note.

## Video stitching and audio sync

Each clip renders through the standard `dossier video` path and is stitched in a second FFmpeg pass with black fades at start/end and **0.4 s crossfades on both audio and video**. Matching video overlap to audio overlap is mandatory; overlapping audio alone drifts sync by 0.4 s per cut. Rendering per clip and re-encoding once keeps each clip's sought, rate-adjusted audio path isolated without complicating the core audio mixer.

## Deferred features

- **Slow-motion rewind at the first mistake:** Ramping speed down, rewinding and replaying a miss slowly requires three structural changes: stepped `atempo` audio ramps (like the existing 10-step fail wind-down), breaking the monotonic `Plan::map_time_of` assumption (same map timestamp appearing twice), and higher per-second frame draw cost (`4x` frames at quarter speed).
- **On-screen reason captions:** Reasons are already emitted in `--json`; visual caption design waits until selection behaviour stabilises.
- **Cross-replay comparison:** Picking highlights across multiple replays of the same map shares the same scorers but is a separate feature.
