//! The assistant's own mouse pointer: a small window that clicks pass through, that never takes the focus,
//! and that is left out of screen captures so neither the model nor our own comparisons see it. It is there only while there is something
//! to do, and goes to the top of the screen when that is over. There a bar says what is going on, with a button that stops it.
//! It may be the neon pointer of `glow`: then there may also be several of them at the same time, each in a color of its own and with a label
//! beside it that says what it does.
use crate::annotate::{Draw, Rgb};
use crate::annotate_window::{D2, Dib, Pill};
use crate::glow::{self, Neon, CursorShape};
use crate::work_lanes::{Book, Key};
use std::collections::{HashMap, VecDeque};
use anyhow::{Context, Result};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub trait Pointer: Send + Sync {
    fn at(&self, x: i32, y: i32);
    fn shape(&self, _shape: CursorShape) {}
    /// Show that something is being clicked here.
    fn press(&self);
    /// It flies there and is the ball that writes a text from then on, which is drawn elsewhere.
    fn lend(&self, _: i32, _: i32) {}
    /// It is a pointer again, from here on.
    fn back(&self, x: i32, y: i32) {
        self.at(x, y);
    }
    /// A task is going on: it stays where it is, also when there is nothing to do for a while.
    fn stay(&self) {}
    /// Nothing to do any more: it goes.
    fn leave(&self) {}
    /// What stands at the top of the screen; None: nothing.
    fn bar(&self, _: Option<Bar>) {}
    /// A few words beside it that say what it does; None: nothing. Only the neon pointer shows them.
    fn tag(&self, _: Option<String>) {}
}

/// What stands in the middle of the upper edge of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub text: String,
    /// With a button that stops everything.
    pub stop: bool,
    /// Something in it moves: we are at work, however long nothing else is to be seen.
    pub moves: bool,
    /// The screen: x, y, width, height; and its scaling.
    pub screen: [i32; 4],
    pub scale: f32,
}

/// What can be pressed at the top of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Stop,
    /// Yes and no to a question.
    Yes,
    No,
    /// The ball itself, or the words beside it: the user wants to type.
    Ball,
    /// The mouse button went down on it. What is meant is known only when it goes up: that was a press, or it was moved and is let go here.
    Grab,
    Drop,
    /// The same with the right mouse button: what else there is.
    Menu,
    /// The button beside a trouble that makes it go away.
    Mend,
    /// Open the microphone.
    Mic,
    /// The little cross: the ball goes, and nobody is listened to any more.
    Hide,
    /// Where the user types, and the strip around it. Both get their clicks themselves.
    Field,
}

/// Where the buttons are (x0, y0, x1, y1 on the desktop) while there are any, those on top first. What they are on lets clicks through,
/// so it is the mouse hook that finds out whether the user means it. The other way round it says where the user's own mouse is, which is not
/// where the pointer of the system is while that is on loan.
#[derive(Clone, Default)]
pub struct StopButton(Arc<Mutex<Vec<(Press, [i32; 4])>>>, Arc<Mutex<Option<(i32, i32)>>>, Arc<Mutex<Option<Instant>>>);

impl StopButton {
    /// Only the one that stops.
    pub fn set(&self, area: Option<[i32; 4]>) {
        self.set_all(area.map(|a| (Press::Stop, a)).into_iter().collect());
    }

    pub fn set_all(&self, all: Vec<(Press, [i32; 4])>) {
        *self.0.lock().unwrap() = all;
    }

    pub fn hand_at(&self, at: Option<(i32, i32)>) {
        *self.1.lock().unwrap() = at;
    }

    /// None as long as the hook has not seen it move.
    pub fn hand(&self) -> Option<(i32, i32)> {
        *self.1.lock().unwrap()
    }

    /// Since when the user has seen that Tab means yes; None: it means what it always does.
    pub fn asks(&self, since: Option<Instant>) {
        *self.2.lock().unwrap() = since;
    }

    pub fn asked(&self) -> Option<Instant> {
        *self.2.lock().unwrap()
    }

    /// Where what they are on ends.
    pub fn bottom(&self) -> Option<i32> {
        self.0.lock().unwrap().iter().map(|b| b.1[3]).max()
    }

    pub fn at(&self, x: i32, y: i32) -> Option<Press> {
        self.0.lock().unwrap().iter().find(|(_, [x0, y0, x1, y1])| (*x0..*x1).contains(&x) && (*y0..*y1).contains(&y)).map(|b| b.0)
    }
}

/// For the pretend desktop.
pub struct NoPointer;

impl Pointer for NoPointer {
    fn at(&self, _: i32, _: i32) {}
    fn press(&self) {}
}

/// Our pointer and where it is, shared by the executor and by the drawing thread, which carries marks around with it.
#[derive(Clone)]
pub struct Tip {
    pointer: Arc<dyn Pointer>,
    /// So long after the last thing it did it goes by itself, unless a task is going on.
    rest: Duration,
    now: Arc<Mutex<Place>>,
    workers: Option<Arc<Workers>>,
}

struct Workers {
    overlay: Overlay,
    book: Mutex<Book>,
}

