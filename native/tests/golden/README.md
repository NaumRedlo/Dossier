# Golden frames

All UI snapshot tests run exclusively through `wgpu` on a hardware GPU. `tiny-skia` is not included in the app build, and CPU adapters (including software Vulkan) are rejected. If no hardware GPU is available, the test fails rather than falling back to software rendering.

## Running golden checks

```sh
DOSSIER_GOLDEN_REVIEW=/private/tmp/dossier-review cargo test --manifest-path native/Cargo.toml --test golden -- --test-threads=1
```

Current frames are written to `DOSSIER_GOLDEN_REVIEW` (or a PID-named temporary folder when unset). Missing, damaged or mismatched goldens fail the test; running tests never creates or overwrites goldens automatically.

## Inspecting a single state or matrix

Render one frame directly:

```sh
cargo run --manifest-path native/Cargo.toml --example ui_preview -- main-prefs /private/tmp/dossier-gpu
```

Optional overrides:

- `DOSSIER_PREVIEW_SIZE=980x720` sets the window dimensions.
- `DOSSIER_PREVIEW_LANG=ru-RU` or `en-US` sets the interface language.
- Trailing arguments simulate interaction after the output path: `scroll 500`, `drag 220 105 100 400`, or `scroll-drag 1200 250 240 70 500`.

For the full size and language matrix, run:

```sh
bash tools/preview-design.sh /private/tmp/dossier-design
```

## Updating goldens

1. Inspect every newly generated PNG to confirm the visual change is intentional.
2. Copy the reviewed PNGs into `native/tests/golden/` manually, preserving the `-wgpu` suffix.
3. Never rename old CPU frames into `-wgpu` goldens.

Frame export writes each PNG to a temporary file before replacing the target.

## CI and GPU runners

Standard Windows, Linux and macOS CI runners compile all tests but do not run GPU snapshots. Full native GPU checks live in a separate job targeting a runner labelled `self-hosted` and `dossier-gpu` (requiring a hardware GPU, working driver and build dependencies, including `libasound2-dev` on Linux).

Because no such runner is registered yet, that job runs only on manual `workflow_dispatch` (since 7 November 2026) and never executes pull request code. Until a GPU runner is connected, run the golden suite locally before releases.
