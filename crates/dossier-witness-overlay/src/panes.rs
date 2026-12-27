use std::collections::HashMap;
use std::ffi::c_void;

use dossier_hud::hold::{Chord, Keys};
use dossier_hud::Sprite;

const POPUP: u32 = 0x8000_0000;
const STATIC_NOTIFY: u32 = 0x0100;
const LAYERED: u32 = 0x0008_0000;
const TRANSPARENT: u32 = 0x0000_0020;
const TOPMOST: u32 = 0x0000_0008;
const NO_ACTIVATE: u32 = 0x0800_0000;
const TOOL_WINDOW: u32 = 0x0000_0080;
const HIDE: i32 = 0;
const SHOW_NO_ACTIVATE: i32 = 4;
const BY_ALPHA: u32 = 2;
const REMOVE: u32 = 1;
const ABOVE: u32 = 3;
const ON_TOP: isize = -1;
const KEEP_PLACE: u32 = 0x0001 | 0x0002 | 0x0010 | 0x0200;
const LOOKED_AT_MOST: usize = 4096;
const TAB: i32 = 0x09;
const OTHERS: [i32; 5] = [0x10, 0x11, 0x12, 0x5B, 0x5C];
const SHIFT: i32 = 0x10;
const CTRL: i32 = 0x11;
const ALT: i32 = 0x12;
const WINDOWS: [i32; 2] = [0x5B, 0x5C];
const HIDE_KEY: i32 = 0x48;
const BOARD_KEY: i32 = 0x44;
const PROFILE_KEY: i32 = 0x50;
const HELP_KEY: i32 = 0x70;
const PREVIEW_PP_KEY: i32 = 0x4A;
const PREVIEW_RATE_KEY: i32 = 0x55;
const BIGGER: [i32; 2] = [0xBB, 0x6B];
const SMALLER: [i32; 2] = [0xBD, 0x6D];
const LEFT_BUTTON: i32 = 0x01;
const LEFT_DOWN: u32 = 0x0201;
const LEFT_DOUBLE_CLICK: u32 = 0x0203;
const RIGHT_DOWN: u32 = 0x0204;
const RIGHT_DOUBLE_CLICK: u32 = 0x0206;
const EX_STYLE: i32 = -20;
const NO_SIZE_NO_ORDER_NO_ACTIVATE: u32 = 0x0001 | 0x0004 | 0x0010;
const KEPT_IN_SIGHT: i32 = 48;

fn visible_axis(position: i32, origin: i32, extent: i32, size: i32) -> i32 {
    let keep = KEPT_IN_SIGHT.min(extent / 2).min(size);
    position.clamp(origin + keep - size, origin + extent - keep)
}

#[test]
fn restored_plates_remain_reachable_on_a_smaller_monitor() {
    assert_eq!(visible_axis(1800, 0, 800, 200), 752);
    assert_eq!(visible_axis(-2200, -800, 800, 200), -952);
    assert_eq!(visible_axis(30, 0, 800, 20), 30);
}
const LAYOUT_FILE: &str = "witness-overlay-layout.txt";

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Size {
    wide: i32,
    high: i32,
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Blend {
    operation: u8,
    flags: u8,
    alpha: u8,
    format: u8,
}

#[repr(C)]
#[derive(Default)]
struct Posted {
    window: isize,
    message: u32,
    first: usize,
    second: isize,
    time: u32,
    point: Point,
    private: u32,
}

#[repr(C)]
#[derive(Default)]
struct Picture {
    size: u32,
    wide: i32,
    high: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    across: i32,
    down: i32,
    used: u32,
    important: u32,
    colours: [u32; 3],
}

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(extended: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, wide: i32, high: i32, parent: isize, menu: isize, instance: isize, given: *const c_void) -> isize;
    fn DestroyWindow(window: isize) -> i32;
    fn ShowWindow(window: isize, how: i32) -> i32;
    fn UpdateLayeredWindow(window: isize, onto: isize, at: *const Point, size: *const Size, from: isize, origin: *const Point, key: u32, blend: *const Blend, flags: u32) -> i32;
    fn GetDC(window: isize) -> isize;
    fn ReleaseDC(window: isize, context: isize) -> i32;
    fn PeekMessageW(posted: *mut Posted, window: isize, least: u32, most: u32, how: u32) -> i32;
    fn TranslateMessage(posted: *const Posted) -> i32;
    fn DispatchMessageW(posted: *const Posted) -> isize;
    fn GetForegroundWindow() -> isize;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetClientRect(window: isize, rect: *mut Rect) -> i32;
    fn ClientToScreen(window: isize, point: *mut Point) -> i32;
    fn EnumWindows(each: extern "system" fn(isize, isize) -> i32, given: isize) -> i32;
    fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: isize) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn GetWindow(window: isize, relation: u32) -> isize;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn GetWindowLongPtrW(window: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
    fn SetWindowPos(window: isize, after: isize, x: i32, y: i32, wide: i32, high: i32, flags: u32) -> i32;
}

