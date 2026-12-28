//! The genie: a window is sucked into its icon on the bar, and comes out of it again.
//!
//! The picture of the window is cut into thin horizontal strips. Two things happen, overlapping:
//! 1. its two side edges bend into S-curves that run from the top corners of the window to the icon;
//! 2. the whole picture slides along the funnel those curves make, and vanishes into the icon.
//!
//! All of it is computed for a bar at the bottom of the screen: the icon is "below" the window. For a bar at
//! the top the same maths runs in a frame that is turned upside down ([`Turn`]).
//! Ported from Muelle's `muelle-core::genie`.
use std::f32::consts::PI;

/// A rectangle by its edges, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Edges {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// Where a strip of the picture is drawn in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// Rows of the picture, as fractions of its height.
    pub source_top: f32,
    pub source_bottom: f32,
    /// `None` once the strip is inside the icon.
    pub target: Option<Edges>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genie {
    pub window: Edges,
    pub slot: Edges,
}

/// The sides are bent after this part of the time.
pub const BEND_END: f32 = 0.5;
/// The picture starts to slide at this part of the time.
pub const SLIDE_START: f32 = 0.15;

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Genie {
    /// How far the sides have bent towards the icon at time `t` (0 to 1).
    pub fn bend(t: f32) -> f32 {
        smoothstep(t / BEND_END)
    }
    /// How far the picture has slid into the icon at time `t` (0 to 1). It speeds up, like something pulled in.
    pub fn slide(t: f32) -> f32 {
        let x = ((t - SLIDE_START) / (1.0 - SLIDE_START)).clamp(0.0, 1.0);
        x * x
    }
    /// How far the picture travels, in pixels.
    pub fn travel(&self) -> f32 {
        (self.slot.bottom - self.window.top).max(0.0)
    }

    /// Left and right edge of the picture at height `y`.
    fn sides(&self, y: f32, bend: f32) -> (f32, f32) {
        let span = self.slot.top - self.window.top;
        let along = if span > 0.0 { ((y - self.window.top) / span).clamp(0.0, 1.0) } else { 1.0 };
        let curve = (1.0 - (PI * along).cos()) / 2.0 * bend;
        (self.window.left + (self.slot.left - self.window.left) * curve, self.window.right + (self.slot.right - self.window.right) * curve)
    }

    /// Place the strips for time `t`: 0 is the window as it is, 1 is all of it inside the icon.
    pub fn frame(&self, t: f32, strips: &mut [Strip]) {
        let count = strips.len().max(1) as f32;
        let height = self.window.height();
        let bend = Self::bend(t);
        let shift = Self::slide(t) * self.travel();
        for (i, s) in strips.iter_mut().enumerate() {
            let (a, b) = (i as f32 / count, (i + 1) as f32 / count);
            let top = self.window.top + a * height + shift;
            let bottom = (self.window.top + b * height + shift).min(self.slot.bottom);
            s.source_top = a;
            s.source_bottom = b;
            s.target = (top < self.slot.bottom).then(|| {
                let (left, right) = self.sides((top + bottom) / 2.0, bend);
                Edges { left, top, right, bottom }
            });
        }
    }
}

/// How many strips a window of this height is cut into: one for every few rows, so that the edge of the funnel
/// does not show steps.
pub fn strips_for(height: u32) -> u32 {
    (height / 3).clamp(1, 400)
}

/// The frame the genie runs in. A bar at the bottom is the frame itself; at the top everything is turned upside down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub flipped: bool,
    /// Height of the screen the frame covers, in pixels.
    pub height: f32,
}

impl Turn {
    pub fn new(bar_on_top: bool, height: f32) -> Turn {
        Turn { flipped: bar_on_top, height }
    }
    /// A rectangle of the screen, as it reads in the frame.
    pub fn edges(&self, local: Edges) -> Edges {
        if self.flipped {
            Edges { left: local.left, right: local.right, top: self.height - local.bottom, bottom: self.height - local.top }
        } else {
            local
        }
    }
}

