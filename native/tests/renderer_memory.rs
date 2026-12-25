// Exercise the vendored renderer's frame history in the normal native test suite.
// No adapter or graphics context is needed to verify the retention policy.
#[path = "../vendor/iced_wgpu/src/triangle/msaa/retention.rs"]
mod retention;