fn lies_above(window: isize, other: isize) -> bool {
    let mut next = window;
    for _ in 0..LOOKED_AT_MOST {
        next = unsafe { GetWindow(next, ABOVE) };
        if next == 0 {
            return false;
        }
        if next == other {
            return true;
        }
    }
    false
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(context: isize) -> isize;
    fn DeleteDC(context: isize) -> i32;
    fn CreateDIBSection(context: isize, picture: *const Picture, usage: u32, bits: *mut *mut u8, section: isize, offset: u32) -> isize;
    fn SelectObject(context: isize, object: isize) -> isize;
    fn DeleteObject(object: isize) -> i32;
}

struct Search {
    pid: u32,
    window: isize,
    area: i64,
}

extern "system" fn largest(window: isize, given: isize) -> i32 {
    let search = unsafe { &mut *(given as *mut Search) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if pid == search.pid && unsafe { IsWindowVisible(window) } != 0 {
        if let Some((_, _, wide, high)) = area(window) {
            let area = i64::from(wide) * i64::from(high);
            if area > search.area {
                (search.window, search.area) = (window, area);
            }
        }
    }
    1
}

pub fn game_window(pid: u32) -> Option<isize> {
    let mut search = Search { pid, window: 0, area: 0 };
    unsafe { EnumWindows(largest, &mut search as *mut Search as isize) };
    (search.area > 0).then_some(search.window)
}

pub fn area(window: isize) -> Option<(i32, i32, i32, i32)> {
    let mut rect = Rect::default();
    let mut corner = Point::default();
    if unsafe { GetClientRect(window, &mut rect) } == 0 || unsafe { ClientToScreen(window, &mut corner) } == 0 {
        return None;
    }
    (rect.right > 0 && rect.bottom > 0).then_some((corner.x, corner.y, rect.right, rect.bottom))
}

fn key_down(key: i32) -> bool {
    // SAFETY: callers pass Win32 virtual-key constants. No pointers cross the FFI boundary.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    (unsafe { GetAsyncKeyState(key) }) < 0
}

pub fn chord() -> Chord {
    let down = key_down;
    Chord {
        ctrl_shift: down(CTRL) && down(SHIFT) && !down(ALT) && !WINDOWS.into_iter().any(down),
        hide: down(HIDE_KEY),
        board: down(BOARD_KEY),
        profile: down(PROFILE_KEY),
        help: down(HELP_KEY),
        preview_pp: down(PREVIEW_PP_KEY),
        preview_rate: down(PREVIEW_RATE_KEY),
        bigger: BIGGER.into_iter().any(down),
        smaller: SMALLER.into_iter().any(down),
    }
}

pub fn keys(window: isize) -> Keys {
    let down = key_down;
    Keys { key: down(TAB), other: OTHERS.into_iter().any(down), front: unsafe { GetForegroundWindow() } == window }
}

struct Pane {
    window: isize,
    memory: isize,
    bitmap: isize,
    bits: *mut u8,
    size: (u32, u32),
    at: (i32, i32),
    pixels: Vec<u8>,
    base: (i32, i32),
    cross: Option<(i32, i32, i32)>,
    shown: bool,
}

impl Pane {
    fn new(screen: isize) -> Option<Pane> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let title: Vec<u16> = "Dossier Witness\0".encode_utf16().collect();
        // STATIC returns HTTRANSPARENT unless SS_NOTIFY is set. Click-through
        // outside edit mode is still controlled by WS_EX_TRANSPARENT.
        // SAFETY: class and title are NUL-terminated UTF-16 buffers kept alive for the call.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let window = unsafe { CreateWindowExW(LAYERED | TRANSPARENT | TOPMOST | NO_ACTIVATE | TOOL_WINDOW, class.as_ptr(), title.as_ptr(), POPUP | STATIC_NOTIFY, 0, 0, 1, 1, 0, 0, 0, std::ptr::null()) };
        if window == 0 {
            return None;
        }
        let memory = unsafe { CreateCompatibleDC(screen) };
        if memory == 0 {
            unsafe { DestroyWindow(window) };
            return None;
        }
        Some(Pane { window, memory, bitmap: 0, bits: std::ptr::null_mut(), size: (0, 0), at: (0, 0), pixels: Vec::new(), base: (0, 0), cross: None, shown: false })
    }

    fn sized(&mut self, wide: u32, high: u32) -> bool {
        if self.size == (wide, high) && !self.bits.is_null() {
            return true;
        }
        let picture = Picture { size: 40, wide: wide as i32, high: -(high as i32), planes: 1, bits: 32, ..Picture::default() };
        let mut bits = std::ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(self.memory, &picture, 0, &mut bits, 0, 0) };
        if bitmap == 0 || bits.is_null() {
            return false;
        }
        unsafe { SelectObject(self.memory, bitmap) };
        if self.bitmap != 0 {
            unsafe { DeleteObject(self.bitmap) };
        }
        (self.bitmap, self.bits, self.size) = (bitmap, bits, (wide, high));
        self.pixels.clear();
        true
    }

    fn show(&mut self, screen: isize, at: (i32, i32), sprite: &Sprite) -> bool {
        let Some(expected_len) = (sprite.width as usize)
            .checked_mul(sprite.height as usize)
            .and_then(|px| px.checked_mul(4))
        else {
            return false;
        };
        if sprite.width == 0
            || sprite.height == 0
            || sprite.pixels.len() != expected_len
            || !self.sized(sprite.width, sprite.height)
        {
            return false;
        }
        if self.shown && self.at == at && self.pixels == sprite.pixels {
            return false;
        }
        if self.pixels != sprite.pixels {
            let into = unsafe { std::slice::from_raw_parts_mut(self.bits, expected_len) };
            for (to, from) in into.chunks_exact_mut(4).zip(sprite.pixels.chunks_exact(4)) {
                to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
            }
            self.pixels.clone_from(&sprite.pixels);
        }
        let blend = Blend { operation: 0, flags: 0, alpha: 255, format: 1 };
        let done = unsafe { UpdateLayeredWindow(self.window, screen, &Point { x: at.0, y: at.1 }, &Size { wide: sprite.width as i32, high: sprite.height as i32 }, self.memory, &Point::default(), 0, &blend, BY_ALPHA) };
        if !self.shown {
            unsafe { ShowWindow(self.window, SHOW_NO_ACTIVATE) };
        }
        (self.at, self.shown) = (at, true);
        done != 0
    }

    fn extended_style(&self) -> isize {
        // SAFETY: this Pane owns the window, and EX_STYLE selects its extended style.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        unsafe { GetWindowLongPtrW(self.window, EX_STYLE) }
    }

    fn grabbable(&self, on: bool) {
        let style = self.extended_style();
        let wanted = if on { style & !(TRANSPARENT as isize) } else { style | TRANSPARENT as isize };
        if wanted != style {
            // SAFETY: the window is still owned by this Pane and only WS_EX_TRANSPARENT changes.
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
            unsafe { SetWindowLongPtrW(self.window, EX_STYLE, wanted) };
        }
    }

    fn crossed(&self, point: (i32, i32)) -> bool {
        let Some((x, y, radius)) = self.cross.filter(|_| self.shown) else {
            return false;
        };
        let (dx, dy) = (point.0 - (self.at.0 + x), point.1 - (self.at.1 + y));
        dx * dx + dy * dy <= radius * radius
    }

    fn holds(&self, point: (i32, i32)) -> bool {
        let (x, y) = (point.0 - self.at.0, point.1 - self.at.1);
        if !self.shown || x < 0 || y < 0 || x >= self.size.0 as i32 || y >= self.size.1 as i32 {
            return false;
        }
        self.pixels.get((y as usize * self.size.0 as usize + x as usize) * 4 + 3).is_some_and(|alpha| *alpha > 0)
    }

    fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.window, HIDE) };
            self.shown = false;
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            DeleteDC(self.memory);
            if self.bitmap != 0 {
                DeleteObject(self.bitmap);
            }
        }
    }
}