/// So long after the last thing it did it may be in the middle of something.
const AT_WORK: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Place {
    at: Option<(i32, i32)>,
    /// It is seen here instead, at words that are being written or were. Nothing is ever pressed there.
    beside: Option<(i32, i32)>,
    /// It writes.
    lent: bool,
    /// When it last did something.
    used: Option<Instant>,
    since: Option<Instant>,
    stays: bool,
    shape: CursorShape,
}

impl Default for Tip {
    fn default() -> Self {
        Self::new(NoPointer, Duration::MAX)
    }
}

impl Tip {
    pub fn new(p: impl Pointer + 'static, rest: Duration) -> Self {
        Self { pointer: Arc::new(p), rest, now: Arc::default(), workers: None }
    }

    pub fn with_workers(mut self, overlay: Overlay) -> Self {
        self.workers = Some(Arc::new(Workers { overlay, book: Mutex::default() }));
        self
    }

    /// These lanes only indicate real checks/queued steps. They never call InputSink.
    pub fn show_worker(&self, key: Key, at: (i32, i32), label: &str) {
        let Some(w) = &self.workers else { return };
        let mut b = w.book.lock().unwrap();
        if let Some(id) = b.show(key) {
            let lane = w.overlay.lane(id);
            lane.tag(Some(label.chars().filter(|c| !c.is_control()).take(30).collect()));
            lane.stay();
            lane.at(at.0, at.1);
        }
    }

    pub fn retain_workers(&self, keep: impl FnMut(Key) -> bool) {
        let Some(w) = &self.workers else { return };
        let mut b = w.book.lock().unwrap();
        for id in b.retain(keep) {
            let lane = w.overlay.lane(id);
            // A retired worker must not linger or draw a fictitious click.
            lane.clear();
        }
    }

    /// None while it is not on the screen.
    pub fn get(&self) -> Option<(i32, i32)> {
        let n = self.now.lock().unwrap();
        n.beside.or(n.at).filter(|_| n.since.is_some_and(|t| n.stays || t.elapsed() < self.rest))
    }

    /// Where it was last, also if it has left the screen since.
    pub fn last(&self) -> Option<(i32, i32)> {
        self.now.lock().unwrap().at
    }

    pub fn at(&self, x: i32, y: i32) {
        {
            let mut n = self.now.lock().unwrap();
            let now = Some(Instant::now());
            (n.at, n.beside, n.lent, n.used, n.since) = (Some((x, y)), None, false, now, now);
        }
        self.pointer.at(x, y);
    }

    /// Go and write, unless there is something else to do with it: that always comes first.
    pub fn lend(&self, (x, y): (i32, i32)) -> bool {
        {
            let mut n = self.now.lock().unwrap();
            if n.used.is_some_and(|t| t.elapsed() < AT_WORK) {
                return false;
            }
            (n.beside, n.lent, n.since) = (Some((x, y)), true, Some(Instant::now()));
        }
        self.pointer.lend(x, y);
        true
    }

    /// It has written so far. False: it had to go, and the rest is written without it.
    pub fn along(&self, at: (i32, i32)) -> bool {
        let mut n = self.now.lock().unwrap();
        if n.lent {
            (n.beside, n.since) = (Some(at), Some(Instant::now()));
        }
        n.lent
    }

    /// Nothing more to write.
    pub fn back(&self, (x, y): (i32, i32)) {
        if self.along((x, y)) {
            self.now.lock().unwrap().lent = false;
            self.pointer.back(x, y);
        }
    }

    pub fn shape(&self, shape: CursorShape) {
        let mut n=self.now.lock().unwrap();
        if n.shape != shape { n.shape=shape; self.pointer.shape(shape); }
    }

    /// Reposition only this same visual pointer to an observed native text caret.
    pub fn text_at(&self, at: (i32,i32)) {
        if self.get() != Some(at) { self.at(at.0,at.1); }
        self.shape(CursorShape::Text);
    }

    pub fn press(&self) {
        self.pointer.press();
    }

    pub fn stay(&self) {
        self.now.lock().unwrap().stays = true;
        self.pointer.stay();
    }

    pub fn leave(&self) {
        {
            let mut n = self.now.lock().unwrap();
            (n.since, n.stays) = (None, false);
        }
        self.pointer.leave();
    }

    pub fn bar(&self, b: Option<Bar>) {
        self.pointer.bar(b);
    }
}

/// Where the pointer lives on a screen (x0, y0, x1, y1): it goes there when there is nothing left to do, and comes from there.
/// For now that is the middle of the bar at the top.
fn home(on: [i32; 4]) -> (i32, i32) {
    ((on[0] + on[2]) / 2, on[1] + (on[3] - on[1]) / 45)
}

/// Where it comes in from on its way to a point: from the side of its home, but from no further than this, or a click would take longer.
pub fn way_in(to: (i32, i32), on: [i32; 4]) -> (i32, i32) {
    const FAR: f64 = 420.0;
    let h = home(on);
    let (dx, dy) = ((h.0 - to.0) as f64, (h.1 - to.1) as f64);
    let part = (FAR / dx.hypot(dy).max(1.0)).min(1.0);
    (to.0 + (dx * part).round() as i32, to.1 + (dy * part).round() as i32)
}

