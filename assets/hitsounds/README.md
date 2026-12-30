# Hit sounds

Custom sample packs follow osu!'s naming convention: `{set}-hit{sound}.wav`, combining `normal`, `soft` and `drum` with `normal`, `whistle`, `finish` and `clap`, plus an optional `{set}-slidertick.wav`.

No samples are bundled in this directory. Player skins supply their own hit sounds, and you can also override them from the CLI:

- `--samples <dir>` loads WAV samples from any folder.
- `--kit <name>` selects a synthesised sample pack.

Any sample missing from a skin or custom folder falls back to synthesis, so partial sets and empty folders still render cleanly.