pub struct Panes {
    screen: isize,
    held: HashMap<&'static str, Pane>,
    offsets: HashMap<String, (i32, i32)>,
    grabbing: bool,
    drag: Option<(&'static str, (i32, i32))>,
    presses: Vec<Press>,
}

struct Press {
    window: isize,
    at: (i32, i32),
    left: bool,
}

/// What the mouse did to the plates in one look: whether any was moved, and which one, if any, had its cross pressed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Touched {
    pub moved: bool,
    pub closed: Option<&'static str>,
}

fn layout_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    dir.is_absolute().then(|| dir.join("Dossier").join(LAYOUT_FILE))
}

fn load_layout() -> HashMap<String, (i32, i32)> {
    let Some(text) = layout_path().and_then(|path| std::fs::read_to_string(path).ok()) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?.to_owned(), (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?)))
        })
        .collect()
}

fn cursor() -> Option<(i32, i32)> {
    let mut point = Point::default();
    // SAFETY: point is a writable Win32 POINT for the duration of this call.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    (unsafe { GetCursorPos(&mut point) } != 0).then_some((point.x, point.y))
}

impl Default for Panes {
    fn default() -> Self {
        Panes::new()
    }
}

impl Panes {
    pub fn new() -> Panes {
        unsafe { SetProcessDPIAware() };
        // SAFETY: a null HWND requests the screen DC. The overlay uses and releases it on this thread.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let screen = unsafe { GetDC(0) };
        Panes { screen, held: HashMap::new(), offsets: load_layout(), grabbing: false, drag: None, presses: Vec::new() }
    }

