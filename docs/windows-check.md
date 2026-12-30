# Checking Witness and window behaviour on Windows

10-minute verification checklist for Windows testers after a release. Nothing in this test modifies osu!stable or your account.

## Prerequisites

- Windows 10 or 11 with a standard osu!stable installation.
- The target Dossier prerelease installed, launched once and paired to the bot (*Settings* -> *Bot* tile).
- `witness.exe` unpacked by Dossier on first launch at `%USERPROFILE%\.dossier\bin\witness.exe`.

## Part 1: Witness diagnostic report

`witness.exe --report` reads only osu!stable process memory plus two config lines (build version and username), never login credentials.

1. Start osu!stable and wait until the main menu loads.
2. Open Command Prompt (`Win+R`, `cmd`) and run:
   ```bat
   "%USERPROFILE%\.dossier\bin\witness.exe" --report 120
   ```
3. During those 2 minutes:
   - Open song select and highlight several maps.
   - Play one map for ~30 seconds and let it fail (or press `Esc` and quit).
   - Watch any replay for a few seconds and exit.
4. Copy the entire terminal output.

How to read the output:

- `the client runs from`: must match your actual `osu!.exe` directory.
- `the client's build is`: read from `osu!.<user>.cfg` (`not told` means the config file was not found).
- `signature ...: N found in code`: each of the 5 signatures must be at least `1` after the main menu appears (`0` means that code pattern moved in your build).
- `[ 12 s] screen ...`: logged on each state change. During gameplay, health must change and the replay flag must read `not watching` while playing and `watching a replay` while watching a replay.
- Final 4 summary lines: `health: a play was seen and the health bar could not be read` flags a memory-offset mismatch for the life bar.

## Part 2: Integration inside Dossier

Keep osu!stable and Dossier running together:

1. **Connection status:** In *Settings* -> *Witness*, confirm it shows connected and displays `Client version: ...`.
2. **Song select card:** Hover a map in song select for ~1 second. A chat leaderboard card should appear at the bottom-left of Dossier and vanish when leaving song select. Confirm *Show the chat at song select* disables it.
3. **Live feed report:** Play a map to completion. Within a few seconds, the score should appear in the chat feed marked as seen by Witness.
4. **Journal replay capture:** Enable *Save a replay of every play to the journal*, fail a map, and verify the replay appears in the journal under your username.

## Part 3: Window, tray and Alt+Tab behaviour (0.95.0+)

1. **Single instance and tray restore:** Enable *Minimize to tray on close*, close Dossier so it moves to the tray, then launch Dossier again from its shortcut. The existing window must reappear with only one tray icon. Launching a third time while visible must only focus the existing window.
2. **Fullscreen Alt+Tab:** Run osu!stable in fullscreen (ideally at a different resolution than your desktop) and `Alt+Tab` between osu! and Dossier ~12 times, testing both minimised and maximised Dossier states. Window caption buttons (minimise/maximise/close) must stay aligned and header tabs must respond to every click.

If Part 3 fails, note your monitor count, resolutions, DPI scaling (`125%`, `150%`, etc.) and game resolution, then reproduce once with frame logging enabled and attach the log:

```bat
set DOSSIER_FRAMES=%USERPROFILE%\dossier-frames.txt
"path\to\dossier.exe"
```

## What to send back

- Full text output of Part 1 (`--report 120`).
- Pass/fail notes for every step of Parts 2 and 3 (screenshots help most for visual glitches).
- `%USERPROFILE%\dossier-frames.txt` if Part 3 reproduced a window/click bug.