/// The part of `a` that is inside `b`, if there is any.
pub fn clip(a: Edges, b: Edges) -> Option<Edges> {
    let r = Edges { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENIE: Genie = Genie { window: Edges { left: 200.0, top: 100.0, right: 1000.0, bottom: 600.0 }, slot: Edges { left: 1200.0, top: 1000.0, right: 1260.0, bottom: 1060.0 } };

    fn frame(t: f32) -> Vec<Strip> {
        let mut s = vec![Strip { source_top: 0.0, source_bottom: 0.0, target: None }; 50];
        GENIE.frame(t, &mut s);
        s
    }
    fn targets(t: f32) -> Vec<Edges> {
        frame(t).iter().filter_map(|s| s.target).collect()
    }

    #[test]
    fn it_starts_as_the_window_is() {
        let all = targets(0.0);
        assert!(all.iter().all(|e| e.left == 200.0 && e.right == 1000.0));
        assert!(all[0].top == 100.0 && all[49].bottom == 600.0);
    }
    #[test]
    fn nothing_is_left_outside_the_icon_at_the_end() {
        assert!(targets(1.0).is_empty());
    }
    #[test]
    fn strips_stay_one_below_the_other() {
        for t in [0.2, 0.5, 0.8] {
            assert!(targets(t).windows(2).all(|p| (p[0].bottom - p[1].top).abs() < 1e-3), "{t}");
        }
    }
    #[test]
    fn nothing_is_drawn_below_the_icon() {
        for i in 0..=20 {
            assert!(targets(i as f32 / 20.0).iter().all(|e| e.bottom <= 1060.0 && e.top < 1060.0));
        }
    }
    #[test]
    fn the_picture_narrows_towards_the_icon() {
        let w: Vec<f32> = targets(0.6).iter().map(|e| e.width()).collect();
        assert!(w.windows(2).all(|p| p[1] <= p[0] + 1e-3));
    }
    #[test]
    fn it_is_never_narrower_than_the_icon() {
        for i in 0..=20 {
            assert!(targets(i as f32 / 20.0).iter().all(|e| e.width() >= 60.0 - 1e-3));
        }
    }
    #[test]
    fn the_top_waits_for_the_slide() {
        assert_eq!(targets(SLIDE_START)[0].top, 100.0);
    }
    #[test]
    fn the_strips_cover_the_whole_picture() {
        let s = frame(0.3);
        assert!(s[0].source_top == 0.0 && s[49].source_bottom == 1.0);
    }
    #[test]
    fn the_curves_are_monotonic_and_reach_their_ends() {
        assert_eq!((Genie::bend(0.0), Genie::bend(1.0)), (0.0, 1.0));
        assert_eq!((Genie::slide(0.0), Genie::slide(SLIDE_START), Genie::slide(1.0)), (0.0, 0.0, 1.0));
        let mut last = (0.0, 0.0);
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let now = (Genie::bend(t), Genie::slide(t));
            assert!(now.0 >= last.0 && now.1 >= last.1);
            last = now;
        }
    }
    #[test]
    fn a_bar_on_top_runs_the_same_maths_upside_down() {
        let turn = Turn::new(true, 1080.0);
        // A window near the top of the screen, a slot in the bar at the very top.
        let window = Edges { left: 300.0, top: 200.0, right: 900.0, bottom: 700.0 };
        let slot = Edges { left: 1000.0, top: 8.0, right: 1040.0, bottom: 48.0 };
        let (w, s) = (turn.edges(window), turn.edges(slot));
        assert_eq!(w, Edges { left: 300.0, top: 380.0, right: 900.0, bottom: 880.0 });
        // The slot is below the window in the frame, so it is a genie after all.
        assert!(s.top > w.top && s.bottom > w.bottom);
        // Flipping twice gives back what we had.
        assert_eq!(turn.edges(w), window);
        let straight = Turn::new(false, 1080.0);
        assert_eq!(straight.edges(window), window);
    }
    #[test]
    fn an_icon_next_to_the_window_still_moves_it_down() {
        // The icon is not below the window but beside it: no funnel, the picture just goes along.
        let g = Genie { window: Edges { left: 0.0, top: 900.0, right: 400.0, bottom: 1000.0 }, slot: Edges { left: 500.0, top: 1010.0, right: 540.0, bottom: 1050.0 } };
        let mut s = vec![Strip { source_top: 0.0, source_bottom: 0.0, target: None }; 10];
        g.frame(0.5, &mut s);
        assert!(s.iter().filter_map(|s| s.target).all(|e| e.left >= 0.0 && e.right <= 540.0 + 1e-3));
        g.frame(1.0, &mut s);
        assert!(s.iter().all(|s| s.target.is_none()));
    }
    #[test]
    fn strips_are_one_for_a_few_rows() {
        assert_eq!(strips_for(0), 1);
        assert_eq!(strips_for(300), 100);
        assert_eq!(strips_for(10_000), 400);
    }
    #[test]
    fn clipping_keeps_what_is_inside() {
        let screen = Edges { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
        let over = Edges { left: -7.0, top: 10.0, right: 800.0, bottom: 1200.0 };
        assert_eq!(clip(over, screen), Some(Edges { left: 0.0, top: 10.0, right: 800.0, bottom: 1080.0 }));
        assert_eq!(clip(Edges { left: 2000.0, top: 0.0, right: 2100.0, bottom: 50.0 }, screen), None);
    }
}
