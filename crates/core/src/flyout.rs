//! Where a flyout that a tray icon opened should sit.
//!
//! Some programs put their tray flyout at a corner of the screen instead of next to the
//! icon that was clicked. This decides, without Windows, whether a new window looks like
//! one of those flyouts and where beside the icon it belongs.

/// Rectangle in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub const fn center_x(&self) -> i32 {
        self.left + self.width() / 2
    }
    pub const fn center_y(&self) -> i32 {
        self.top + self.height() / 2
    }
    /// How far apart two rectangles are: zero when they touch or overlap.
    pub fn gap(&self, other: &Area) -> i32 {
        let dx = if self.right < other.left {
            other.left - self.right
        } else if other.right < self.left {
            self.left - other.right
        } else {
            0
        };
        let dy = if self.bottom < other.top {
            other.top - self.bottom
        } else if other.bottom < self.top {
            self.top - other.bottom
        } else {
            0
        };
        dx.max(dy)
    }
}

/// The icon clicked, the monitor it is on, and the fixed top island if the icon belongs to it
/// or to a panel opened from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub icon: Area,
    pub monitor: Area,
    pub top_island: Option<Area>,
}

/// What a window looks like to the decision. The platform fills this from Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub area: Area,
    pub top_level: bool,
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    pub owned: bool,
    pub in_taskbar: bool,
    pub app_window: bool,
    pub thick_frame: bool,
    pub native_menu: bool,
    pub dialog: bool,
}

/// How far a window has to be from its icon before it counts as misplaced.
pub const FAR: i32 = 120;
/// Space between the icon and the flyout.
const GAP: i32 = 8;
/// Space between the flyout and the edge of the monitor.
const MARGIN: i32 = 10;