/// Each command is for one of the pointers, by its number; the first one is 0.
enum Cmd {
    At(u8, i32, i32),
    Shape(u8, CursorShape),
    Press(u8),
    Stay(u8),
    Leave(u8),
    Tag(u8, Option<String>),
    Clear(u8),
    Bar(Option<Bar>),
}

/// The pointers, as seen by one of them: this one is number `.1`.
#[derive(Clone)]
pub struct Overlay(Sender<Cmd>, u8);

impl Overlay {
    /// Another pointer beside this one, working at the same time. It has a color of its own; with the dark look there is only the first.
    pub fn lane(&self, i: u8) -> Self {
        Self(self.0.clone(), i)
    }
    fn clear(&self) {
        let _ = self.0.send(Cmd::Clear(self.1));
    }
}

impl Pointer for Overlay {
    fn at(&self, x: i32, y: i32) {
        let _ = self.0.send(Cmd::At(self.1, x, y));
    }
    fn shape(&self, shape: CursorShape) { let _ = self.0.send(Cmd::Shape(self.1, shape)); }
    fn press(&self) {
        let _ = self.0.send(Cmd::Press(self.1));
    }
    fn stay(&self) {
        let _ = self.0.send(Cmd::Stay(self.1));
    }
    fn leave(&self) {
        let _ = self.0.send(Cmd::Leave(self.1));
    }
    fn bar(&self, b: Option<Bar>) {
        let _ = self.0.send(Cmd::Bar(b));
    }
    fn tag(&self, words: Option<String>) {
        let _ = self.0.send(Cmd::Tag(self.1, words));
    }
}

/// So often what moves in the bar is drawn again. It is left out of captures, so nothing of ours takes it for a change on the screen.
const BAR_STEP: Duration = Duration::from_millis(80);
const RIPPLE: Duration = Duration::from_millis(260);
/// So long it takes on its way home.
const LEAVING: Duration = Duration::from_millis(450);

/// The arrow in a square of 1 by 1, its tip at 0, 0.
const ARROW: [(f32, f32); 4] = [(0.0, 0.0), (0.94, 0.4), (0.53, 0.53), (0.4, 0.94)];
/// One quiet color, dark with a light edge: the user's own pointer is the other way round.
const FILL: [f32; 3] = [58.0, 48.0, 44.0]; // as B G R

/// Free space around the arrow for the ring of a click, as a part of its size.
const AROUND: f32 = 0.7;

/// Distance from `p` to the edge of a polygon, negative inside.
fn distance(p: (f32, f32), poly: &[(f32, f32)]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (e, v) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let t = ((v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
        d = d.min((v.0 - e.0 * t).hypot(v.1 - e.1 * t));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// Side of the picture for an arrow of this size, and where its tip is.
fn sides(size: f32) -> (usize, f32) {
    let tip = (size * AROUND).ceil() + 2.0;
    ((tip * 2.0 + size).ceil() as usize, tip)
}

/// Premultiplied BGRA picture of an arrow so many pixels high. `ripple` runs from 0 to 1 after a click.
fn draw(size: f32, ripple: Option<f32>) -> Vec<u8> {
    let (side, tip) = sides(size);
    let grow = size * if ripple.is_some_and(|r| r < 0.5) { 0.88 } else { 1.0 };
    let arrow = ARROW.map(|(x, y)| (x * grow, y * grow));
    let line = (size / 16.0).max(1.0);
    let mut out = vec![0; side * side * 4];
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let p = ((i % side) as f32 + 0.5 - tip, (i / side) as f32 + 0.5 - tip);
        // one pixel wide soft edges
        let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
        let d = distance(p, &arrow);
        let (fill, edge) = (cover(d), cover(d - line));
        let ring = ripple.map_or(0.0, |r| cover((p.0.hypot(p.1) - size * (0.15 + 0.5 * r)).abs() - line * 0.6) * (1.0 - r) * 0.7);
        for (c, v) in FILL.iter().enumerate() {
            let arrow = 255.0 * (edge - edge * fill) + v * fill;
            px[c] = (arrow + v * ring * (1.0 - edge)).round() as u8;
        }
        px[3] = (255.0 * (edge + ring * (1.0 - edge))).round() as u8;
    }
    out
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

struct Window {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    /// Of the arrow at 100 % scaling, and the scaling it is drawn for.
    base: u32,
    scale: f32,
    /// Of the arrow in pixels; of the whole picture; and where the tip is in it.
    size: f32,
    side: usize,
    tip: f32,
    at: (i32, i32),
}

impl Window {
    fn new(base: u32, scale: f32) -> Result<Self> {
        unsafe {
            let module = GetModuleHandleW(None)?;
            let class = w!("sayhand pointer");
            // registering twice is harmless
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: class, ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let hwnd = CreateWindowExW(ex, class, w!("sayhand pointer"), WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None)?;
            // without this the pointer would only be a small visible object in our screenshots, so a refusal is no problem
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            let size = base as f32 * scale;
            let (side, tip) = sides(size);
            let head = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side as i32,
                biHeight: -(side as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bitmap.into());
            Ok(Self { hwnd, dc, bitmap, bits: bits.cast(), base, scale, size, side, tip, at: (0, 0) })
        }
    }

    fn corner(&self) -> POINT {
        POINT { x: self.at.0 - self.tip as i32, y: self.at.1 - self.tip as i32 }
    }

    /// `alpha`: 0 to 1, how much of it is to be seen.
    fn paint(&self, ripple: Option<f32>, alpha: f32) -> Result<()> {
        let px = draw(self.size, ripple);
        let size = SIZE { cx: self.side as i32, cy: self.side as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (255.0 * alpha.clamp(0.0, 1.0)) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            std::ptr::copy_nonoverlapping(px.as_ptr(), self.bits, px.len());
            UpdateLayeredWindow(self.hwnd, None, Some(&self.corner()), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)?;
        }
        Ok(())
    }

    fn place(&self, show: bool) {
        let p = self.corner();
        let f = SWP_NOSIZE | SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { SWP_NOZORDER };
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), p.x, p.y, 0, 0, f) };
    }

    fn hide(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn monitor(at: (i32, i32)) -> MONITORINFO {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST), &mut i) };
    i
}

