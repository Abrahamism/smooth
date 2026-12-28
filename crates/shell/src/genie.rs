//! The genie of a real window: a click on its icon on the bar sucks it in, a click on a minimized one lets it out.
//!
//! Windows cannot deform the window of another program, so a picture of it does the job, as it does on the Mac.
//!
//! **Putting away.** A picture of what the window shows is taken first (`wins::snapshot`). It is cut into thin strips that
//! lie exactly over the window, in a transparent window of ours that covers the screen and sits right under the bar.
//! Once the system compositor has them on screen, the real window is minimized underneath, with Windows' own animation
//! switched off for it, so nothing of the desktop flashes. Then the strips follow the funnel into the icon; the compositor
//! runs it, at the refresh rate of the screen, not us. A small copy of the picture is kept while the window is minimized.
//!
//! **Bringing back.** The same strips run backwards from the icon, out of the kept copy, over the window that is still
//! minimized; at the end the real window is restored right under the full-size picture, which stays for a moment
//! until the window has painted. A window without a copy (it was minimized some other way) comes back as it always did.
//!
//! Whatever goes wrong, the window is put away or brought back all the same: the genie only ever comes first.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{Overlay, Slot};
use smooth_compose::{Bitmap, Gfx, Layer};
use smooth_core::config::{Edge, Island};
use smooth_core::genie::{clip, strips_for, Edges, Genie, Turn};
use smooth_core::Rect;
use smooth_platform::image::Pixels;
use smooth_platform::util::{hwnd, Monitor};
use smooth_platform::wins;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_future::AsyncActionCompletedHandler;
use windows_numerics::{Matrix3x2, Matrix4x4, Vector2, Vector3};

/// How often the flight looks at its own clock.
pub const STEP_MS: u64 = 8;
/// Samples of the two curves handed to the compositor, which goes between them by itself.
const KEYFRAMES: u32 = 30;
/// Each strip draws this many rows more than its own, so that no seam shows between two of them.
const OVERLAP_ROWS: f32 = 1.0;
/// Before the real window goes, the strips must have been on screen at least this long, and at most this.
const HOLD_MIN: Duration = Duration::from_millis(40);
const HOLD_MAX: Duration = Duration::from_millis(250);
/// How long a window is given to be minimized once we asked.
const PUTTING: Duration = Duration::from_millis(400);
/// Before the real window comes back, its whole picture is shown for a couple of frames, so that the compositor
/// has it on screen (the bottom edge included) and nothing of the restored window shows through.
const LANDING: Duration = Duration::from_millis(34);
/// The full-size picture stays this long after a window was brought back, while it paints itself.
const SETTLE: Duration = Duration::from_millis(250);
/// Nothing in a flight lasts longer than this.
const TIMEOUT: Duration = Duration::from_secs(3);
/// Copies are kept for this many minimized windows, the oldest goes first.
const KEEP: usize = 6;
/// Up to this many pixels a copy is kept as it is; larger ones at half the size, which a quarter of the memory.
const FULL_SIZE: u64 = 2_600_000;
/// An icon is never smaller than this, so that the funnel has a mouth.
const MOUTH: f32 = 8.0;

/// What a window looked like when it was put away, to bring it out of its icon.
pub struct Snap {
    /// As the genie wants it: upside down for a bar on top.
    pixels: Pixels,
    /// What was seen of the window, on the desktop.
    window: Edges,
    /// The screen it was on, and which way the bar was.
    screen: (i32, i32, i32, i32),
    top: bool,
}