/// Where the new window should go, or `None` when it is not a flyout to move.
pub fn target(anchor: &Anchor, win: &Candidate) -> Option<Area> {
    if !win.top_level || !win.visible || win.minimized || win.cloaked || win.owned || win.in_taskbar || win.app_window || win.thick_frame || win.native_menu || win.dialog {
        return None;
    }
    let monitor = anchor.monitor;
    let (w, h) = (win.area.width(), win.area.height());
    if w <= 0 || h <= 0 || monitor.width() <= 0 || monitor.height() <= 0 {
        return None;
    }
    // A normal app window is not something to move.
    if w as i64 * 2 >= monitor.width() as i64 || h as i64 * 2 >= monitor.height() as i64 {
        return None;
    }
    if win.area.gap(&anchor.icon) <= FAR {
        return None;
    }
    let usable = Area { left: monitor.left + MARGIN, top: monitor.top + MARGIN, right: monitor.right - MARGIN, bottom: monitor.bottom - MARGIN };
    if w > usable.width() || h > usable.height() {
        return None;
    }
    let center_x = if anchor.icon.width() > 0 { anchor.icon.center_x() } else { anchor.top_island.unwrap_or(anchor.icon).center_x() };
    let x = (center_x - w / 2).clamp(usable.left, usable.right - w);
    let y = if let Some(top) = anchor.top_island {
        // A flyout opened from the fixed top island or one of its panels stays under the island,
        // even after the panel that held the icon closes.
        let below = top.bottom + GAP;
        if below >= usable.top && below + h <= usable.bottom {
            below
        } else {
            (usable.bottom - h).max(usable.top)
        }
    } else {
        let below = anchor.icon.bottom + GAP;
        let above = anchor.icon.top - GAP - h;
        let fits = |y: i32| y >= usable.top && y + h <= usable.bottom;
        let top_half = anchor.icon.center_y() < monitor.top + monitor.height() / 2;
        let (first, second) = if top_half { (below, above) } else { (above, below) };
        if fits(first) {
            first
        } else if fits(second) {
            second
        } else {
            first.clamp(usable.top, usable.bottom - h)
        }
    };
    Some(Area { left: x, top: y, right: x + w, bottom: y + h })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(area: Area) -> Candidate {
        Candidate { area, top_level: true, visible: true, minimized: false, cloaked: false, owned: false, in_taskbar: false, app_window: false, thick_frame: false, native_menu: false, dialog: false }
    }

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn a_powertoys_flyout_moves_below_the_icon_that_opened_it() {
        // Icon of the background panel on the upper half of the main screen; flyout in the corner.
        let anchor = Anchor { icon: area(948, 474, 986, 512), monitor: area(0, 0, 1920, 1080), top_island: None };
        let flyout = win(area(1520, 564, 1920, 1080));
        assert_eq!(target(&anchor, &flyout), Some(area(767, 520, 1167, 1036)));
    }

    #[test]
    fn an_icon_on_the_top_bar_opens_below_and_one_on_the_bottom_bar_above() {
        let monitor = area(0, 0, 1920, 1080);
        let top = Anchor { icon: area(1173, 1, 1197, 25), monitor, top_island: None };
        assert_eq!(target(&top, &win(area(1500, 600, 1900, 900))), Some(area(985, 33, 1385, 333)));
        // Near the right edge it is clamped to the monitor with the margin still there.
        let bottom = Anchor { icon: area(1800, 1038, 1832, 1070), monitor, top_island: None };
        assert_eq!(target(&bottom, &win(area(100, 100, 400, 300))), Some(area(1610, 830, 1910, 1030)));
    }

    #[test]
    fn a_flyout_from_a_panel_of_the_top_island_hangs_under_the_island_not_the_closing_panel() {
        let monitor = area(0, 0, 1920, 1080);
        let island = area(620, 1, 1299, 25);
        // PowerToys icon low in the quick panel; the flyout goes under the island, aligned with the icon.
        let anchor = Anchor { icon: area(1080, 474, 1118, 512), monitor, top_island: Some(island) };
        assert_eq!(target(&anchor, &win(area(1520, 564, 1920, 1080))), Some(area(899, 33, 1299, 549)));
        // A pinned icon on the top island also lands under it.
        let pinned = Anchor { icon: area(1197, 1, 1221, 25), monitor, top_island: Some(island) };
        assert_eq!(target(&pinned, &win(area(1520, 564, 1820, 864))), Some(area(1059, 33, 1359, 333)));
        // A centered launcher covering the panel icon, or a normal thick-framed app window, is not moved.
        assert_eq!(target(&anchor, &win(area(585, 258, 1335, 718))), None);
        let mut app = win(area(1520, 564, 1920, 1080));
        app.thick_frame = true;
        assert_eq!(target(&anchor, &app), None);
    }

    #[test]
    fn a_flyout_from_a_panel_is_clamped_to_the_monitor_and_works_on_another_screen() {
        let main = area(0, 0, 1920, 1080);
        let island = area(620, 1, 1299, 25);
        // Icon near the left edge: x would go negative without the margin clamp.
        let left = Anchor { icon: area(0, 474, 38, 512), monitor: main, top_island: Some(island) };
        assert_eq!(target(&left, &win(area(1520, 564, 1920, 1080))), Some(area(10, 33, 410, 549)));
        // Another monitor: stays in its own screen, under its own top island.
        let other = Anchor { icon: area(2500, 474, 2538, 512), monitor: area(1920, -120, 3840, 1080), top_island: Some(area(2400, -119, 3000, -95)) };
        let got = target(&other, &win(area(3500, 400, 3900, 700))).expect("moved");
        assert_eq!(got, area(2319, -87, 2719, 213));
        assert!(got.left >= 1930 && got.right <= 3830);
    }

    #[test]
    fn a_flyout_on_another_monitor_stays_inside_that_monitor() {
        let anchor = Anchor { icon: area(3500, 900, 3530, 930), monitor: area(1920, -120, 3840, 1080), top_island: None };
        // Lower half of that screen: above the icon, around it horizontally.
        assert_eq!(target(&anchor, &win(area(2000, 200, 2300, 400))), Some(area(3365, 692, 3665, 892)));
    }

    #[test]
    fn a_tall_flyout_near_the_middle_is_clamped_to_the_screen() {
        let anchor = Anchor { icon: area(900, 520, 938, 558), monitor: area(0, 0, 1920, 1080), top_island: None };
        let flyout = win(area(0, 0, 400, 530));
        let got = target(&anchor, &flyout).expect("still fits vertically");
        assert_eq!((got.top, got.bottom), (540, 1070));
    }

    #[test]
    fn normal_windows_menus_and_windows_next_to_the_icon_are_left_alone() {
        let anchor = Anchor { icon: area(948, 474, 986, 512), monitor: area(0, 0, 1920, 1080), top_island: None };
        let far = area(1520, 564, 1920, 1080);
        let changes: [fn(&mut Candidate); 10] = [
            |w| w.top_level = false,
            |w| w.visible = false,
            |w| w.minimized = true,
            |w| w.cloaked = true,
            |w| w.owned = true,
            |w| w.in_taskbar = true,
            |w| w.app_window = true,
            |w| w.thick_frame = true,
            |w| w.native_menu = true,
            |w| w.dialog = true,
        ];
        for change in changes {
            let mut w = win(far);
            change(&mut w);
            assert_eq!(target(&anchor, &w), None);
        }
        // Half the screen or larger is an app window.
        assert_eq!(target(&anchor, &win(area(1520, 0, 1920, 540))), None);
        assert_eq!(target(&anchor, &win(area(0, 0, 960, 1000))), None);
        // A centered launcher that covers the clicked icon is not a flyout either.
        assert_eq!(target(&anchor, &win(area(585, 258, 1335, 718))), None);
        // Exactly at the limit is still next to the icon; one pixel farther is moved.
        assert_eq!(target(&anchor, &win(area(1106, 474, 1406, 600))), None);
        assert!(target(&anchor, &win(area(1107, 474, 1407, 600))).is_some());
        // Window spanning a whole monitor in one direction.
        assert_eq!(target(&anchor, &win(area(0, 564, 1920, 700))), None);
    }
}