/// The display with this point on it.
pub fn display(at: (i32, i32)) -> [i32; 4] {
    let r = monitor(at).rcMonitor;
    [r.left, r.top, r.right, r.bottom]
}

/// What the taskbar leaves of it: x, y, width, height.
pub fn free_part(at: (i32, i32)) -> [i32; 4] {
    let r = monitor(at).rcWork;
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}

/// The scaling of the display with this point on it.
pub fn scaling(at: (i32, i32)) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}

/// On its way out: since when, from where, and to where.
struct Leaving(Instant, (i32, i32), (i32, i32));

impl Leaving {
    fn new(at: (i32, i32)) -> Self {
        Self(Instant::now(), at, home(display(at)))
    }

    /// How far along, 0 to 1, and where that is. It starts slowly and arrives slowly.
    fn now(&self) -> (f32, (i32, i32)) {
        let t = (self.0.elapsed().as_secs_f32() / LEAVING.as_secs_f32()).min(1.0);
        let (s, a, b) = (t * t * (3.0 - 2.0 * t), self.1, self.2);
        (t, (a.0 + ((b.0 - a.0) as f32 * s) as i32, a.1 + ((b.1 - a.1) as f32 * s) as i32))
    }
}

fn serve(mut w: Window, mut pill: Option<Pill>, stop: StopButton, rest: Duration, rx: Receiver<Cmd>) {
    let (mut shown, mut busy, mut ripple, mut leaving, mut stays) = (false, Instant::now(), None::<Instant>, None::<Leaving>, false);
    let (mut bar, mut drawn) = (None::<Bar>, Instant::now());
    let born = drawn;
    loop {
        let moves = bar.as_ref().is_some_and(|b| b.moves);
        let wait = if ripple.is_some() || leaving.is_some() { 10 } else if moves { BAR_STEP.as_millis() as u64 } else if shown { 100 } else { 400 };
        let mut next = match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let (mut moved, mut leave) = (false, false);
        while let Some(c) = next {
            match c {
                Cmd::At(0, x, y) => {
                    busy = Instant::now();
                    if leaving.take().is_some() {
                        shown = false; // it may be half gone already
                    }
                    (w.at, moved, leave) = ((x, y), true, false);
                }
                Cmd::Press(0) => {
                    busy = Instant::now();
                    ripple = Some(busy);
                }
                Cmd::Stay(0) => (stays, leave) = (true, false),
                Cmd::Leave(0) => (stays, leave) = (false, true),
                // the dark pointer is only ever one, and says nothing
                Cmd::At(..) | Cmd::Press(_) | Cmd::Stay(_) | Cmd::Leave(_) | Cmd::Tag(..) | Cmd::Clear(_) | Cmd::Shape(..) => {}
                Cmd::Bar(b) => {
                    if let Some(p) = &mut pill {
                        stop.set(p.put(b.as_ref(), born.elapsed()));
                    }
                    (bar, drawn) = (b, Instant::now());
                }
            }
            next = rx.try_recv().ok();
        }
        if let (Some(b), Some(p)) = (bar.as_ref().filter(|b| b.moves && drawn.elapsed() >= BAR_STEP), &mut pill) {
            stop.set(p.put(Some(b), born.elapsed()));
            drawn = Instant::now();
        }
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        if moved {
            // displays may have different scalings
            let scale = scaling(w.at);
            if scale != w.scale && let Ok(new) = Window::new(w.base, scale) {
                (w, shown) = (Window { at: w.at, ..new }, false);
            }
            if !shown {
                let _ = w.paint(None, 1.0);
            }
            w.place(!shown);
            shown = true;
        }
        let r = ripple.map(|t| t.elapsed().as_secs_f32() / RIPPLE.as_secs_f32());
        if let Some(r) = r {
            ripple = ripple.filter(|_| r < 1.0);
        }
        if shown && leaving.is_none() && (leave || !stays && busy.elapsed() > rest) {
            leaving = Some(Leaving::new(w.at));
        }
        if let Some(l) = &leaving {
            let (t, at) = l.now();
            w.at = at;
            // it goes out as it arrives
            let _ = w.paint(r.filter(|r| *r < 1.0), (1.0 - t) * 4.0);
            if t >= 1.0 {
                w.hide();
                (shown, leaving) = (false, None);
            }
        } else if let Some(r) = r {
            let _ = w.paint((r < 1.0).then_some(r), 1.0);
        }
    }
}

