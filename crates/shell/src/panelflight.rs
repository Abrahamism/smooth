//! The genie for the shell's own panels: a popover or a notification card comes out of its icon and goes back
//! into it. It is the same funnel as the one for a real window (`crate::genie`), drawn inside our own overlay
//! from a picture of the panel, so the panel itself is never deformed while it is live.
use crate::state::What;
use smooth_compose::{Bitmap, Gfx, Layer};
use smooth_core::genie::{strips_for, Edges, Genie, Turn};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::UI::Composition::*;
use windows_numerics::{Matrix3x2, Matrix4x4, Vector2};

/// Samples of the two curves handed to the compositor, which goes between them by itself.
const KEYFRAMES: u32 = 30;
/// Each strip draws this many rows more than its own, so that no seam shows between two of them.
const OVERLAP_ROWS: f32 = 1.0;
/// A tall panel would otherwise become hundreds of compositor sprites and stutter as it opens.
const MAX_STRIPS: u32 = 64;

/// Which panel the flight belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A panel floating above the bar (calendar, notifications, player, quick settings…).
    Pop,
}

struct Piece {
    visual: SpriteVisual,
    top: f32,
    rows: f32,
}

pub struct Flight {
    pub opening: bool,
    pub what: What,
    pub target: Target,
    start: Instant,
    seconds: f32,
    parent: ContainerVisual,
    stage: ContainerVisual,
    /// Keeps the surface the strips show.
    _layer: Layer,
    _bitmap: Rc<Bitmap>,
    _drive: CompositionPropertySet,
}

/// Cut the picture into strips as high as `window_h` allows.
fn cut(gfx: &Gfx, root: &ContainerVisual, layer: &Layer, (w, h): (u32, u32), window_h: u32) -> Result<Vec<Piece>> {
    let surface = layer.brush().Surface()?;
    let count = strips_for(window_h).min(MAX_STRIPS);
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

/// Tie every strip to `bend` and `shift`, set to the first frame of the flight, the same curves as the genie
/// of a real window.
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
    let stretch = window.height() / image.1;
    for p in pieces {
        let y0 = window.top + p.top * stretch;
        let y1 = y0 + p.rows * stretch;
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

impl Flight {
    /// Start a flight over `parent` (the overlay's panels container). `window` is the panel's rectangle on the
    /// screen, `slot` the icon or mouth it comes out of, both in physical pixels of the overlay. `flip`: the
    /// icon is above the panel (a bar on top), so the frame runs upside down.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        gfx: &Rc<Gfx>,
        parent: &ContainerVisual,
        pixels: smooth_platform::image::Pixels,
        window: Edges,
        slot: Edges,
        flip: bool,
        screen: (f32, f32),
        reverse: bool,
        seconds: Duration,
        opening: bool,
        what: What,
        target: Target,
    ) -> Option<Flight> {
        if seconds.is_zero() {
            return None;
        }
        let turn = Turn::new(flip, screen.1);
        let g = Genie { window: turn.edges(window), slot: turn.edges(slot) };
        if g.travel() < 24.0 || g.window.height() < 1.0 || g.window.width() < 1.0 {
            return None;
        }
        let pixels = if flip { pixels.flipped() } else { pixels };
        let layer = gfx.layer().ok()?;
        let bitmap = Bitmap::new(pixels.w, pixels.h, pixels.bgra);
        layer.paint(pixels.w as f32, pixels.h as f32, 1.0, |q| q.image(&bitmap, q.area(), 0.0, 1.0)).ok()?;
        let c = &gfx.compositor;
        let stage = c.CreateContainerVisual().ok()?;
        stage.SetSize(Vector2 { X: screen.0, Y: screen.1 }).ok()?;
        if turn.flipped {
            stage.SetTransformMatrix(Matrix4x4 { M11: 1.0, M22: -1.0, M33: 1.0, M42: turn.height, M44: 1.0, ..Matrix4x4::default() }).ok()?;
        }
        stage.SetClip(&c.CreateInsetClipWithInsets(0.0, 0.0, 0.0, (turn.height - g.slot.bottom).max(0.0)).ok()?).ok()?;
        let pieces = cut(gfx, &stage, &layer, (pixels.w, pixels.h), window.height().round().max(1.0) as u32).ok()?;
        let drive = bind(gfx, &g, &pieces, (pixels.w as f32, pixels.h as f32), reverse).ok()?;
        launch(c, &g, &drive, reverse, seconds.as_secs_f32()).ok()?;
        parent.Children().ok()?.InsertAtTop(&stage).ok()?;
        Some(Flight { opening, what, target, start: Instant::now(), seconds: seconds.as_secs_f32(), parent: parent.clone(), stage, _layer: layer, _bitmap: bitmap, _drive: drive })
    }

    pub fn end(&self) -> Instant {
        self.start + Duration::from_secs_f32(self.seconds)
    }
    pub fn done(&self, now: Instant) -> bool {
        now >= self.end()
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        let _ = self.parent.Children().and_then(|c| c.Remove(&self.stage));
    }
}