    pub fn show(&mut self, area: (i32, i32, i32, i32), sprites: &[Sprite]) -> usize {
        let (x, y, wide, high) = area;
        self.held.retain(|key, _| sprites.iter().any(|sprite| sprite.key == *key));
        let mut drawn = 0;
        for sprite in sprites {
            if !self.held.contains_key(sprite.key) {
                let Some(pane) = Pane::new(self.screen) else {
                    continue;
                };
                self.held.insert(sprite.key, pane);
            }
            let pane = self.held.get_mut(sprite.key).expect("the pane was just made");
            pane.grabbable(self.grabbing);
            pane.base = (x + sprite.x, y + sprite.y);
            pane.cross = sprite.cross;
            let position = self.offsets.get(sprite.key).map_or(pane.base, |&(dx, dy)| (
                visible_axis(pane.base.0.saturating_add(dx), x, wide, sprite.width as i32),
                visible_axis(pane.base.1.saturating_add(dy), y, high, sprite.height as i32),
            ));
            if pane.show(self.screen, position, sprite) {
                drawn += 1;
            }
        }
        drawn
    }

    pub fn hide(&mut self) {
        self.held.values_mut().for_each(Pane::hide);
    }

    /// Whether the mouse is in use, which is when the loop has to run quickly to keep up with it.
    pub fn busy(&self) -> bool {
        self.grabbing || self.drag.is_some()
    }

    fn save_layout(&self) {
        let Some(path) = layout_path() else { return };
        if std::fs::create_dir_all(path.parent().expect("layout has a parent")).is_err() {
            return;
        }
        let mut lines: Vec<String> = self.offsets.iter().filter(|(_, at)| **at != (0, 0)).map(|(key, at)| format!("{key} {} {}", at.0, at.1)).collect();
        lines.sort();
        let _ = std::fs::write(path, lines.join("\n"));
    }