impl Overlay {
    /// The window lives on its own thread until this value is dropped.
    /// `size`: of the pointer in pixels at 100 % scaling. `rest`: so long after the last thing it did it goes by itself, unless a task is going on.
    /// `neon`: how it looks; None: dark, with a light edge, and only ever one of them.
    pub fn start(stop: StopButton, size: u32, rest: Duration, neon: Option<Neon>) -> Result<Self> {
        let ((tx, rx), (up_tx, up)) = (channel(), channel());
        match neon {
            None => std::thread::spawn(move || match Window::new(size, scaling((0, 0))) {
                Ok(w) => {
                    let _ = up_tx.send(Ok(()));
                    serve(w, Pill::new().ok(), stop, rest, rx)
                }
                Err(e) => drop(up_tx.send(Err(e))),
            }),
            Some(n) => std::thread::spawn(move || match D2::new() {
                Ok(d2) => {
                    let _ = up_tx.send(Ok(()));
                    Lanes { d2, neon: n, base: size as f32, rest, all: HashMap::new() }.serve(Pill::new().ok(), stop, rx)
                }
                Err(e) => drop(up_tx.send(Err(e))),
            }),
        };
        up.recv().context("光标窗口线程退出")??;
        Ok(Self(tx, 0))
    }
}

// ---- the neon pointers ----

/// How long the ring of a click of a neon pointer runs, and how far back its tail reaches.
const WAVE: Duration = Duration::from_millis(480);
const COMET: Duration = Duration::from_millis(200);
/// The words beside it: how high their letters are, and the plate around them (units).
const TAG_FONT: f32 = 12.5;
const TAG_HIGH: f32 = 26.0;

/// A layered window as large as what it shows, which clicks pass through and captures leave out.
struct Pane {
    hwnd: HWND,
    dib: Option<Dib>,
    shown: bool,
}

impl Pane {
    fn new() -> Result<Self> {
        unsafe {
            let module = GetModuleHandleW(None)?;
            // the same class as the dark one: marks go right under windows of this class
            let class = w!("sayhand pointer");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: class, ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let hwnd = CreateWindowExW(ex, class, w!("sayhand pointer"), WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None)?;
            if let Err(e) = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) {
                // Do not let a verification indicator contaminate the screenshots.
                let _ = DestroyWindow(hwnd);
                return Err(e.into());
            }
            Ok(Self { hwnd, dib: None, shown: false })
        }
    }

    /// Premultiplied BGRA, `w` by `h`, its corner here on the desktop.
    fn show(&mut self, px: &[u8], w: usize, h: usize, at: (i32, i32)) -> Result<()> {
        let (wi, hi) = (w as i32, h as i32);
        if self.dib.as_ref().is_none_or(|d| d.w < wi || d.h < hi) {
            let old = self.dib.as_ref().map_or((0, 0), |d| (d.w, d.h));
            self.dib = Some(Dib::new(old.0.max((wi + 127) / 128 * 128), old.1.max((hi + 127) / 128 * 128))?);
        }
        let dib = self.dib.as_ref().expect("made above");
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            for (y, row) in px.chunks_exact(w * 4).enumerate() {
                std::ptr::copy_nonoverlapping(row.as_ptr(), dib.bits.add(y * dib.w as usize * 4), row.len());
            }
            UpdateLayeredWindow(self.hwnd, None, Some(&POINT { x: at.0, y: at.1 }), Some(&SIZE { cx: wi, cy: hi }), Some(dib.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)?;
            if !std::mem::replace(&mut self.shown, true) {
                SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            }
        }
        Ok(())
    }

    fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Words as a picture on the plate: premultiplied BGRA, width, height. For these words at this scaling.
struct Words {
    text: String,
    scale: f32,
    px: Vec<u8>,
    w: usize,
    h: usize,
}

/// One neon pointer.
struct Lane {
    pane: Pane,
    neon: Neon,
    shape: CursorShape,
    at: (i32, i32),
    /// Where it was put lately, the newest last.
    way: VecDeque<(Instant, (f32, f32))>,
    ripple: Option<Instant>,
    leaving: Option<Leaving>,
    busy: Instant,
    stays: bool,
    tag: Option<String>,
    words: Option<Words>,
    /// Drawn last while it stood still with nothing going on.
    still: bool,
    /// It has been told where it is since it last went away.
    placed: bool,
}

impl Lane {
    fn new(neon: Neon) -> Result<Self> {
        Ok(Self { pane: Pane::new()?, neon, shape: CursorShape::Arrow, at: (0, 0), way: VecDeque::new(), ripple: None, leaving: None, busy: Instant::now(), stays: false, tag: None, words: None, still: false, placed: false })
    }

