# Closed duel testing

Procedure for checking the duel catalogue and running a closed two-player test on the `1984` server.

## Active slots and pool rules

- **Working duel slots (9):** `NM1–NM4`, `HD2`, `HR2`, `DT1`, `DT2` and `TB`.
- **Catalogue-only labels:** `FM1–FM3` follow OWC free-mod rules (`HD`, `HR` or `HD+HR`): `FM1` tests aim (`NM1`/`HD1`/`HR1`), `FM2` tests precision and reading (`HR2`/`HD2`), `FM3` tests technique (`NM4`/`HD3`/`HR3`). The catalogue has no `FM4`, `EZ` or `FL` slots.
- **Corridor minimum:** A pool builds only when every working slot's corridor holds at least 5 distinct admitted maps. An empty slot is never filled with a random map from another category.
- **Admission rules:** Human-confirmed maps are admitted immediately without retraining. Kamerton's own assignments and newly discovered ranked maps enter pools only in slots where at least 10 of its confident predictions were reviewed with at least 90% accuracy. `TB` is never filled from uncertain predictions.
- **7+2 composition:** Each pool draws 7 maps from the curated catalogue and up to 2 newly ranked maps found by Kamerton (falling back to 1 or 0 if found maps do not fit the corridor).

## 1. Dry-run catalogue probe

After updating the `1984` server repository, test pool generation without creating a match or opening a room:

```sh
venv/bin/python -m scripts.duel_probe --first 5.5 --second 5.8 --human-only
```

Nuances:

- The probe uses synthetic, flat skill levels across every slot.
- It reads the catalogue, writes nothing and does not contact Bancho. Output shows status, selected maps and missing slots.
- It does **not** verify IRC connectivity, room creation or real player profiles.
- If a pool fails to build, verify that the catalogue has admitted ranked maps, slot assignments for all 9 working slots, and mod analyses for the target range. Prefer human-confirmed maps (`--human-only`) for initial closed tests.

## 2. Live two-player test

Have two testers with linked osu! accounts create an unrated direct challenge in Dossier's *Duels* section and verify the full lifecycle:

1. Challenge acceptance and pool generation.
2. Downloading maps, drafting (bans and picks) and room creation.
3. Playing rounds, official result verification and match cancellation.

Note: Local generator tests do not verify VPS coordinator state or live Bancho IRC room creation. Always test the full loop against the deployed server.

## 3. Feature version upgrades and retraining

Whenever a server update bumps `FEATURE_VERSION` (for example, adding rhythm features in `features-v3`), older models will not load against the new feature schema:

1. Recompute stored analyses from saved `.osu` files:
   ```sh
   python scripts/duel_corpus.py reanalyse
   ```
2. Retrain and publish Kamerton.

Until a new model is published, only human-confirmed maps are eligible for pools. Check which slots currently allow automatic admission in the *Auto admission* column on the *Model* tab of the Balance desk.
