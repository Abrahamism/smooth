//! The floating preview of a new notification.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{painter::Shared, Align};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

pub const H: f32 = 68.0;
pub const SHOT_H: f32 = 40.0;
pub const SHOT_ROUND: f32 = 9.0;

fn shot_thumb(st: &State) -> Option<f32> {
    let p = st.stash.get(st.shot?.id)?.picture.as_ref()?;
    Some((SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round())
}

/// Where the picture sits inside the screenshot preview, from its top-left corner.
pub fn shot_place(st: &State) -> Option<Rect> {
    Some(rect(12.0, (H - SHOT_H) / 2.0, shot_thumb(st)?, SHOT_H))
}

pub fn shot_size(st: &State, sh: &Shared) -> (f32, f32) {
    let tw = shot_thumb(st).unwrap_or(44.0);
    let text = sh.measure(tr("Screenshot"), 13.5, 600, None).0.max(sh.measure(tr("Drag it anywhere"), 12.5, 400, None).0).ceil();
    ((12.0 + tw + 10.0 + text + 8.0 + 30.0 + 12.0).max(250.0), H)
}

pub fn draw_shot(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(shot) = st.shot else { return };
    let Some(item) = st.stash.get(shot.id) else { return };
    let a = ui.p.area();
    let s = ui.spot(a, &format!("{}: {}", tr("Screenshot"), tr("Drag it anywhere")), 16.0, Act::Open(What::Shot));
    s.take = Some(shot.id);
    let mut r = a.inset(12.0, 0.0);
    let tw = shot_thumb(st).unwrap_or(44.0);
    let thumb = r.cut_left(tw).center(tw, SHOT_H);
    match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
        Some(b) if !shot.away => {
            ui.p.image(&b, thumb, SHOT_ROUND, 1.0);
            ui.p.stroke(thumb, SHOT_ROUND, 1.0, c.line);
        }
        _ => ui.p.fill(thumb, SHOT_ROUND, c.track),
    }
    r.cut_left(10.0);
    let close = r.cut_right(30.0).center(28.0, 28.0);
    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::ShotDismiss);
    r.cut_right(8.0);
    ui.text(tr("Screenshot"), rect(r.x, a.y + 12.0, r.w, 20.0), 13.5, 600, c.text);
    ui.text(tr("Drag it anywhere"), rect(r.x, a.y + 32.0, r.w, 18.0), 12.5, 400, c.dim);
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let Some(Toast { note: n, .. }) = &st.toast else { return (280.0, H) };
    let body = n.body.replace('\n', " · ");
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    let text = sh.measure(title, 13.5, 600, None).0.max(sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 360.0).ceil();
    ((16.0 + 34.0 + 12.0 + text + 8.0 + 30.0 + 12.0).max(280.0), H)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let a = ui.p.area();
    let act = match &t.to {
        To::Sender => Act::NoteOpen(n.id),
        To::Update => Act::Open(What::Update),
    };
    ui.spot(a, &format!("{}: {}. {}", n.app, n.title, n.body), 16.0, act);
    let mut r = a.inset(16.0, 0.0);
    let icon = r.cut_left(34.0).center(34.0, 34.0);
    match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, icon),
        Some(picked) => ui.p.fill(icon.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, icon.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, icon, 20.0, c.dim),
    }
    r.cut_left(12.0);
    let close = r.cut_right(30.0).center(28.0, 28.0);
    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    r.cut_right(8.0);
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " · ") };
    let title_r = rect(r.x, a.y + 12.0, r.w, 20.0);
    let body_r = rect(r.x, a.y + 32.0, r.w, 18.0);
    // With the pointer resting here, a line too long for its place scrolls by instead of being cut off.
    let scrolling = st.toast_hover && st.cfg.look.marquee && st.look.animations;
    if scrolling && ui.p.measure(&body, 12.5, 400) > body_r.w {
        ui.text(title, title_r, 13.5, 600, c.text);
        ui.out.marquee = Some((body_r, body, Ui::style(12.5, 400, c.dim, Align::Left)));
    } else if scrolling && ui.p.measure(title, 13.5, 600) > title_r.w {
        ui.out.marquee = Some((title_r, title.to_string(), Ui::style(13.5, 600, c.text, Align::Left)));
        ui.text(&body, body_r, 12.5, 400, c.dim);
    } else {
        ui.text(title, title_r, 13.5, 600, c.text);
        ui.text(&body, body_r, 12.5, 400, c.dim);
    }
}
