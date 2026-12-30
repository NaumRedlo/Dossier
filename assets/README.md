# Assets

Files that the renderer and desktop app load from disk or embed at build time, separate from player skins.

## `fonts/`

Every font in this folder is licensed under the SIL Open Font License 1.1, with its licence file stored next to the font.

### Renderer HUD fallback chain

The replay renderer treats its four HUD faces as a fallback chain rather than a single font choice. For each character it draws, it checks the fonts in order and picks the first one that contains the glyph:

| Font file | Role in the chain |
| --- | --- |
| `VarelaRound-Regular.ttf` | Primary face for HUD numbers (score, accuracy, combo, counters), mod acronyms and Latin player names |
| `Commissioner-Regular.ttf` | Cyrillic characters (absent from Varela Round) |
| `MPLUSRounded1c-Regular.ttf` | Kana and 4,954 kanji for Japanese titles |
| `JetBrainsMono-Bold.ttf` | Final fallback so a single missing glyph does not drop the whole line |

`dossier-produce` searches for these fonts beside the binary, in `assets/fonts` next to the binary, and in the source checkout. If no fonts are found, the play still renders, but HUD text is omitted.

Font override nuances:

- `--font <path>` prepends a custom face to the front of the chain for a single command.
- `$DOSSIER_FONT` prepends a custom face globally and **takes precedence over automatic discovery**. Check this environment variable first if renders unexpectedly use another font.

### Embedded fonts

Several faces in `assets/fonts/` are compiled directly into the binaries via `include_bytes!`:

- `JetBrainsMono-ExtraBold.ttf` is embedded in `crates/dossier-render` for procedural mod badges.
- `Commissioner-Regular.ttf`, `Commissioner-SemiBold.ttf`, `IBMPlexMono-Regular.ttf`, `IBMPlexMono-Bold.ttf`, `MPLUSRounded1c-Regular.ttf` and `Nunito-ExtraBold.ttf` are embedded in `native/` for desktop UI text, monospaced values and difficulty pills.

### Licensing rule

Only fonts whose licence explicitly permits redistribution belong in this repository. Non-redistributable fonts (such as Torus Notched or retail faces like Proxima Soft) must never be committed or shipped in releases.

## Mod icons and UI marks

Desktop UI mod icons, OS marks and player glyphs live under `native/assets/` (`native/assets/mods/`, [marks](../native/assets/marks/README.md) and [player](../native/assets/player/README.md)). The replay renderer draws its mod badges directly using `JetBrainsMono-ExtraBold.ttf`.

## `hitsounds/`

Intentionally empty; see [hitsounds/README.md](hitsounds/README.md) for the expected sample filenames and synthesis fallbacks.
