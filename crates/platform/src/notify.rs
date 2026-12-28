//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::looks::Looks;
use smooth_core::toast::{face, lines, link, Face};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
    })
}

/// How long a dismissed notification stays out after Windows stopped listing it. The list can lose an entry for a
/// moment (the database is still being written) and hand it back afterwards.
const GRACE: Duration = Duration::from_secs(20);

/// The ids the user got rid of, and when each was last seen listed (or dismissed).
type Gone = HashMap<u32, Instant>;

fn gone_path() -> PathBuf {
    crate::util::data_dir().join("notifications-dismissed.json")
}

fn load_gone(path: &Path, now: Instant) -> Gone {
    smooth_core::store::load::<Vec<u32>>(path).into_iter().map(|id| (id, now)).collect()
}

fn save_gone(path: &Path, gone: &Gone) {
    let mut ids: Vec<u32> = gone.keys().copied().collect();
    ids.sort_unstable();
    let _ = smooth_core::store::save(path, &ids);
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows has dropped them for good, which is when they stayed away for `GRACE`. `present` are the ids it
/// lists now; `shown` the ones the panel had; `cleared` means the user just cleared everything. Returns
/// whether the set of ids to keep out changed.
fn still_gone(gone: &mut Gone, present: &[u32], shown: &[u32], cleared: bool, now: Instant) -> bool {
    let before: HashSet<u32> = gone.keys().copied().collect();
    if cleared {
        for id in present.iter().chain(shown) {
            gone.insert(*id, now);
        }
    }
    for id in present {
        if let Some(seen) = gone.get_mut(id) {
            *seen = now;
        }
    }
    // Once Windows has forgotten one for long enough, so do we, so a later notification may reuse its id.
    gone.retain(|_, seen| now.saturating_duration_since(*seen) < GRACE);
    before != gone.keys().copied().collect::<HashSet<u32>>()
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let path = gone_path();
        let mut gone = load_gone(&path, Instant::now());
        // Still to be done, if the look right after it fails.
        let (mut cleared, mut forced) = (false, false);
        let mut looks = Looks::default();
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id, Instant::now());
                    save_gone(&path, &gone);
                    forced = true;
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    let now = Instant::now();
                    for n in &last {
                        gone.insert(n.id, now);
                    }
                    save_gone(&path, &gone);
                    (cleared, forced) = (true, true);
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                looks.again();
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                looks.again();
                continue;
            };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            let shown: Vec<u32> = last.iter().map(|n| n.id).collect();
            if still_gone(&mut gone, &ids, &shown, cleared, Instant::now()) {
                save_gone(&path, &gone);
            }
            cleared = false;
            if !forced && seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 {
                ids
            } else {
                looks.again();
                vec![]
            };
            forced = false;
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains_key(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(gone: &Gone) -> HashSet<u32> {
        gone.keys().copied().collect()
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        let (mut gone, t) = (Gone::new(), Instant::now());
        // The user clears while 1, 2 and 3 are listed: all are remembered.
        still_gone(&mut gone, &[1, 2, 3], &[], true, t);
        assert_eq!(ids(&gone), HashSet::from([1, 2, 3]));
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1], &[], false, t + Duration::from_secs(2));
        assert_eq!(ids(&gone), HashSet::from([1, 2, 3]));
        // Windows drops 2 and it stays away longer than the grace: forgotten, the other two stay out.
        let t = t + Duration::from_secs(4);
        still_gone(&mut gone, &[1, 3], &[], false, t);
        assert_eq!(ids(&gone), HashSet::from([1, 2, 3]));
        still_gone(&mut gone, &[1, 3], &[], false, t + GRACE);
        assert_eq!(ids(&gone), HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4], &[], false, t + GRACE);
        assert!(!gone.contains_key(&4));
        // Once they all leave for long enough, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[], &[], false, t + GRACE * 3);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        let t = Instant::now();
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = Gone::from([(7, t)]);
        still_gone(&mut gone, &[7, 8], &[], false, t + Duration::from_secs(1));
        assert!(gone.contains_key(&7), "held back while Windows still lists it");
        // Windows lists nothing for a moment, then hands 7 back: still held back.
        still_gone(&mut gone, &[], &[], false, t + Duration::from_secs(3));
        assert!(gone.contains_key(&7), "a brief gap does not make it forgotten");
        still_gone(&mut gone, &[7, 8], &[], false, t + Duration::from_secs(4));
        assert!(gone.contains_key(&7));
        assert!(!gone.contains_key(&8));
        // Gone for good: forgotten.
        still_gone(&mut gone, &[8], &[], false, t + Duration::from_secs(4) + GRACE);
        assert!(gone.is_empty());
    }

    #[test]
    fn clearing_while_windows_lists_nothing_still_remembers_what_the_panel_showed() {
        let (mut gone, t) = (Gone::new(), Instant::now());
        // The listener comes back empty right after the clear, but the panel had 5 and 6.
        still_gone(&mut gone, &[], &[5, 6], true, t);
        assert_eq!(ids(&gone), HashSet::from([5, 6]));
        // They come back a few seconds later: left out. A new one (9) is not.
        still_gone(&mut gone, &[5, 6, 9], &[], false, t + Duration::from_secs(5));
        assert_eq!(ids(&gone), HashSet::from([5, 6]));
    }
    #[test]
    fn dismissed_ids_survive_a_restart() {
        let p = std::env::temp_dir().join(format!("smooth-dismissed-{}.json", std::process::id()));
        let t = Instant::now();
        let gone = Gone::from([(4, t), (9, t)]);
        save_gone(&p, &gone);
        let later = t + Duration::from_secs(3600);
        let mut again = load_gone(&p, later);
        assert_eq!(ids(&again), HashSet::from([4, 9]));
        assert!(!still_gone(&mut again, &[4, 9, 10], &[], false, later), "listing them again leaves the set alone");
        assert_eq!(ids(&again), HashSet::from([4, 9]));
        assert!(still_gone(&mut again, &[10], &[], false, later + GRACE), "absent for good: forget them");
        save_gone(&p, &again);
        assert!(load_gone(&p, later + GRACE).is_empty());
        let _ = std::fs::remove_file(&p);
    }
}
