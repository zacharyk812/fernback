//! Decides which old snapshots to delete. This only chooses; it never deletes.
//!
//! Kept: everything from the newest two days, one full backup a day for 30 days, then one a week.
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

/// `all` must be oldest first. Snapshots in `protected` are kept, along with what they need.
pub fn choose(all: &[Snapshot], protected: &HashSet<String>) -> Removal {
    let mut chains: Vec<Chain> = Vec::new();
    let mut orphans = Vec::new();
    for snapshot in all {
        match &snapshot.partial {
            None => chains.push(Chain { full: snapshot, partial: vec![] }),
            Some(partial) => match chains.last_mut() {
                Some(chain) if chain.partial.last().unwrap_or(&chain.full).id == partial.base => {
                    chain.partial.push(snapshot)
                }
                _ => orphans.push(snapshot),
            },
        }
    }
    let mut removal = Removal::default();
    // The newest full backup and everything on top of it always stay.
    let Some(newest) = chains.pop() else { return removal };
    let days: Vec<i64> = all.iter().map(day).collect::<BTreeSet<_>>().into_iter().rev().collect();
    let is_within = |s: &Snapshot, count: usize| days.iter().take(count).any(|d| *d == day(s));
    let must_stay = |s: &Snapshot| is_within(s, KEEP_ALL_DAYS) || protected.contains(&s.id);

    // Small backups whose base is gone can't show whole folders. Keep them until a newer full one covers them.
    for orphan in orphans {
        if !must_stay(orphan) && orphan.time_ns < newest.full.time_ns {
            removal.partial.push(orphan.id.clone());
        }
    }
    let mut filled = HashSet::new();
    // Newest first, so the last backup of each day or week is the one kept.
    for chain in chains.iter().rev() {
        let mut needed = chain.partial.len();
        while needed > 0 && !must_stay(chain.partial[needed - 1]) {
            needed -= 1;
        }
        removal.partial.extend(chain.partial[needed..].iter().rev().map(|s| s.id.clone()));

        let full = chain.full;
        // Day 0 was a Thursday, so shift to start weeks on Monday.
        let period =
            if is_within(full, KEEP_DAILY_DAYS) { (false, day(full)) } else { (true, (day(full) + 3).div_euclid(7)) };
        let is_first = filled.insert(period);
        if needed == 0 && !is_first && !must_stay(full) {
            removal.full.push(full.id.clone());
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
        Snapshot { id: id.into(), time_ns, partial: None }
    }
    fn small(id: &str, base: &str, time_ns: i64) -> Snapshot {
        Snapshot { id: id.into(), time_ns, partial: Some(Partial { base: base.into(), changes: String::new() }) }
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
}
