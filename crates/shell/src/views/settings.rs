//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 232.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 12.0;

const INTERFACE: &[Page] = &[Page::General, Page::Look, Page::Bar, Page::Home, Page::Search];
const BEHAVIOUR: &[Page] = &[Page::Alerts, Page::Keys, Page::Ai];
const ACCOUNT: &[Page] = &[Page::Feeds, Page::Privacy];

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

fn subtitle(p: Page) -> &'static str {
    match p {
        Page::General => tr("The essentials of your shell"),
        Page::Look => tr("Colour, glass and motion"),
        Page::Bar => tr("What lives on the bar and where"),
        Page::Home => tr("What the pill opens"),
        Page::Search => tr("How Start and search work"),
        Page::Alerts => tr("What gets your attention, and how"),
        Page::Keys => tr("Keys Smooth takes over from Windows"),
        Page::Ai => tr("Where your limits come from and how they show"),
        Page::Feeds => tr("Weather, calendars and GitHub"),
        Page::Privacy => tr("What stays on this PC, and what goes online"),
        Page::About => tr("Version, updates and licence"),
    }
}

fn groups() -> [(&'static str, &'static [Page]); 3] {
    [(tr("Interface"), INTERFACE), (tr("Behaviour"), BEHAVIOUR), (tr("Account"), ACCOUNT)]
}

fn words(p: Page) -> Vec<&'static str> {
    let mut v = vec![page(p).1];
    match p {
        Page::General => {
            v.extend([tr("Language"), tr("What to call you"), tr("Size"), tr("Clock"), tr("Week starts on Monday"), tr("Start with Windows"), tr("Replace the taskbar"), tr("Step aside for games")])
        }
        Page::Look => v.extend([
            tr("Glass"),
            tr("Motion"),
            tr("Theme"),
            tr("Background"),
            tr("Tint"),
            tr("Accent"),
            tr("Typeface"),
            tr("Character"),
            tr("Speed"),
            tr("Scroll long titles"),
            tr("Colour from the album cover"),
        ]),
        Page::Bar => v.extend([
            tr("Position"),
            tr("Place on the screen"),
            tr("On every screen"),
            tr("Island at the top"),
            tr("Only on the main screen"),
            tr("Open apps"),
            tr("Floating panels"),
            tr("Hide by itself"),
            tr("Islands"),
            tr("Tray icons"),
            tr("Apps"),
            tr("App icon size"),
            tr("Magnify icons"),
            tr("Show names while pointing"),
            tr("Middle-click to close an app"),
        ]),
        Page::Home => v.extend([tr("What the pill opens"), tr("Music"), tr("Timer and focus"), tr("Stash"), tr("To do"), tr("Notifications"), tr("Calendar"), tr("Focus"), tr("Length")]),
        Page::Search => v.extend([tr("Search"), tr("Start"), tr("Search the web with"), tr("Find files"), tr("Show recent files"), tr("Show all apps")]),
        Page::Alerts => v.extend([
            tr("Notifications"),
            tr("Do not disturb"),
            tr("Show previews"),
            tr("Place on the screen"),
            tr("Alignment"),
            tr("For how long"),
            tr("Offer login codes"),
            tr("Screenshots"),
            tr("From other programs"),
            tr("Muted"),
        ]),
        Page::Keys => v.extend([tr("Taken over from Windows"), tr("Windows key"), "Alt+Tab", tr("Volume keys"), "Win+V", tr("All shortcuts")]),
        Page::Ai => v.extend([
            tr("Where the numbers come from"),
            "OpenCode",
            "Claude",
            "Codex",
            tr("Something else"),
            tr("Example of such a file"),
            tr("Accounts"),
            tr("On the bar"),
            tr("How much to show"),
            tr("Numbers and rings show"),
            tr("Which limit"),
            tr("Tell me about my limits"),
        ]),
        Page::Feeds => v.extend([tr("Weather"), tr("Town"), tr("Units"), tr("Calendars"), tr("Add a calendar"), tr("Accounts"), "GitHub"]),
        Page::Privacy => v.extend([tr("What stays here"), tr("Remember what I copy"), tr("What goes online"), tr("Your data")]),
        Page::About => v.extend([tr("Version"), tr("Look for new versions"), tr("Quit")]),
    }
    v
}

fn page_score(st: &State, p: Page) -> Option<i32> {
    let q = st.draft(Field::SettingsSearch).trim();
    if q.is_empty() {
        return None;
    }
    let mut best = smooth_core::search::score(q, page(p).1).map(|s| s + 200);
    for w in words(p).into_iter().skip(1) {
        if let Some(s) = smooth_core::search::score(q, w) {
            best = Some(best.map_or(s, |b| b.max(s)));
        }
    }
    best
}

