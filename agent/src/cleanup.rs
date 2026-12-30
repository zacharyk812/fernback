//! Decides which old snapshots to delete. This only chooses; it never deletes.
//!
//! Kept for each folder: everything from the newest two days, one full backup a day for 30 days, then one a week.
//! Only days that have backups count. So a clock that jumps ahead, or months with the computer
//! off, can't make everything look old at once.

use crate::engine::Snapshot;
use std::collections::{BTreeSet, HashSet};

const DAY: i64 = 24 * 60 * 60 * 1_000_000_000;
/// Two, because the newest day may have only just begun.
const KEEP_ALL_DAYS: usize = 2;
const KEEP_DAILY_DAYS: usize = 30;

/// What to delete, small ones first, so stopping in between never leaves some without their full backup.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Removal {
    pub partial: Vec<String>,
    pub full: Vec<String>,
}

impl Removal {
    pub fn is_empty(&self) -> bool {
        self.partial.is_empty() && self.full.is_empty()
    }
}

/// A full backup and the small ones that build on it. Each needs all those before it.
struct Chain<'a> {
    full: &'a Snapshot,
    partial: Vec<&'a Snapshot>,
}

fn day(snapshot: &Snapshot) -> i64 {
    snapshot.time_ns.div_euclid(DAY)
}

/// One folder that was backed up, on one computer.
type Source<'a> = (&'a str, &'a str);

/// True if a backup of the folder `outer` includes `path`. Works for both kinds of slashes.
fn covers(outer: &str, path: &str) -> bool {
    path.strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || outer.ends_with(['/', '\\']) || rest.starts_with(['/', '\\']))
}

impl<'a> Chain<'a> {
    fn sources(&self) -> impl Iterator<Item = Source<'a>> + use<'a> {
        let full = self.full;
        full.sources.iter().map(|source| (full.computer.as_str(), source.as_str()))
    }
    fn holds(&self, (computer, path): Source) -> bool {
        self.sources().any(|(c, source)| c == computer && covers(source, path))
    }
    fn all(&self) -> impl Iterator<Item = &'a Snapshot> {
        std::iter::once(self.full).chain(self.partial.iter().copied())
    }
}

/// The newest `count` days that have any of these snapshots.
fn newest_days<'a>(snapshots: impl Iterator<Item = &'a Snapshot>, count: usize) -> HashSet<i64> {
    snapshots.map(day).collect::<BTreeSet<_>>().into_iter().rev().take(count).collect()
}

