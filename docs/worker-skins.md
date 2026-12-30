# Player skins and bot render workers

How the `1984` Telegram bot and Dossier's desktop render workers handle custom player skins, video leaderboards, audio loudness and hardware encoding.

## Uploading and choosing skins

Any member of a Telegram group shared with the `1984` bot can send an `.osk` file or a ZIP containing a single skin folder. After validation, the skin is stored for the sender and automatically selected for their future renders. Inside `sts` -> *Render skin*, players can choose between shared skins, their own uploads and Dossier Default.

Nuances:

- Uploads are content-addressed by hash. Re-uploading a skin under the same filename never overwrites an archive used by a queued job.
- Uploading a skin does not trigger a render; send an `.osr` replay afterwards.

## Job contract and cache validation

`POST /render/claim` preserves its existing response shape and adds a `skin` object when a custom skin is selected:

```json
{
  "skin": {
    "name": "Player skin",
    "hash": "<SHA-256 of the archive, 64 hex characters>",
    "size": 123456
  }
}
```

A `skin: null` field means Dossier Default.

Worker handling:

1. Download the archive from `GET /render/job/{id}/skin` using the standard Bearer token and `X-Render-Worker` header. Only the worker currently holding the job can fetch it.
2. Verify the declared byte size (when present) and content hash. Both SHA-256 and legacy MD5 hashes are accepted.
3. Unpack into a temporary folder and verify the archive contains exactly one skin (optionally inside a single nested directory).
4. Promote the unpacked directory into the cache only after verification succeeds; incomplete legacy cache entries are re-downloaded. Colours and sprites go to the renderer, audio samples to the skin sound loader.

## Leaderboard, loudness and GPU encoding

- **Video leaderboard (added 30–31 October 2026):** Jobs can carry a `leaderboard` array of up to 50 top scores on the map (player name, classic score, accuracy percentage, mods excluding `CL`). Players choose the source in `sts` -> *Leaderboard in the video*: global top (`GET /beatmaps/{id}/scores`) or their pinned chat's top (osu!standard only, while they remain in that chat, falling back to global top if nobody in the chat has played the map). The player themselves is excluded from the rival list. Older Dossier versions ignore this field safely.
- **Audio loudness:** Bot-rendered videos are normalised to `-16 LUFS` (down from `-14 LUFS`, roughly 80% of the previous loudness). Adjusting music and hitsound sliders does not change final output loudness because the mixed track is levelled to the target afterwards.
- **Hardware encoding:** The *Encode video on the graphics card* switch in the *Render* tile applies to bot jobs as well. Before its first render, Dossier runs a two-frame probe against system encoders: VideoToolbox on macOS; NVENC, AMF and Quick Sync on Windows; NVENC and Quick Sync on Linux. The first passing encoder is cached until restart; otherwise x264 CPU encoding is used. Note that frame rasterisation still runs on the CPU.

## Limits and deployment notes

- **Upload and storage caps:** Bot default max upload is 64 MiB (`RENDER_SKIN_MOST`, hard cap 256 MiB) and 512 MiB total storage per player (`RENDER_SKIN_STORAGE_MOST`). Limits are enforced even when HTTP `Content-Length` or Telegram's declared file size is missing.
- **Unpack caps:** Both bot and worker cap unpacked output at 512 MiB and 8,192 entries, rejecting symlinks and path-traversal entries.
- **Deployment order:** Deploy and restart the bot first, then update desktop apps running render workers. Local tests do not substitute for an end-to-end Telegram upload, worker download and video delivery check on the live server.