/// Whether a page survives the search in the sidebar.
pub fn matches(st: &State, p: Page) -> bool {
    st.draft(Field::SettingsSearch).trim().is_empty() || page_score(st, p).is_some()
}

/// The page Enter should open: the best match for what is in the search.
pub fn first_match(st: &State) -> Option<Page> {
    if st.draft(Field::SettingsSearch).trim().is_empty() {
        return None;
    }
    let mut best: Option<(i32, Page)> = None;
    for p in Page::ALL {
        if let Some(s) = page_score(st, p) {
            if best.is_none_or(|(b, _)| s > b) {
                best = Some((s, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn button_atom(ui: &mut Ui, r: Rect, act: Act, on: bool, glyph: char, name: &str) {
    let c = ui.c;
    if on {
        ui.p.fill(r, 10.0, c.glow);
        ui.p.stroke(r, 10.0, 1.0, c.line);
        ui.p.fill(rect(r.x + 1.0, r.cy() - 10.0, 5.0, 20.0), 2.5, c.accent.alpha(0.18));
        ui.p.fill(rect(r.x + 2.0, r.cy() - 7.0, 3.0, 14.0), 1.5, c.accent);
    }
    ui.spot(r, name, 10.0, act).role = Role::Radio(on);
    let mut q = r.inset(12.0, 0.0);
    ui.p.icon(glyph, q.cut_left(16.0), 14.0, if on { c.accent } else { c.dim });
    q.cut_left(10.0);
    ui.text(name, q, 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
}

fn search_field(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let on = ui.st.field == Some(Field::SettingsSearch);
    let empty = ui.st.draft(Field::SettingsSearch).is_empty();
    ui.p.fill(r, 10.0, if on { c.raised } else { c.well });
    if on {
        ui.p.stroke(r, 10.0, 1.0, c.accent.alpha(0.55));
    }
    let mut q = r.inset(10.0, 0.0);
    ui.p.icon(g::SEARCH, q.cut_left(15.0), 13.0, if on { c.accent } else { c.faint });
    q.cut_left(8.0);
    let show_hint = empty && !on && ui.p.measure(tr("Search settings"), 12.5, 400) + 38.0 <= q.w;
    if show_hint {
        ui.right("Ctrl K", rect(r.right() - 42.0, r.y, 34.0, r.h), 10.0, 400, c.faint);
    }
    let w = if show_hint { (q.w - 38.0).max(10.0) } else { q.w };
    let s = ui.spot(r, tr("Search settings"), 10.0, Act::Field(Field::SettingsSearch));
    s.role = Role::Field;
    s.glow = None;
    ui.edit(rect(q.x, q.y, w, q.h), Field::SettingsSearch, tr("Search settings"), 12.5);
}

fn about_item(ui: &mut Ui, foot: Rect, cur: Page) {
    let c = ui.c;
    let on = cur == Page::About;
    let r = rect(foot.x, foot.y + foot.h - 34.0, foot.w, 34.0);
    let name = tr("About");
    if on {
        ui.p.fill(r, 10.0, c.glow);
        ui.p.stroke(r, 10.0, 1.0, c.line);
        ui.p.fill(rect(r.x + 1.0, r.cy() - 10.0, 5.0, 20.0), 2.5, c.accent.alpha(0.18));
        ui.p.fill(rect(r.x + 2.0, r.cy() - 7.0, 3.0, 14.0), 1.5, c.accent);
    }
    ui.spot(r, name, 10.0, Act::Open(What::Settings(Page::About))).role = Role::Radio(on);
    let mut q = r.inset(12.0, 0.0);
    ui.p.icon(g::INFO, q.cut_left(16.0), 14.0, if on { c.accent } else { c.dim });
    q.cut_left(10.0);
    let mut end = q.right() - 10.0;
    if ui.st.update.newer().is_some() {
        ui.p.circle(end - 3.5, r.cy(), 3.5, c.accent);
        end -= 12.0;
    }
    let ver = format!("v{}", Version::own());
    ui.right(&ver, rect(end - 46.0, r.y, 46.0, r.h), 10.5, 400, c.faint);
    let label_w = (end - 46.0 - q.x - 6.0).max(10.0);
    ui.text(name, rect(q.x, q.y, label_w, q.h), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let side = a.cut_left(NAV);
    {
        let p = &mut *ui.p;
        p.clip(side);
        for (rad, alpha) in [(270.0, 0.007), (225.0, 0.008), (185.0, 0.009), (150.0, 0.011), (118.0, 0.013), (88.0, 0.015), (60.0, 0.018)] {
            p.circle(side.x - 4.0, side.y + 2.0, rad, c.accent.alpha(alpha));
        }
        p.unclip();
    }
    ui.p.fill(rect(side.right(), side.y, 1.0, side.h), 0.0, c.line);
    let mut nav = side.inset(12.0, 14.0);
    let mut brand = nav.cut_top(36.0);
    mark(ui, rect(brand.x + 6.0, brand.cy() - 12.0, 24.0, 24.0));
    brand.cut_left(38.0);
    ui.text(smooth_core::APP, brand, 15.0, 600, c.text);
    nav.cut_top(10.0);
    let field = nav.cut_top(32.0);
    search_field(ui, field);
    nav.cut_top(8.0);
    let foot = nav.cut_bottom(34.0);
    let mut shown = 0;
    for (label, pages) in groups() {
        let vis: Vec<Page> = pages.iter().copied().filter(|x| matches(ui.st, *x)).collect();
        if vis.is_empty() {
            continue;
        }
        nav.cut_top(if shown == 0 { 2.0 } else { 10.0 });
        let head = nav.cut_top(24.0);
        ui.text(label, head.inset(10.0, 0.0), 11.0, 600, c.faint);
        for x in vis {
            let slot = nav.cut_top(36.0);
            let r = rect(slot.x, slot.y, slot.w, 34.0);
            let (gl, name) = page(x);
            button_atom(ui, r, Act::Open(What::Settings(x)), x == p, gl, name);
            shown += 1;
        }
    }
    if shown == 0 {
        nav.cut_top(14.0);
        ui.center(tr("Nothing found"), rect(nav.x, nav.y, nav.w, 24.0), 12.5, 400, c.faint);
    }
    about_item(ui, foot, p);
    let mut a = a.inset(28.0, 18.0);
    let head = a.cut_top(58.0);
    let close = rect(head.right() - 30.0, head.y, 30.0, 30.0);
    ui.icon_button(close, g::CLOSE, tr("Close"), Act::Close);
    let title_w = (close.x - head.x - 10.0).max(120.0);
    ui.text(page(p).1, rect(head.x, head.y - 2.0, title_w, 32.0), 22.0, 600, c.text);
    ui.text(subtitle(p), rect(head.x, head.y + 31.0, title_w, 19.0), 12.5, 400, c.faint);
    a.cut_top(6.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true);
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let plan = {
        let mut l = List::new(ui, a, true);
        rows(&mut l, p);
        l.end()
    };
    let mut l = List::new(ui, a, false);
    l.plan = plan;
    rows(&mut l, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Rows walked so far when painting.
    row: usize,
    /// Whether the first section label is behind us.
    started: bool,
    /// Whether the last row opened a card.
    open: bool,
    /// First or last row of its group, one byte per row.
    plan: Vec<u8>,
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        List { ui, a, dry, row: 0, open: false, started: false, plan: vec![] }
    }
    fn end(mut self) -> Vec<u8> {
        self.break_group();
        self.plan
    }
    fn break_group(&mut self) {
        if self.dry && self.open {
            if let Some(f) = self.plan.last_mut() {
                *f |= 2;
            }
            self.open = false;
        }
    }
    fn section(&mut self, s: &str) {
        self.break_group();
        self.a.cut_top(if self.started { 14.0 } else { 2.0 });
        self.started = true;
        let r = self.a.cut_top(26.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.0, 600, self.ui.c.faint);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let h = if sub.is_empty() { 48.0 } else { 58.0 };
        let r = self.a.cut_top(h);
        let flags = if self.dry {
            let mut f = 0u8;
            if !self.open {
                f |= 1;
                self.open = true;
            }
            self.plan.push(f);
            0
        } else {
            let i = self.row;
            self.row += 1;
            self.plan.get(i).copied().unwrap_or(3)
        };
        if self.dry {
            return None;
        }
        let (first, last) = (flags & 1 != 0, flags & 2 != 0);
        group_bg(self.ui, r, first, last);
        let c = self.ui.c;
        if !last {
            self.ui.p.fill(rect(r.x + ROW_PAD, r.bottom() - 0.5, r.w - 2.0 * ROW_PAD, 1.0), 0.0, c.line);
        }
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 28.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let inner = self.a.w - 2.0 * ROW_PAD;
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let text = self.ui.p.measure(title, 13.5, 400).max(self.ui.p.measure(sub, 12.0, 400)).min(inner * 0.42);
        let w = (w * items.len() as f32).min((inner - 14.0 - text).max(inner * 0.45));
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        self.break_group();
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

/// One row of a card group, rounded on the outer edges of the group only. The row is split
/// into nine touching pieces, so no part is painted twice and the grey stays even.
fn group_bg(ui: &mut Ui, r: Rect, first: bool, last: bool) {
    let c = ui.c;
    let col = c.card;
    let q = ROW_RADIUS.min(r.h / 2.0).min(r.w / 2.0);
    ui.p.fill(rect(r.x + q, r.y, r.w - 2.0 * q, r.h), 0.0, col);
    ui.p.fill(rect(r.x, r.y + q, q, r.h - 2.0 * q), 0.0, col);
    ui.p.fill(rect(r.right() - q, r.y + q, q, r.h - 2.0 * q), 0.0, col);
    for (x, y, round, cx, cy) in [
        (r.x, r.y, first, r.x + q, r.y + q),
        (r.right() - q, r.y, first, r.right() - q, r.y + q),
        (r.x, r.bottom() - q, last, r.x + q, r.bottom() - q),
        (r.right() - q, r.bottom() - q, last, r.right() - q, r.bottom() - q),
    ] {
        if round {
            ui.p.clip(rect(x, y, q, q));
            ui.p.circle(cx, cy, q, col);
            ui.p.unclip();
        } else {
            ui.p.fill(rect(x, y, q, q), 0.0, col);
        }
    }
}

/// Switches the AI limits island on or off where it really lives.
fn ai_switch(top: bool, on: bool) -> Act {
    Act::Set(Rc::new(move |c: &mut Config| {
        if top {
            if on {
                c.bar.top.order.retain(|x| *x != Island::Ai);
                c.bar.order.retain(|x| *x != Island::Ai);
            } else {
                if !c.bar.top.order.contains(&Island::Ai) {
                    c.bar.top.order.push(Island::Ai);
                }
                c.bar.order.retain(|x| *x != Island::Ai);
            }
        } else if on {
            c.bar.order.retain(|x| *x != Island::Ai);
        } else {
            c.bar.order.push(Island::Ai);
        }
    }))
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Top => tr("Top"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            l.toggle(tr("Island at the top"), tr("Always visible; windows keep clear of it"), cfg.bar.top.enabled, |c| c.bar.top.enabled ^= true);
            if cfg.bar.top.enabled {
                l.toggle(tr("Only on the main screen"), "", !cfg.bar.top.all_screens, |c| c.bar.top.all_screens ^= true);
            }
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => {}
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            let top_on = cfg.bar.top.enabled;
            let top = cfg.bar.top_items();
            if top_on {
                l.section(tr("On the top island"));
                l.note(tr("The pill, clock and status always stay here"));
                if top.contains(&Island::Tray) {
                    l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
                }
                let on = top.contains(&Island::Ai) || cfg.bar.order.contains(&Island::Ai);
                l.switch(tr("AI limits"), "", on, ai_switch(true, on));
            }
            l.section(tr("On the bar"));
            l.note(tr("Drag islands along the bar to arrange them."));
            if !top.contains(&Island::Tray) {
                l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            }
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray && !(top_on && *i == Island::Ai)) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show previews"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            let prev = cfg.alerts.preview;
            let top = |on: bool| -> Change { Rc::new(move |c: &mut Config| c.alerts.preview = PreviewPos::from_parts(on, c.alerts.preview.side())) };
            let side = |at: u8| -> Change { Rc::new(move |c: &mut Config| c.alerts.preview = PreviewPos::from_parts(c.alerts.preview.top(), at)) };
            l.choose(tr("Place on the screen"), "", &[(tr("Top").to_string(), prev.top(), Act::Set(top(true))), (tr("Bottom").to_string(), !prev.top(), Act::Set(top(false)))]);
            l.choose(
                tr("Alignment"),
                "",
                &[
                    (tr("Left").to_string(), prev.side() == 0, Act::Set(side(0))),
                    (tr("Centre").to_string(), prev.side() == 1, Act::Set(side(1))),
                    (tr("Right").to_string(), prev.side() == 2, Act::Set(side(2))),
                ],
            );
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            l.toggle("OpenCode", tr("Reads your limits from OpenCode, never your account"), cfg.ai.opencode, |c| c.ai.opencode ^= true);
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(if cfg.bar.top.enabled { tr("On the top island") } else { tr("On the bar") });
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let top_on = cfg.bar.top.enabled;
            let on = if top_on { cfg.bar.top_items().contains(&Island::Ai) || cfg.bar.order.contains(&Island::Ai) } else { cfg.bar.order.contains(&Island::Ai) };
            l.switch(tr("Show this island"), "", on, ai_switch(top_on, on));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