/// `all` must be oldest first. Snapshots in `protected` are kept, along with what they need.
///
/// The rules apply to each folder by itself, as if it were the only one. So a folder that isn't in the
/// newest backups, because its drive is unplugged, it's no longer chosen, or it was on another
/// computer, keeps its last backups instead of looking deleted.
pub fn choose(all: &[Snapshot], protected: &HashSet<String>) -> Removal {
    let mut chains: Vec<Chain> = Vec::new();
    let mut orphans = Vec::new();
    for (at, snapshot) in all.iter().enumerate() {
        match &snapshot.partial {
            None => chains.push(Chain { full: snapshot, partial: vec![] }),
            Some(partial) => match chains.last_mut() {
                Some(chain) if chain.partial.last().unwrap_or(&chain.full).id == partial.base => {
                    chain.partial.push(snapshot)
                }
                _ => orphans.push((at, snapshot)),
            },
        }
    }
    let mut keep: HashSet<&str> = protected.iter().map(String::as_str).collect();
    let sources: BTreeSet<Source> = chains.iter().flat_map(Chain::sources).collect();
    for source in sources {
        let holding: Vec<&Chain> = chains.iter().filter(|chain| chain.holds(source)).collect();
        // The newest full backup and everything on top of it always stay.
        let Some((newest, older)) = holding.split_last() else { continue };
        keep.extend(newest.all().map(|s| s.id.as_str()));
        let recent = newest_days(holding.iter().flat_map(|chain| chain.all()), KEEP_ALL_DAYS);
        let daily = newest_days(holding.iter().flat_map(|chain| chain.all()), KEEP_DAILY_DAYS);
        let mut filled = HashSet::new();
        // Newest first, so the last backup of each day or week is the one kept.
        for chain in older.iter().rev() {
            keep.extend(chain.all().filter(|s| recent.contains(&day(s))).map(|s| s.id.as_str()));
            let day = day(chain.full);
            // Day 0 was a Thursday, so shift to start weeks on Monday.
            let period = if daily.contains(&day) { (false, day) } else { (true, (day + 3).div_euclid(7)) };
            if filled.insert(period) {
                keep.insert(&chain.full.id);
            }
        }
    }

    let mut removal = Removal::default();
    let recent = newest_days(all.iter(), KEEP_ALL_DAYS);
    // Small backups whose base is gone can't show whole folders. Keep them until a newer full one covers them.
    for (at, orphan) in orphans {
        let is_covered = all[at..].iter().any(|s| s.partial.is_none() && s.computer == orphan.computer);
        if is_covered && !recent.contains(&day(orphan)) && !keep.contains(orphan.id.as_str()) {
            removal.partial.push(orphan.id.clone());
        }
    }
    for chain in chains.iter().rev() {
        let needed = chain.partial.iter().rposition(|s| keep.contains(s.id.as_str())).map_or(0, |last| last + 1);
        removal.partial.extend(chain.partial[needed..].iter().rev().map(|s| s.id.clone()));
        if needed == 0 && !keep.contains(chain.full.id.as_str()) {
            removal.full.push(chain.full.id.clone());
        }
    }
    removal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Partial;

    const HOUR: i64 = DAY / 24;

    fn full(id: &str, time_ns: i64) -> Snapshot {
        Snapshot {
            id: id.into(),
            time_ns,
            number: 0,
            computer: "mac".into(),
            sources: vec!["/home".into()],
            partial: None,
        }
    }
    fn small(id: &str, base: &str, time_ns: i64) -> Snapshot {
        Snapshot { partial: Some(Partial { base: base.into(), changes: String::new() }), ..full(id, time_ns) }
    }
    fn left(all: &[Snapshot], removal: &Removal) -> Vec<Snapshot> {
        let gone: HashSet<_> = removal.partial.iter().chain(&removal.full).collect();
        all.iter().filter(|s| !gone.contains(&s.id)).cloned().collect()
    }
    /// Hourly backups with a full one each day.
    fn history(days: i64) -> Vec<Snapshot> {
        let mut all: Vec<Snapshot> = Vec::new();
        for hour in 0..days * 24 {
            let id = format!("h{hour}");
            let next = if hour % 24 == 5 || all.is_empty() {
                full(&id, hour * HOUR)
            } else {
                small(&id, &all.last().unwrap().id, hour * HOUR)
            };
            all.push(next);
        }
        all
    }
    fn assert_whole(all: &[Snapshot]) {
        for (n, snapshot) in all.iter().enumerate() {
            if let Some(partial) = &snapshot.partial {
                assert!(n > 0 && all[n - 1].id == partial.base, "{} lost its base", snapshot.id);
            }
        }
    }

    #[test]
    fn thins_out_a_long_history() {
        let all = history(200);
        let kept = left(&all, &choose(&all, &HashSet::new()));
        assert_whole(&kept);
        for s in all.iter().filter(|s| s.time_ns >= 198 * DAY) {
            assert!(kept.iter().any(|k| k.id == s.id), "lost a recent snapshot");
        }
        for day in 170..200 {
            assert!(kept.iter().any(|k| k.partial.is_none() && k.time_ns / DAY == day), "nothing left for day {day}");
        }
        let old: Vec<_> = kept.iter().filter(|k| k.time_ns < 170 * DAY).collect();
        assert!((23..=26).contains(&old.len()), "{} weekly backups", old.len());
        assert!(old.windows(2).all(|w| w[1].time_ns - w[0].time_ns <= 8 * DAY), "a week is missing");
        assert_eq!(choose(&kept, &HashSet::new()), Removal::default(), "not settled after one pass");
    }

    #[test]
    fn running_every_day_matches_running_once() {
        let all = history(100);
        let mut kept: Vec<Snapshot> = Vec::new();
        for day in 1..=100 {
            kept.extend(all[((day - 1) * 24) as usize..(day * 24) as usize].iter().cloned());
            kept = left(&kept, &choose(&kept, &HashSet::new()));
            assert_whole(&kept);
        }
        let old = kept.iter().filter(|k| k.time_ns < 70 * DAY).count();
        assert!((9..=12).contains(&old), "{old} weekly backups");
    }

    #[test]
    fn a_clock_that_jumps_ahead_does_not_age_everything() {
        let mut all = history(20);
        let before = left(&all, &choose(&all, &HashSet::new()));
        all.push(full("future", 5000 * DAY));
        let after = left(&all, &choose(&all, &HashSet::new()));
        let fulls = |kept: &[Snapshot]| kept.iter().filter(|s| s.partial.is_none()).count();
        assert_eq!(fulls(&after), fulls(&before) + 1);
    }

    #[test]
    fn protected_snapshots_keep_what_they_build_on() {
        let all = history(60);
        let protected = HashSet::from(["h40".to_owned()]);
        let kept = left(&all, &choose(&all, &protected));
        assert_whole(&kept);
        for hour in 29..=40 {
            assert!(kept.iter().any(|k| k.id == format!("h{hour}")), "h{hour} is needed");
        }
        assert!(!kept.iter().any(|k| k.id == "h41"));
    }

    #[test]
    fn stopping_halfway_leaves_whole_chains() {
        let all = history(40);
        let removal = choose(&all, &HashSet::new());
        for count in 0..=removal.partial.len() {
            let some = Removal { partial: removal.partial[..count].to_vec(), full: vec![] };
            assert_whole(&left(&all, &some));
        }
    }

    #[test]
    fn keeps_the_only_full_backup_however_old() {
        let all = [full("a", 0), small("b", "a", HOUR)];
        assert!(choose(&all, &HashSet::new()).is_empty());
        assert!(choose(&[], &HashSet::new()).is_empty());
    }

    #[test]
    fn orphans_stay_until_a_newer_full_backup_covers_them() {
        let orphan = small("o", "missing", DAY);
        let before = [full("a", 0), orphan.clone()];
        assert!(choose(&before, &HashSet::new()).is_empty());
        let after = [full("a", 0), orphan, full("y", 7 * DAY), full("z", 8 * DAY)];
        assert_eq!(choose(&after, &HashSet::new()).partial, ["o"]);
    }

    #[test]
    fn a_folder_that_left_keeps_its_last_backups() {
        let mut all = history(10);
        // The drive goes away, or another computer takes over.
        let old = all.len();
        for later in history(60).into_iter().skip(240) {
            let id = |id: &str| format!("new {id}");
            let partial = later.partial.map(|p| Partial { base: id(&p.base), ..p });
            all.push(Snapshot { id: id(&later.id), sources: vec!["/home/other".into()], partial, ..later });
        }
        let kept = left(&all, &choose(&all, &HashSet::new()));
        for s in all[..old].iter().filter(|s| s.time_ns >= 8 * DAY) {
            assert!(kept.iter().any(|k| k.id == s.id), "lost {}, from the folder's last days", s.id);
        }
        for day in 0..10 {
            let is_kept = kept.iter().any(|k| k.sources == ["/home"] && k.partial.is_none() && day == k.time_ns / DAY);
            assert!(is_kept, "nothing left for day {day}");
        }
    }

    #[test]
    fn a_folder_inside_a_chosen_one_is_covered() {
        assert!(covers("/a", "/a") && covers("/a", "/a/b") && covers("/", "/a") && covers("C:\\", "C:\\a"));
        assert!(!covers("/a", "/ab") && !covers("/a/b", "/a"));
        let inner = Snapshot { sources: vec!["/home/ana".into()], ..full("inner", 0) };
        let all = [inner, full("b", 7 * DAY), full("c", 8 * DAY), full("d", 9 * DAY)];
        // It counts as that day's backup, but isn't held on to as the last one of its folder.
        let mut later = all.to_vec();
        later.insert(1, full("same day", HOUR));
        assert_eq!(choose(&later, &HashSet::new()).full, ["inner"]);
        assert!(choose(&all, &HashSet::new()).is_empty());
    }
}
