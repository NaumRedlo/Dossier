# Judging the corpus with danser's ruleset

`danser-go` is one of the primary references for Dossier's osu!standard simulation, and this harness measures it directly on the replay corpus rather than relying on source inspection alone.

## How it works

`danser`'s CLI requires a window, whereas its ruleset packages can be driven as a library. `main.go` invokes the ruleset the same way `app/dance/rcontroller.go` does, running click, normal and post steps once per replay frame in that exact order (the order is load-bearing), and prints the judgement counts as JSON.

The goal is a three-way comparison across the same replays: replay header counts, Dossier's judgement counts, and `danser`'s judgement counts.

## Why it does not run on macOS

The limitation is in `danser-go`, not in this harness:

1. `beatmap.ParseObjects` creates hit objects, and `BeatMap.Reset()` calls `SetDifficulty` on each object.
2. Inside `SetDifficulty`, hit circles immediately request skin textures and fonts:

```go
circle.hitCircleTexture = skin.GetTexture(name)
circle.comboText = sprite.NewTextSpriteSize(..., skin.GetFont("default"), ...)
```

3. Loading the texture atlas calls `gl.GetIntegerv`, which segfaults without an OpenGL context. Returning `nil` from the font lookup also crashes because the result is dereferenced immediately, and skipping `Reset()` causes a nil dereference inside the ruleset because object difficulty fields stay uninitialised.
4. Upstream provides no macOS build and ships BASS binaries only for Linux (`.so`) and Windows (`.dll`), so building a headless darwin path is not practical.

## Running on Linux

Run the harness on a Linux host (such as the bot's server):

```sh
git clone --depth 1 https://github.com/Wieku/danser-go.git
cp tools/danser-judge/main.go danser-go/cmd/judge/main.go
cd danser-go && go build -o judge-cli ./cmd/judge
./judge-cli <map.osu> <replay.osr>
```

Input requirements:

- Pass extracted `.osu` files (one per replay, matching the `file` line printed by `dossier judge`) rather than `.osz` archives.
- Audio files are not needed, so the corpus can be checked without copying song assets.
