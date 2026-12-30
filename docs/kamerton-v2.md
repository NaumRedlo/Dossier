# Kamerton v2: stacked skills, rhythm features and extra slots

Architecture notes and OWC benchmarks for Dossier's slot classifier (`1984` server code in `services/duels`, reviewer interface in `native/src/desk_screen.rs` and `native/src/desk_screen/`).

Guiding rule: architecture changes are accepted only when they show a measurable gain on identical held-out OWC year splits.

## Current status

- **Accepted architecture (`kamerton.StackedModel`):** Two-stage stacking (`skills -> slots`). Stage 1 predicts ten skills from NoMod and DT features (trained out-of-fold by mapset third); stage 2 is the slot logistic regression taking both raw features and stage-1 skill estimates.
- **Rejected architecture (`skill x mod` product):** Dropped after benchmark regression (see [Measurement of 27 October 2026](#measurement-of-27-october-2026)).
- **Accepted rhythm features (`features-v3`):** Only triplet share and grid-change rate enter the model; the remaining seven rhythm fractions stay stored in the analysis for future experiments without recomputing.
- **Extra slot:** Implemented in storage, training (`SECONDARY_SHARE = 0.25`), generator fallback and catalogue display (`5 +2`).

## Why one hard label per map was limiting

Original Kamerton used a single multiclass logistic regression mapping beatmap features directly to one slot, pushing the chosen slot toward 1 and every other slot toward 0. Three issues followed:

1. Slots combine a **skill** and a **mod** (for example `NM1` and `HR1` both test aim), so treating them as unrelated classes split an already small dataset.
2. A map legitimately fitting two slots became a negative training example for its second slot.
3. Rare slots (`HR1`, `HD1`, `DT3`, `FM1–FM3`) lacked enough examples to meet criterion M04 (at least 30 checked maps per slot).

## Skill taxonomy and transparent signatures

A skill describes what a map tests independently of mods. Combined slots split weight across two skills:

| Skill | What it tests | Slots (weight) |
| --- | --- | --- |
| `aim` | Long jumps, sharp angle changes, arm load | `NM1`, `DT1`, `HR1`, `HD1` (steady aim), `FM1` |
| `stream` | Long even runs of notes | `NM2` |
| `alt` | Spaced mid-tempo runs | `NM3`, `HD3` (1/2) |
| `speed` | High tap density and tapping stamina | `NM5`, `DT2` |
| `burst` | Short fast runs of 3–8 notes | `DT3` |
| `tech` | Rhythm changes, sliders, unusual patterns | `NM4`, `HD3` (1/2), `HR3`, `DT4` (1/2), `FM3` |
| `reading` | Screen density, overlaps, low AR | `HD2`, `NM6` (1/2), `FM2` (1/2) |
| `gimmick` | Unusual patterns and anti-mod design | `NM6` (1/2), `DT4` (1/2) |
| `precision` | Small circles and exact cursor transitions | `HR2`, `FM2` (1/2) |
| `mix` | Balanced mix of skills and map length | `TB` |

By OWC rules, FreeMod allows `HD`, `HR` or `HD+HR` (`FM1` = aim, `FM2` = precision/reading, `FM3` = technique; `FM4` is unused). `stream`, `alt`, `speed` and `burst` stay distinct because pool slots separate those tasks.

### Handcrafted skill signatures

Before training, each skill has a fixed-sign formula over corpus-normalised features (median and interquartile range via `Normaliser`, scaled to `0–1`):

- `aim`: p90 jump distance in object radii, peak 2 s aim load, low stream share.
- `stream`: stream share plus runs of 16–31 and 32+ notes.
- `alt`: stream activity combined with above-usual spacing inside runs.
- `speed`: short median interval, 10 s tap load, share of loaded time.
- `burst`: runs of 3–5 and 6–15 notes with short median pauses between runs.
- `tech`: p90 rhythm changes, slider share, slider speed and repeats.
- `reading`: p90 simultaneously visible objects, overlaps, long approach time.
- `precision`: effective CS and distances in radii at small circle radius.
- `mix`: map length and evenness of load over 30 s with no single dominant skill.

Signatures serve as interpretable features for the model, readable hints for reviewers, and testable priors measured by AUC against labelled slots.

## Extra slot rules

- Every assignment has one main slot and at most one extra slot (stored as an ordered list so capacity can expand later without a migration).
- Only a human reviewer sets an extra slot; Kamerton suggests one when the runner-up is close to the top choice.
- The pool generator uses a map's extra slot only with a surcharge when the main slot's corridor lacks candidates. A beatmap never appears twice in one pool.
- The catalogue displays extra-slot counts separately (for example `5 +2`).
- Player feedback ("does not fit the slot") attaches to the slot the map was actually played in.
- During training, both layers of `StackedModel` learn both targets explicitly: the extra slot receives `SECONDARY_SHARE` (`0.25`) and the main slot receives `0.75`. Adding an extra slot changes the data fingerprint and triggers retraining. In evaluation reports, `admitted.acceptable` measures the share of admitted maps landing in either their main or extra slot.

## Benchmarks and architectural decisions

All benchmarks hold out one OWC year at a time with zero beatmapset overlap between training and validation, passing all models through one shared decision path (`kamerton.decide`, enforcing hard `HD2` and `HR2` rules). OWC labels are original tournament slot numbers rather than verified skills, so final validation still depends on reviewer labelling.

To reproduce on the server database:

```sh
python scripts/duel_corpus.py compare
```

### Measurement of 27 October 2026

Corpus: 566 OWC 2021–2025 maps (`load_corpus`, files from `osu.direct`; 40 maps unavailable), `features-v2` after `reanalyse`.

| Metric (287 working-slot maps / 566 total) | Baseline Kamerton | Skill x mod | Skills -> slots (`StackedModel`) |
| --- | ---: | ---: | ---: |
| Working slots: macro-F1 | 0.803 | 0.711 | 0.802 |
| Right slot in top 2 | 0.83 | 0.79 | 0.83 |
| Admitted to duels | 123 (43%) | 33 (11%) | 148 (52%) |
| Precision of admitted | 0.94 | 0.85 | 0.95 |
| Confident admissions | 50 (17%) | 7 (2%) | 82 (29%) |
| Precision of confident | 0.92 | 1.00 | 0.95 |
| Refusals (out of range / non-working / low confidence) | 6 / 43 / 115 | 14 / 46 / 194 | 5 / 48 / 86 |
| Full catalogue (566): macro-F1 over working slots | 0.654 | 0.570 | 0.664 |
| Full catalogue (566): macro-F1 over all 21 classes | 0.393 | 0.345 | 0.397 |

Note on evaluation fix: an earlier run counted out-of-range predictions as confident (88 confident at 0.93 precision for stacking) and miscomputed the 21-class row over working slots only. Reports now strictly separate catalogue classification (`macro_f1`, `macro_f1_all`) from live admission (`admitted` share, precision and refusal breakdown).

Conclusions:

- **Rejected (`skill x mod` product):** Estimating skills from mod-adjusted features conflated skill with mod (for instance `HR` multiplying CS by 1.3 or `DT` raising AR), OWC slot numbers do not map cleanly onto a strict skill-times-mod grid, and multiplying probabilities across 21 classes smeared confidence.
- **Accepted (`StackedModel`, `skills -> slots`):** Matches baseline macro-F1 while producing 1.6x more confident admissions with higher precision (0.95 vs 0.92). Improved `HD2`, `HR2`, `NM1` and `HR1`; `NM3` and `DT3` dipped and became the next tuning targets.
- **Signature AUCs against OWC labels:** `precision` 0.98, `stream` 0.85, `reading` 0.85, `mix` 0.76, `tech` 0.75, `burst` 0.75, `speed` 0.74, `aim` 0.69. `alt` (0.45) and `gimmick` (0.52) need revised formulas built from NoMod features.

### Measurement of 29 October 2026 (rhythm features)

Corpus: 602 OWC 2021–2026 maps from allowed mirrors, leave-one-year-out cross-validation. `features-v3` extracts per-pair beat fractions (`1/2`, `1/4`, `1/3`, `1/6`, `1/8`, whole beat, other), triplet share, grid-change rate, pauses and BPM change count. Rhythm features became essential for `NM3`, which has increasingly used `1/3` alternating since 2023.

| Working slots | `features-v2` | All 9 rhythm features | Triplets + grid changes |
| --- | ---: | ---: | ---: |
| macro-F1 | 0.820 | 0.807 | 0.817 |
| Admitted to duels (count, precision) | 174, 0.943 | 171, 0.953 | 173, 0.954 |
| Confident (count, precision) | 98, 0.949 | 102, 0.971 | 103, 0.971 |
| `NM3` F1 | 0.676 | 0.667 | 0.706 |
| `NM4` F1 | 0.757 | 0.833 | 0.806 |
| `HD2` F1 | 0.812 | 0.727 | 0.824 |

Conclusion: feeding all nine rhythm features into ~600 training maps added noise and hurt `HD2` and `NM2`. Only triplet share and grid-change rate were enabled in the model; the rest stay stored in `map_analysis` for future evaluations.