/// The copies of the windows that are minimized, the newest last.
pub struct Snaps<T>(Vec<(isize, T)>);
impl<T> Default for Snaps<T> {
    fn default() -> Self {
        Snaps(vec![])
    }
}
impl<T> Snaps<T> {
    pub fn put(&mut self, h: isize, v: T) {
        self.0.retain(|(k, _)| *k != h);
        self.0.push((h, v));
        if self.0.len() > KEEP {
            self.0.remove(0);
        }
    }
    pub fn take(&mut self, h: isize) -> Option<T> {
        let i = self.0.iter().position(|(k, _)| *k == h)?;
        Some(self.0.remove(i).1)
    }
    pub fn has(&self, h: isize) -> bool {
        self.0.iter().any(|(k, _)| *k == h)
    }
    /// Forget those windows that `keep` does not want any more.
    pub fn retain(&mut self, mut keep: impl FnMut(isize) -> bool) {
        self.0.retain(|(k, _)| keep(*k));
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

/// The icon as the mouth of the funnel, from its rectangle in units of the interface to pixels of the screen.
pub fn slot_edges(from: Rect, scale: f32, screen: (i32, i32)) -> Edges {
    let (mut l, mut t, mut r, mut b) = (from.x * scale, from.y * scale, from.right() * scale, from.bottom() * scale);
    for (a, c, max) in [(&mut l, &mut r, screen.0 as f32), (&mut t, &mut b, screen.1 as f32)] {
        *a = a.clamp(0.0, max);
        *c = c.clamp(*a, max);
        if *c - *a < MOUTH {
            let mid = (*a + *c) / 2.0;
            (*a, *c) = ((mid - MOUTH / 2.0).max(0.0), (mid + MOUTH / 2.0).min(max));
        }
    }
    Edges { left: l, top: t, right: r, bottom: b }
}

/// Should the copy of a window of this size be reduced?
fn reduce(w: u32, h: u32) -> bool {
    w as u64 * h as u64 > FULL_SIZE
}

struct Piece {
    visual: SpriteVisual,
    /// First row of the copy, and how many.
    top: f32,
    rows: f32,
}

enum Phase {
    /// The strips lie over the window, until the compositor shows them.
    Hold {
        ready: Instant,
        deadline: Instant,
        committed: Option<Arc<AtomicBool>>,
    },
    /// The window has been asked to go away.
    Putting {
        deadline: Instant,
    },
    Flying {
        start: Instant,
    },
    /// The whole picture is up; the real window is brought back once it is on screen.
    Landing {
        until: Instant,
    },
    /// A window that came back: the last picture stays until it has painted.
    Settle {
        until: Instant,
    },
}

pub struct Flight {
    pub hwnd: isize,
    pub restoring: bool,
    phase: Phase,
    created: Instant,
    seconds: f32,
    overlay: HWND,
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    /// Keeps the surface the strips show.
    _layer: Layer,
    /// The snapshot whole over the window, shown when it comes back so the area below the icon is covered too.
    sheet: Option<SpriteVisual>,
    drive: CompositionPropertySet,
    genie: Genie,
    compositor: Compositor,
    /// The real window still has to be put away, or brought back.
    pending: bool,
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

const CLASS: PCWSTR = w!("SmoothGenie");

/// A window without anything of its own that covers a screen, right under the bar.
fn window(m: &Monitor, under: isize) -> Result<HWND> {
    static ONCE: Once = Once::new();
    unsafe {
        let hi = GetModuleHandleW(None)?;
        ONCE.call_once(|| {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
        });
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let h = CreateWindowExW(ex, CLASS, w!(""), WS_POPUP, m.x, m.y, m.w, m.h, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        // It covers a screen, but is no program in full screen, and Win+Tab does not show it.
        let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
        // Under the bar, so that the window goes behind its glass.
        let at = if under != 0 { Some(hwnd(under)) } else { Some(HWND_TOPMOST) };
        let _ = SetWindowPos(h, at, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        Ok(h)
    }
}

/// Asks the compositor to say when what was built has been handed to the system.
fn commit(c: &Compositor) -> Option<Arc<AtomicBool>> {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let a = c.RequestCommitAsync().ok()?;
    a.SetCompleted(&AsyncActionCompletedHandler::new(move |_, _| {
        flag.store(true, Ordering::Release);
        Ok(())
    }))
    .ok()?;
    Some(done)
}

/// The picture on a surface of its own that every strip shares.
fn paint(gfx: &Rc<Gfx>, p: &Pixels) -> Result<Layer> {
    let layer = gfx.layer()?;
    let b = Bitmap::new(p.w, p.h, p.bgra.clone());
    layer.paint(p.w as f32, p.h as f32, 1.0, |q| q.image(&b, q.area(), 0.0, 1.0))?;
    Ok(layer)
}

/// Cut the picture into strips as high as `window_h` allows.
fn cut(gfx: &Gfx, root: &ContainerVisual, layer: &Layer, (w, h): (u32, u32), window_h: u32) -> Result<Vec<Piece>> {
    let surface = layer.brush().Surface()?;
    let count = strips_for(window_h);
    // A picture of the size of the window is cut on whole rows, so that the first frame matches the screen exactly.
    let exact = h == window_h;
    let row = |i: u32| {
        let r = i as f32 * h as f32 / count as f32;
        if exact {
            r.floor()
        } else {
            r
        }
    };
    let kids = root.Children()?;
    (0..count)
        .map(|i| {
            let (top, rows) = (row(i), row(i + 1) - row(i));
            let brush = gfx.compositor.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            brush.SetHorizontalAlignmentRatio(0.0)?;
            brush.SetVerticalAlignmentRatio(0.0)?;
            brush.SetTransformMatrix(Matrix3x2::translation(0.0, -top))?;
            let visual = gfx.compositor.CreateSpriteVisual()?;
            visual.SetSize(Vector2 { X: w as f32, Y: rows + OVERLAP_ROWS })?;
            visual.SetBrush(&brush)?;
            kids.InsertAtTop(&visual)?;
            Ok(Piece { visual, top, rows })
        })
        .collect()
}

/// Tie every strip to two values, `bend` and `shift`, set to the first frame of the flight. They are `Genie::frame` written
/// as expressions for the compositor: the top of a strip is where it rests plus `shift`, its bottom stops at the icon, and
/// its sides follow the curve of the funnel as far as `bend` says.
fn bind(gfx: &Gfx, g: &Genie, pieces: &[Piece], image: (f32, f32), reverse: bool) -> Result<CompositionPropertySet> {
    let c = &gfx.compositor;
    let (window, slot) = (g.window, g.slot);
    let at = |t: f32| if reverse { 1.0 - t } else { t };
    let drive = c.CreatePropertySet()?;
    drive.InsertScalar(h!("bend"), Genie::bend(at(0.0)))?;
    drive.InsertScalar(h!("shift"), Genie::slide(at(0.0)) * g.travel())?;
    let curve = format!(
        "((1 - Cos(3.14159265 * Clamp(((y0 + Min(y1, {bottom:.3} - d.shift)) * 0.5 + d.shift - ({top:.3})) / {span:.3}, 0, 1))) * 0.5 * d.bend)",
        bottom = slot.bottom,
        top = window.top,
        span = (slot.top - window.top).max(1.0),
    );
    let offset = format!("Vector3(({left:.3}) + ({shrink:.3}) * {curve}, y0 + d.shift, 0)", left = window.left, shrink = slot.left - window.left);
    let scale = format!(
        "Vector3((({width:.3}) + ({narrow:.3}) * {curve}) / {source:.3}, Max(Min(y1, {bottom:.3} - d.shift) - y0, 0) / rows, 1)",
        width = window.width(),
        narrow = slot.width() - window.width(),
        source = image.0,
        bottom = slot.bottom,
    );
    let offset = c.CreateExpressionAnimationWithExpression(&HSTRING::from(offset))?;
    let scale = c.CreateExpressionAnimationWithExpression(&HSTRING::from(scale))?;
    offset.SetReferenceParameter(h!("d"), &drive)?;
    scale.SetReferenceParameter(h!("d"), &drive)?;
    // Screen rows for each row of the picture.
    let stretch = window.height() / image.1;
    for p in pieces {
        let y0 = window.top + p.top * stretch;
        let y1 = y0 + p.rows * stretch;
        // Each start takes a copy of the animation with the values it has now.
        offset.SetScalarParameter(h!("y0"), y0)?;
        offset.SetScalarParameter(h!("y1"), y1)?;
        scale.SetScalarParameter(h!("y0"), y0)?;
        scale.SetScalarParameter(h!("y1"), y1)?;
        scale.SetScalarParameter(h!("rows"), p.rows)?;
        p.visual.StartAnimation(h!("Offset"), &offset)?;
        p.visual.StartAnimation(h!("Scale"), &scale)?;
    }
    Ok(drive)
}

/// Let the compositor play `bend` and `shift` for `seconds`: into the icon, or out of it.
fn launch(c: &Compositor, g: &Genie, drive: &CompositionPropertySet, reverse: bool, seconds: f32) -> Result<()> {
    let at = |t: f32| if reverse { 1.0 - t } else { t };
    let linear = c.CreateLinearEasingFunction()?;
    let animate = |name: &HSTRING, curve: fn(f32) -> f32, amount: f32| -> Result<()> {
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.SetDuration(TimeSpan { Duration: (seconds * 1e7) as i64 })?;
        for i in 0..=KEYFRAMES {
            let t = i as f32 / KEYFRAMES as f32;
            a.InsertKeyFrameWithEasingFunction(t, curve(at(t)) * amount, &linear)?;
        }
        drive.StartAnimation(name, &a)
    };
    animate(h!("bend"), Genie::bend, 1.0)?;
    animate(h!("shift"), Genie::slide, g.travel())
}

/// For a bar on top the whole frame is turned upside down.
fn turned(root: &ContainerVisual, t: Turn) -> Result<()> {
    if t.flipped {
        root.SetTransformMatrix(Matrix4x4 { M11: 1.0, M22: -1.0, M33: 1.0, M42: t.height, M44: 1.0, ..Matrix4x4::default() })?;
    }
    Ok(())
}

/// Nothing is shown below the icon: the strips vanish as they enter it.
fn clipped(c: &Compositor, root: &ContainerVisual, g: &Genie, t: Turn) -> Result<()> {
    root.SetClip(&c.CreateInsetClipWithInsets(0.0, 0.0, 0.0, (t.height - g.slot.bottom).max(0.0))?)
}

fn local(r: Edges, screen: &Monitor) -> Edges {
    Edges { left: r.left - screen.x as f32, top: r.top - screen.y as f32, right: r.right - screen.x as f32, bottom: r.bottom - screen.y as f32 }
}
fn rect_of(m: &Monitor) -> (i32, i32, i32, i32) {
    (m.x, m.y, m.x + m.w, m.y + m.h)
}

struct Built {
    overlay: HWND,
    target: DesktopWindowTarget,
    root: ContainerVisual,
    layer: Layer,
    drive: CompositionPropertySet,
    sheet: Option<SpriteVisual>,
}

impl Flight {
    /// Everything that is the same in both directions: the window of ours, the strips, the funnel.
    fn build(gfx: &Rc<Gfx>, screen: &Overlay, pixels: &Pixels, g: &Genie, turn: Turn, window_h: u32, reverse: bool) -> Result<Built> {
        let overlay = window(&screen.m, screen.show)?;
        let made = (|| -> Result<Built> {
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(overlay, true)? };
            let root = gfx.compositor.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            target.SetRoot(&root)?;
            turned(&root, turn)?;
            clipped(&gfx.compositor, &root, g, turn)?;
            let layer = paint(gfx, pixels)?;
            let pieces = cut(gfx, &root, &layer, (pixels.w, pixels.h), window_h)?;
            let drive = bind(gfx, g, &pieces, (pixels.w as f32, pixels.h as f32), reverse)?;
            // Bringing a window back: its whole picture, below the icon's edge too, waits hidden until the end.
            let sheet = if reverse {
                let surface = layer.brush().Surface()?;
                let brush = gfx.compositor.CreateSurfaceBrushWithSurface(&surface)?;
                brush.SetStretch(CompositionStretch::Fill)?;
                let visual = gfx.compositor.CreateSpriteVisual()?;
                visual.SetOffset(Vector3 { X: g.window.left, Y: g.window.top, Z: 0.0 })?;
                visual.SetSize(Vector2 { X: g.window.width(), Y: g.window.height() })?;
                visual.SetBrush(&brush)?;
                visual.SetIsVisible(false)?;
                root.Children()?.InsertAtTop(&visual)?;
                Some(visual)
            } else {
                None
            };
            Ok(Built { overlay, target, root, layer, drive, sheet })
        })();
        if made.is_err() {
            unsafe {
                let _ = DestroyWindow(overlay);
            }
        }
        made
    }

    /// A window is about to go into its icon. The copy it leaves is for bringing it back.
    fn minimize(gfx: &Rc<Gfx>, screen: &Overlay, h: isize, slot: Edges, top: bool, seconds: f32) -> Option<(Flight, Snap)> {
        if !wins::genie_ok(h) {
            return None;
        }
        let (pixels, frame) = wins::snapshot(h)?;
        let mon = rect_of(&screen.m);
        let all = Edges { left: mon.0 as f32, top: mon.1 as f32, right: mon.2 as f32, bottom: mon.3 as f32 };
        let seen = Edges { left: frame.left as f32, top: frame.top as f32, right: frame.right as f32, bottom: frame.bottom as f32 };
        // Only what is on this screen can fly.
        let part = clip(seen, all)?;
        let pixels = if part != seen { pixels.crop((part.left - seen.left) as u32, (part.top - seen.top) as u32, part.width() as u32, part.height() as u32)? } else { pixels };
        let pixels = if top { pixels.flipped() } else { pixels };
        let turn = Turn::new(top, screen.m.h as f32);
        let g = Genie { window: turn.edges(local(part, &screen.m)), slot: turn.edges(slot) };
        if g.travel() < 24.0 {
            return None;
        }
        let built = Self::build(gfx, screen, &pixels, &g, turn, pixels.h, false).ok()?;
        // What the window does by itself when it goes must not show.
        wins::transitions(h, false);
        let flight = Flight {
            hwnd: h,
            restoring: false,
            phase: Phase::Hold { ready: Instant::now() + HOLD_MIN, deadline: Instant::now() + HOLD_MAX, committed: commit(&gfx.compositor) },
            created: Instant::now(),
            seconds,
            overlay: built.overlay,
            _target: built.target,
            _root: built.root,
            _layer: built.layer,
            sheet: built.sheet,
            drive: built.drive,
            genie: g,
            compositor: gfx.compositor.clone(),
            pending: true,
        };
        let kept = if reduce(pixels.w, pixels.h) { pixels.halved() } else { pixels };
        Some((flight, Snap { pixels: kept, window: part, screen: mon, top }))
    }

    /// A window comes out of its icon, to where it was.
    fn restore(gfx: &Rc<Gfx>, screen: &Overlay, h: isize, slot: Edges, top: bool, seconds: f32, snap: Snap) -> Option<Flight> {
        let mon = rect_of(&screen.m);
        // A copy made for another screen, or for a bar at the other edge, would fly the wrong way.
        if snap.screen != mon || snap.top != top || !wins::genie_restorable(h) {
            return None;
        }
        let turn = Turn::new(top, screen.m.h as f32);
        let g = Genie { window: turn.edges(local(snap.window, &screen.m)), slot: turn.edges(slot) };
        if g.travel() < 24.0 {
            return None;
        }
        let built = Self::build(gfx, screen, &snap.pixels, &g, turn, g.window.height().round() as u32, true).ok()?;
        launch(&gfx.compositor, &g, &built.drive, true, seconds).ok()?;
        wins::transitions(h, false);
        Some(Flight {
            hwnd: h,
            restoring: true,
            phase: Phase::Flying { start: Instant::now() },
            created: Instant::now(),
            seconds,
            overlay: built.overlay,
            _target: built.target,
            _root: built.root,
            _layer: built.layer,
            sheet: built.sheet,
            drive: built.drive,
            genie: g,
            compositor: gfx.compositor.clone(),
            pending: true,
        })
    }

    /// The flight is over: cover the whole window with its snapshot (below the icon's edge included).
    fn whole_picture(&self) -> Result<()> {
        if let Some(sheet) = &self.sheet {
            sheet.SetIsVisible(true)?;
            // What the strips hide below the icon is part of the window too.
            self._root.SetClip(&self.compositor.CreateInsetClipWithInsets(0.0, 0.0, 0.0, 0.0)?)?;
        }
        Ok(())
    }

    /// Go on with the flight. `false` when it is over.
    fn step(&mut self, now: Instant) -> bool {
        if !wins::exists(self.hwnd) {
            self.pending = false;
            return false;
        }
        if now.saturating_duration_since(self.created) > TIMEOUT {
            return false;
        }
        match &self.phase {
            Phase::Hold { ready, deadline, committed } => {
                let shown = committed.as_ref().is_none_or(|c| c.load(Ordering::Acquire));
                if !(now >= *ready && shown || now >= *deadline) {
                    return true;
                }
                // The strips are on screen: the window below them can go.
                self.pending = false;
                wins::minimize(self.hwnd);
                self.phase = Phase::Putting { deadline: now + PUTTING };
            }
            Phase::Putting { deadline } => {
                if wins::iconic(self.hwnd) {
                    if launch(&self.compositor, &self.genie, &self.drive, false, self.seconds).is_err() {
                        return false;
                    }
                    self.phase = Phase::Flying { start: now };
                } else if now >= *deadline {
                    // It did not want to. It stays where it is.
                    return false;
                }
            }
            Phase::Flying { start } => {
                if now.saturating_duration_since(*start).as_secs_f32() < self.seconds {
                    return true;
                }
                if !self.restoring {
                    return false;
                }
                // The whole picture goes up first; the real window waits a couple of frames for it.
                if self.whole_picture().is_err() {
                    self.pending = false;
                    wins::activate(self.hwnd);
                    self.phase = Phase::Settle { until: now + SETTLE };
                } else {
                    self.phase = Phase::Landing { until: now + LANDING };
                }
            }
            Phase::Landing { until } => {
                if now < *until {
                    return true;
                }
                self.pending = false;
                wins::activate(self.hwnd);
                self.phase = Phase::Settle { until: now + SETTLE };
            }
            Phase::Settle { until } => return now < *until,
        }
        true
    }

    /// Do what the flight was there for, if it has not happened yet.
    fn finish(&mut self) {
        if std::mem::take(&mut self.pending) {
            if self.restoring {
                wins::activate(self.hwnd);
            } else {
                wins::minimize(self.hwnd);
            }
        }
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        self.finish();
        unsafe {
            let _ = DestroyWindow(self.overlay);
        }
        wins::transitions(self.hwnd, true);
    }
}

impl App {
    /// Is the genie wanted for something done at `at`? Only for a click on an icon of the bar.
    fn genie_wanted(&self, at: &At) -> bool {
        !self.motion.genie().is_zero() && !self.run.hands_off && !self.game && at.slot == Slot::Bar(Island::Apps) && !self.covered.contains(&at.monitor)
    }

    /// Is a flight on for this window already? Then another click on its icon changes nothing.
    fn genie_flying(&self, h: isize) -> bool {
        self.genie.as_ref().is_some_and(|f| f.hwnd == h)
    }

    /// Put away what is on, now; the window of a flight is minimized or brought back at once.
    pub fn genie_end(&mut self) {
        self.cancel(Tick::Genie);
        self.genie = None;
    }

    /// Minimize `h` into its icon with the genie. `false`: the caller does it the plain way.
    pub fn genie_minimize(&mut self, h: isize, at: &At) -> bool {
        self.genie_start(h, at, false)
    }
    /// Bring `h` out of its icon with the genie. `false`: the caller does it the plain way.
    pub fn genie_restore(&mut self, h: isize, at: &At) -> bool {
        self.genie_start(h, at, true)
    }
    fn genie_start(&mut self, h: isize, at: &At, restoring: bool) -> bool {
        if self.genie_flying(h) {
            if self.genie.as_ref().is_some_and(|f| f.restoring == restoring) {
                return true;
            }
            // The other way round: it is done at once, and the caller goes on from there.
            self.genie_end();
            return false;
        }
        if !self.genie_wanted(at) || restoring && !self.genie_has(h) {
            return false;
        }
        // Another window is on its way: it gets where it is going first.
        self.genie_end();
        let top = self.st.cfg.bar.edge == Edge::Top;
        let seconds = self.motion.genie().as_secs_f32();
        let Some(screen) = self.screens.iter().find(|s| s.m.id == at.monitor) else { return false };
        let slot = slot_edges(at.from, screen.scale, (screen.m.w, screen.m.h));
        let flight = if restoring {
            let Some(snap) = self.snaps.take(h) else { return false };
            Flight::restore(&self.gfx, screen, h, slot, top, seconds, snap)
        } else {
            Flight::minimize(&self.gfx, screen, h, slot, top, seconds).map(|(f, snap)| {
                self.snaps.put(h, snap);
                f
            })
        };
        let Some(flight) = flight else { return false };
        self.genie = Some(flight);
        self.after(Tick::Genie, STEP_MS);
        true
    }
    pub fn genie_tick(&mut self) {
        let Some(mut f) = self.genie.take() else { return };
        if f.step(Instant::now()) {
            self.genie = Some(f);
            self.after(Tick::Genie, STEP_MS);
        }
    }
    /// Windows were listed again: copies of those that are no longer minimized are of no use.
    pub fn genie_tidy(&mut self) {
        if self.snaps.len() == 0 {
            return;
        }
        let flying = self.genie.as_ref().map(|f| f.hwnd);
        let wins = &self.st.wins;
        self.snaps.retain(|h| flying == Some(h) || wins.iter().any(|w| w.hwnd == h && w.minimized));
    }
    pub fn genie_has(&self, h: isize) -> bool {
        self.snaps.has(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::rect;

    #[test]
    fn the_copies_are_kept_for_a_few_windows() {
        let mut s = Snaps::default();
        for h in 1..=(KEEP as isize + 2) {
            s.put(h, h * 10);
        }
        assert_eq!(s.len(), KEEP);
        assert!(!s.has(1) && !s.has(2) && s.has(3));
        assert_eq!(s.take(3), Some(30));
        assert_eq!(s.take(3), None);
        s.put(4, 99);
        assert_eq!(s.take(4), Some(99), "a newer copy replaces the older one");
        s.retain(|h| h > 6);
        assert_eq!(s.len(), 2);
    }
    #[test]
    fn the_icon_is_in_pixels_of_the_screen() {
        let e = slot_edges(rect(100.0, 1000.0, 38.0, 34.0), 1.5, (2560, 1600));
        assert_eq!(e, Edges { left: 150.0, top: 1500.0, right: 207.0, bottom: 1551.0 });
    }
    #[test]
    fn the_mouth_of_the_funnel_stays_open_and_on_the_screen() {
        let tiny = slot_edges(rect(10.0, 10.0, 0.0, 0.0), 1.0, (1920, 1080));
        assert!(tiny.width() >= MOUTH - 1e-3 && tiny.height() >= MOUTH - 1e-3);
        let off = slot_edges(rect(-500.0, 2000.0, 40.0, 40.0), 1.0, (1920, 1080));
        assert!(off.left >= 0.0 && off.right <= 1920.0 && off.top >= 0.0 && off.bottom <= 1080.0);
        assert!(off.right >= off.left && off.bottom >= off.top);
    }
    #[test]
    fn big_copies_are_reduced_and_small_ones_are_not() {
        assert!(!reduce(1920, 1080));
        assert!(reduce(3840, 2160));
        assert!(!reduce(1600, 1600));
    }
    #[test]
    fn a_bar_on_top_turns_the_icon_below_the_window() {
        let t = Turn::new(true, 1080.0);
        let slot = t.edges(slot_edges(rect(900.0, 4.0, 38.0, 34.0), 1.0, (1920, 1080)));
        let window = t.edges(Edges { left: 300.0, top: 200.0, right: 1200.0, bottom: 800.0 });
        let g = Genie { window, slot };
        assert!(g.travel() > 24.0);
        assert!(slot.top > window.top);
    }
}