    /// Something of it moves by itself.
    fn lively(&self, now: Instant) -> bool {
        self.leaving.is_some() || self.ripple.is_some() || self.way.back().is_some_and(|p| now.saturating_duration_since(p.0) < COMET)
    }

    /// Where it has just been, from the tip back.
    fn tail(&self, now: Instant, scale: f32) -> Vec<(f32, f32)> {
        let tip = (self.at.0 as f32, self.at.1 as f32);
        let recent = self.way.iter().rev().take_while(|p| now.saturating_duration_since(p.0) < COMET);
        self.neon.clipped(std::iter::once(tip).chain(recent.map(|p| p.1)), scale)
    }
}

struct Lanes {
    d2: D2,
    neon: Neon,
    base: f32,
    rest: Duration,
    all: HashMap<u8, Lane>,
}

impl Lanes {
    fn lane(&mut self, i: u8) -> Option<&mut Lane> {
        if !self.all.contains_key(&i) {
            let l = Lane::new(self.neon.lane(i as usize)).ok()?;
            self.all.insert(i, l);
        }
        self.all.get_mut(&i)
    }

    fn serve(mut self, mut pill: Option<Pill>, stop: StopButton, rx: Receiver<Cmd>) {
        let (mut bar, mut drawn) = (None::<Bar>, Instant::now());
        let born = drawn;
        loop {
            let now = Instant::now();
            let lively = self.all.values().any(|l| l.placed && (l.lively(now) || !l.still));
            let moves = bar.as_ref().is_some_and(|b| b.moves);
            let shown = self.all.values().any(|l| l.pane.shown);
            let wait = if lively { 10 } else if moves { BAR_STEP.as_millis() as u64 } else if shown { 100 } else { 400 };
            let mut next = match rx.recv_timeout(Duration::from_millis(wait)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Don't let a flood of movement messages starve repaint/stop handling.
            let mut processed = 0;
            while let Some(c) = next {
                let now = Instant::now();
                match c {
                    Cmd::At(i, x, y) => {
                        if let Some(l) = self.lane(i) {
                            if l.leaving.take().is_some() {
                                l.way.clear();
                            }
                            (l.at, l.busy, l.still, l.placed) = ((x, y), now, false, true);
                            l.way.push_back((now, (x as f32, y as f32)));
                            while l.way.len() > 64 || l.way.front().is_some_and(|p| now.saturating_duration_since(p.0) > COMET) {
                                l.way.pop_front();
                            }
                        }
                    }
                    Cmd::Shape(i,shape) => {
                        if let Some(l)=self.lane(i) { l.shape=shape; l.still=false; }
                    }
                    Cmd::Press(i) => {
                        if let Some(l) = self.lane(i) {
                            (l.busy, l.ripple, l.still) = (now, Some(now), false);
                        }
                    }
                    Cmd::Stay(i) => {
                        if let Some(l) = self.lane(i) {
                            l.stays = true;
                            if l.leaving.take().is_some() {
                                l.still = false;
                                l.way.clear();
                            }
                        }
                    }
                    Cmd::Leave(i) => {
                        if let Some(l) = self.all.get_mut(&i) {
                            l.stays = false;
                            if l.placed && l.leaving.is_none() {
                                l.leaving = Some(Leaving::new(l.at));
                            }
                        }
                    }
                    Cmd::Clear(i) => {
                        self.all.remove(&i);
                    }
                    Cmd::Tag(i, words) => {
                        if let Some(l) = self.lane(i) {
                            (l.tag, l.still) = (words.filter(|w| !w.trim().is_empty()), false);
                        }
                    }
                    Cmd::Bar(b) => {
                        if let Some(p) = &mut pill {
                            stop.set(p.put(b.as_ref(), born.elapsed()));
                        }
                        (bar, drawn) = (b, Instant::now());
                    }
                }
                processed += 1;
                if processed >= 64 { break }
                next = rx.try_recv().ok();
            }
            if let (Some(b), Some(p)) = (bar.as_ref().filter(|b| b.moves && drawn.elapsed() >= BAR_STEP), &mut pill) {
                stop.set(p.put(Some(b), born.elapsed()));
                drawn = Instant::now();
            }
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            let now = Instant::now();
            let (base, rest) = (self.base, self.rest);
            let ids: Vec<u8> = self.all.keys().copied().collect();
            for i in ids {
                let Some(mut l) = self.all.remove(&i) else { continue };
                if l.pane.shown && l.leaving.is_none() && !l.stays && now.saturating_duration_since(l.busy) > rest {
                    l.leaving = Some(Leaving::new(l.at));
                }
                let fresh = l.way.back().is_some_and(|p| p.0 >= now - Duration::from_millis(wait + 20));
                if l.placed && (fresh || l.lively(now) || !l.still) {
                    if self.draw(&mut l, base, now).is_err() {
                        l.pane.hide();
                        continue;
                    }
                    // Labels survive a return. Release inactive windows and their DIBs.
                    if !l.placed && l.tag.is_none() { continue }
                }
                self.all.insert(i, l);
            }
        }
    }

    /// Show one pointer as it is now.
    fn draw(&mut self, l: &mut Lane, base: f32, now: Instant) -> Result<()> {
        let mut fade = 1.0;
        if let Some(leaving) = &l.leaving {
            let (t, at) = leaving.now();
            l.at = at;
            // it goes out as it arrives
            fade = ((1.0 - t) * 4.0).min(1.0);
            if t >= 1.0 {
                l.pane.hide();
                l.pane.dib = None;
                l.words = None;
                (l.leaving, l.ripple, l.still, l.placed) = (None, None, true, false);
                l.way.clear();
                return Ok(());
            }
        }
        let wave = l.ripple.map(|t| now.saturating_duration_since(t).as_secs_f32() / WAVE.as_secs_f32()).filter(|w| *w < 1.0);
        if wave.is_none() {
            l.ripple = None;
        }
        let scale = scaling(l.at);
        let high = base * scale;
        let hot = (l.at.0 as f32, l.at.1 as f32);
        // a click presses it down a little
        let press = wave.map_or(1.0, |w| if w < 0.18 { 0.88 } else { 1.0 });
        let body = l.shape.outline(high * press, hot);
        let tail = if l.leaving.is_some() { vec![] } else { l.tail(now, scale) };
        let shot = glow::Shot { body: &body, hot, high, tail: &tail, wave, fade };
        let mut e = glow::extent(&shot, &l.neon);
        // the words beside it
        let plate = match &l.tag {
            Some(text) => {
                if l.words.as_ref().is_none_or(|w| w.text != *text || w.scale != scale) {
                    l.words = self.words(text, scale).ok();
                }
                l.words.as_ref().map(|w| {
                    let size = (w.w as f32 + TAG_HIGH * scale * 1.15, TAG_HIGH * scale);
                    let d = display(l.at);
                    let r = glow::beside(hot, high, size, [d[0] as f32, d[1] as f32, d[2] as f32, d[3] as f32]);
                    let grow = 8.0 * scale;
                    e = [e[0].min(r[0] - grow), e[1].min(r[1] - grow), e[2].max(r[2] + grow), e[3].max(r[3] + grow)];
                    r
                })
            }
            None => None,
        };
        let c = (e[0].floor(), e[1].floor());
        let (w, h) = ((e[2] - c.0).ceil() as usize, (e[3] - c.1).ceil() as usize);
        let here = |q: (f32, f32)| (q.0 - c.0, q.1 - c.1);
        let mut sheet = glow::Sheet::new(w, h);
        if let (Some(r), Some(words)) = (plate, &l.words) {
            let r = [r[0] - c.0, r[1] - c.1, r[2] - c.0, r[3] - c.1];
            let room = glow::label(&mut sheet, r, l.neon.color, fade, scale);
            let y = ((room[1] + room[3]) / 2.0 - words.h as f32 / 2.0).round() as i32;
            if fade >= 1.0 {
                sheet.stamp(&words.px, words.w, words.h, (room[0].round() as i32, y));
            }
        }
        let (body, tail): (Vec<_>, Vec<_>) = (body.iter().copied().map(here).collect(), tail.iter().copied().map(here).collect());
        glow::paint(&mut sheet, &glow::Shot { body: &body, hot: here(hot), tail: &tail, ..shot }, &l.neon);
        l.pane.show(&sheet.bgra(), w, h, (c.0 as i32, c.1 as i32))?;
        l.still = wave.is_none() && l.leaving.is_none() && tail.len() <= 1;
        Ok(())
    }

    /// The words of a label as a picture on its plate.
    fn words(&mut self, text: &str, scale: f32) -> Result<Words> {
        use crate::annotate::Measure;
        let font = TAG_FONT * scale;
        let (tw, th) = self.d2.text(text, font, 480.0 * scale);
        let area = [0.0, 0.0, tw.ceil().max(1.0), th.ceil().max(1.0)];
        let plate = Rgb(glow::PLATE[0], glow::PLATE[1], glow::PLATE[2]);
        let color = Rgb(glow::LETTERS[0], glow::LETTERS[1], glow::LETTERS[2]);
        let l = self.d2.layer(&[Draw::Text { area, text: text.into(), font, pad: (0.0, 0.0), center: false, color, plate: Some(plate), alpha: 1.0 }], area)?;
        Ok(Words { text: text.into(), scale, px: l.px, w: l.w as usize, h: l.h as usize })
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::*;

    /// Runs on a desktop of its own, which is never shown, so nothing appears on the user's screen.
    #[test]
    fn window_floats_without_getting_in_the_way() {
        std::thread::spawn(|| unsafe {
            let d = CreateDesktopW(w!("sayhand-test"), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            SetThreadDesktop(d).unwrap();
            let mut w = Window::new(20, 1.0).unwrap();
            w.at = (300, 200);
            w.paint(None, 1.0).unwrap();
            w.place(true);
            let ex = GetWindowLongW(w.hwnd, GWL_EXSTYLE) as u32;
            for s in [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_TOPMOST, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW] {
                assert_ne!(ex & s.0, 0, "{s:?}");
            }
            let mut r = RECT::default();
            GetWindowRect(w.hwnd, &mut r).unwrap();
            let c = w.corner();
            assert_eq!((r.left, r.top, r.right - r.left), (c.x, c.y, w.side as i32));
            assert!(IsWindowVisible(w.hwnd).as_bool());
            let mut a = 0;
            GetWindowDisplayAffinity(w.hwnd, &mut a).unwrap();
            assert_eq!(a, WDA_EXCLUDEFROMCAPTURE.0, "left out of screen captures");
            // clicks go through: the window under the tip is never ours
            assert_ne!(WindowFromPoint(POINT { x: 302, y: 202 }), w.hwnd);
            w.at = (900, 500);
            w.place(false);
            GetWindowRect(w.hwnd, &mut r).unwrap();
            assert_eq!(r.left, w.corner().x);
            w.hide();
            assert!(!IsWindowVisible(w.hwnd).as_bool());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn it_goes_to_the_top_of_the_screen_and_comes_back_from_there() {
        let on = [0, 0, 1920, 1080];
        assert_eq!(home(on), (960, 24));
        assert_eq!(home([-2560, 100, 0, 1540]), (-1280, 132), "a screen to the left");
        assert_eq!(way_in((900, 60), on), (960, 24));
        assert_eq!(way_in((960, 540), on), (960, 120), "from the middle it is not brought in from far away");
        assert_eq!(way_in((960, 24), on), (960, 24));
        // nothing to do for a while: it goes only if no task is going on
        let tip = Tip::new(NoPointer, Duration::ZERO);
        tip.at(3, 4);
        assert_eq!(tip.get(), None);
        tip.stay();
        tip.at(3, 4);
        assert_eq!(tip.get(), Some((3, 4)));
        tip.leave();
        tip.at(3, 4);
        assert_eq!(tip.get(), None);
        let tip = Tip::default();
        tip.at(5, 6);
        assert_eq!(tip.get(), Some((5, 6)));
        tip.leave();
        assert_eq!((tip.get(), tip.last()), (None, Some((5, 6))));
        let l = Leaving(Instant::now() - LEAVING, (10, 10), (-20, 10));
        assert_eq!(l.now(), (1.0, (-20, 10)));
    }

    #[test]
    fn contextual_cursor_reuses_primary_pointer() {
        #[derive(Clone, Default)]
        struct Record(Arc<Mutex<Vec<String>>>);
        impl Pointer for Record {
            fn at(&self,x:i32,y:i32){self.0.lock().unwrap().push(format!("at {x},{y}"));}
            fn shape(&self,shape:CursorShape){self.0.lock().unwrap().push(format!("{shape:?}"));}
            fn press(&self){self.0.lock().unwrap().push("press".into());}
        }
        let record=Record::default();
        let tip=Tip::new(record.clone(),Duration::MAX);
        tip.at(10,20);
        tip.shape(CursorShape::SizeWe);
        tip.shape(CursorShape::SizeWe);
        tip.text_at((50,60));
        tip.text_at((51,60));
        tip.shape(CursorShape::Arrow);
        assert_eq!(*record.0.lock().unwrap(), ["at 10,20","SizeWe","at 50,60","Text","at 51,60","Arrow"]);
    }

    #[test]
    fn picture() {
        let size = 40.0;
        let ((side, tip), p) = (sides(size), draw(size, None));
        let at = |x: f32, y: f32| p.as_chunks::<4>().0[(tip + y) as usize * side + (tip + x) as usize];
        let c = at(12.0, 12.0);
        assert!(c[3] == 255 && c[..3].iter().max().unwrap() - c[..3].iter().min().unwrap() < 20, "solid, and without a loud color: {c:?}");
        assert!(at(-1.0, 3.0)[..3].iter().all(|&v| v > 100), "light edge");
        assert_eq!(at(-12.0, -12.0), [0; 4], "clear around it");
        assert!(sides(20.0).0 < 56, "small");
        assert!(p.as_chunks::<4>().0.iter().all(|c| c[..3].iter().all(|&v| v <= c[3])), "premultiplied");
        assert!(draw(size, Some(0.5)).as_chunks::<4>().0.iter().all(|c| c[..3].iter().all(|&v| v <= c[3])));
        if let Ok(dir) = std::env::var("SAYHAND_PICTURES") {
            for (n, r) in [("rest", None), ("press", Some(0.15)), ("ripple", Some(0.6))] {
                let mut c = draw(80.0, r);
                let side = sides(80.0).0 as u32;
                // over middle grey, the way Windows blends it
                c.as_chunks_mut::<4>().0.iter_mut().for_each(|p| {
                    let g = 150 * (255 - p[3] as u32) / 255;
                    *p = [(p[2] as u32 + g).min(255) as u8, (p[1] as u32 + g).min(255) as u8, (p[0] as u32 + g).min(255) as u8, 255];
                });
                image::save_buffer(format!("{dir}/{n}.png"), &c, side, side, image::ColorType::Rgba8).unwrap();
            }
        }
    }
}