    /// While `on`, the plates take the mouse: the left button drags one, the right button sends it home.
    /// Tells whether any plate was put somewhere else, so that the plates are drawn again.
    pub fn interact(&mut self, on: bool, area: (i32, i32, i32, i32)) -> Touched {
        if on != self.grabbing {
            self.grabbing = on;
            self.held.values().for_each(|pane| pane.grabbable(on));
        }
        if !on {
            if self.drag.take().is_some() {
                self.save_layout();
            }
            self.presses.clear();
            return Touched::default();
        }
        let mut changed = false;
        let mut closed = None;
        for press in self.presses.drain(..) {
            let Some((&key, pane)) = self.held.iter().find(|(_, pane)| pane.window == press.window && pane.holds(press.at)) else {
                continue;
            };
            if !press.left {
                changed |= self.offsets.remove(key).is_some();
            } else if pane.crossed(press.at) {
                closed = Some(key);
                self.drag = None;
                break;
            } else {
                self.drag = Some((key, (press.at.0 - pane.at.0, press.at.1 - pane.at.1)));
            }
        }
        if changed {
            self.save_layout();
        }
        if key_down(LEFT_BUTTON) {
            let Some(at) = cursor() else { return Touched { moved: changed, closed } };
            if let Some((key, grip)) = self.drag {
                if let Some(pane) = self.held.get_mut(key) {
                    let (ax, ay, wide, high) = area;
                    let x = visible_axis(at.0 - grip.0, ax, wide, pane.size.0 as i32);
                    let y = visible_axis(at.1 - grip.1, ay, high, pane.size.1 as i32);
                    // SAFETY: Pane owns this window, and the flags preserve its size and order.
                    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
                    if (x, y) != pane.at && unsafe { SetWindowPos(pane.window, 0, x, y, 0, 0, NO_SIZE_NO_ORDER_NO_ACTIVATE) } != 0 {
                        pane.at = (x, y);
                        self.offsets.insert(key.to_owned(), (x - pane.base.0, y - pane.base.1));
                    }
                }
            }
        } else if self.drag.take().is_some() {
            self.save_layout();
        }
        Touched { moved: changed, closed }
    }

    pub fn count(&self) -> usize {
        self.held.values().filter(|pane| pane.shown).count()
    }

    pub fn keep_above(&self, game: isize) -> usize {
        let mut raised = 0;
        for pane in self.held.values().filter(|pane| pane.shown) {
            if lies_above(pane.window, game) && unsafe { SetWindowPos(pane.window, ON_TOP, 0, 0, 0, 0, KEEP_PLACE) } != 0 {
                raised += 1;
            }
        }
        raised
    }

    pub fn pump(&mut self) {
        let mut posted = Posted::default();
        while unsafe { PeekMessageW(&mut posted, 0, 0, 0, REMOVE) } != 0 {
            if self.grabbing && matches!(posted.message, LEFT_DOWN | LEFT_DOUBLE_CLICK | RIGHT_DOWN | RIGHT_DOUBLE_CLICK) {
                self.presses.push(Press {
                    window: posted.window,
                    at: (posted.point.x, posted.point.y),
                    left: matches!(posted.message, LEFT_DOWN | LEFT_DOUBLE_CLICK),
                });
            }
            unsafe {
                TranslateMessage(&posted);
                DispatchMessageW(&posted);
            }
        }
    }
}

impl Drop for Panes {
    fn drop(&mut self) {
        self.held.clear();
        unsafe { ReleaseDC(0, self.screen) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "user32")]
    extern "system" {
        fn SendMessageW(window: isize, message: u32, first: usize, second: isize) -> isize;
    }

    #[test]
    fn a_plate_accepts_client_hits_in_edit_mode_without_activating() {
        let panes = Panes::new();
        let pane = Pane::new(panes.screen).expect("a Windows overlay pane");
        let style = || pane.extended_style() as u32;
        assert_ne!(style() & TRANSPARENT, 0);
        pane.grabbable(true);
        assert_eq!(style() & TRANSPARENT, 0);
        assert_ne!(style() & NO_ACTIVATE, 0);
        const WM_NCHITTEST: u32 = 0x0084;
        const HTCLIENT: isize = 1;
        assert_eq!(unsafe { SendMessageW(pane.window, WM_NCHITTEST, 0, 0) }, HTCLIENT);
        pane.grabbable(false);
        assert_ne!(style() & TRANSPARENT, 0);
    }
}
