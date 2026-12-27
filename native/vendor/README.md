# Vendored crates

## iced_wgpu 0.14.0

The renderer of iced 0.14, patched for canvas geometry (meshes), image
storage and hardware-only headless rendering. It replaces the crates.io copy through `[patch.crates-io]` in
`native/Cargo.toml`. The upstream licence is in `iced_wgpu/LICENSE`.

### Why

With antialiasing on, stock `iced_wgpu` draws every layer that holds meshes
like this: it ends the frame's render pass, draws the layer's meshes into a
multisampled texture the size of the whole window, resolves it, draws the
result over the frame in a second full-screen pass, and begins the frame's
pass again. On a Retina screen that is about 1.3 ms for the first such layer
and 0.4 ms for each next one, however small the canvases are. `stack!`
children after the first, scrollables and clipped containers are layers, so
the application's screens had 13 to 22 of them: a screen took 25 ms where an
empty one takes 8 (frames measured with readback at 1440×900 at 2×).

### What changed

The mesh changes live in `src/lib.rs` (`render_meshes` and the mesh branch of
`render`), `src/triangle.rs` and `src/triangle/msaa.rs`.

- Before the frame's pass, each layer's meshes get their footprint: the
  snapped clip rectangles of its meshes, overlapping ones merged into one.
- A layer goes into the first *group* none of whose footprints overlap its
  own. Each group is one pass into the shared multisampled texture, resolved
  into a texture of its own, and the multisampled samples are discarded.
- In the frame's pass, at the place where the layer's meshes used to be drawn
  (after its quads, before its primitives, images and text), the layer's
  footprint rectangles are copied from its group's texture under a scissor.
  The frame's pass is never ended, so a layer still draws exactly where it
  did.
- Without antialiasing the stock path is kept.
- `Headless::new` rejects adapters with `DeviceType::Cpu`. GPU tests and card
  exports fail if hardware is unavailable; they cannot pass via software Vulkan.

Overlapping layers are in different groups, so nothing is ever copied twice
and nothing leaks from one layer into another's pixels. A screen needs 2 to 4
groups, and the same screens cost 8 to 10 ms where they cost 17 to 25.

### Image storage

- `src/image/cache.rs` measures raw RGBA handles from the dimensions and
  pixel count. Measuring an offscreen row no longer makes the raster cache
  retain its pixel buffer. Decoding still happens for encoded images.
- Worker uploads use an atlas sized to the image. Keep the width and height
  separate through allocation, texture copies and UV coordinates in
  `src/image/atlas.rs`, `src/image/atlas/` and `src/image/mod.rs`. The shared
  atlas remains square. Images larger than the atlas limit use square
  layers and the existing fragmentation path.
- `src/image/raster.rs` checks for expired entries after 12 rendered frames
  without an insertion. Active allocations and entries used since the previous
  sweep survive. This requires no extra redraws while the app is idle.

### Checked

- The original mesh comparison covered 48 `main-*` states drawn with
  `ICED_TEST_BACKEND=wgpu` and found identical pixels before and after grouping.
- `tests/layers.rs` stacks nine layers, canvases and translucent quads, in a
  fixed order and requires the canvases to land where quads of the same order
  land. It fails with the grouping broken (a pixel 34 off), and now runs only on hardware `wgpu`. Run it after touching this crate.
- The same test target checks release of offscreen pixel buffers, invalid
  dimensions and all four corners of wide, tall and fragmented images.
  `tests/renderer_memory.rs` covers the MSAA retention policy.

### Upgrading iced

Check the mesh, image, retention and hardware adapter changes separately
when porting to a new `iced_wgpu`. Run both test targets on the updated
renderer and compare a memory walk with the previous build.
