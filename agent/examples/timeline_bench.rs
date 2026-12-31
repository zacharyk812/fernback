//! Timeline speed with many files: `cargo run --release --example timeline_bench [files] [snapshots]`
use fernback_agent::catalog::{Catalog, Change};
use fernback_agent::engine::{Kind, Node, Snapshot};
use std::time::Instant;

const EDITS: usize = 500;
const WORDS: [&str; 12] = [
    "report", "holiday", "invoice", "draft", "photo", "budget", "notes", "recipe", "garden", "music", "letter", "plan",
];

fn path(n: usize) -> String {
    let (a, b) = (WORDS[n % 12], WORDS[(n / 12) % 12]);
    format!("/Users/me/Documents/area{:02}/{a}{:03}/{b}-{n}.txt", n / 10_000, (n / 50) % 200)
}

fn node(n: usize, size: usize) -> Change {
    Change::Put(Node { path: path(n), kind: Kind::File, size: size as u64, mtime_ns: size as i64 })
}

fn time<T>(what: &str, mut work: impl FnMut() -> Vec<T>) {
    let mut runs: Vec<_> = (0..21)
        .map(|_| {
            let t = Instant::now();
            let n = work().len();
            (t.elapsed(), n)
        })
        .collect();
    runs.sort();
    println!("{what:<34} median {:>10.2?}  slowest {:>10.2?}  {} results", runs[10].0, runs[20].0, runs[10].1);
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<usize>().expect("a number"));
    let (files, snapshots) = (args.next().unwrap_or(500_000), args.next().unwrap_or(300));
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("catalog.db");
    let mut catalog = Catalog::open(&file)?;
    let snapshot = |n: usize| Snapshot {
        id: format!("{n:064}"),
        time_ns: n as i64,
        number: n as u64,
        computer: String::new(),
        sources: vec![],
        partial: None,
    };

    let start = Instant::now();
    catalog.add_snapshot(&snapshot(0), |put| (0..files).try_for_each(|n| put(node(n, 1))))?;
    println!("first snapshot, {files} files: {:.2?}", start.elapsed());
    let start = Instant::now();
    for s in 1..snapshots {
        catalog.add_snapshot(&snapshot(s), |put| {
            (0..EDITS).try_for_each(|e| put(node((e * 7919 + s * 31) % files, s + 1)))
        })?;
    }
    println!("each later snapshot, {EDITS} edits: {:.2?}", start.elapsed() / (snapshots as u32 - 1));
    drop(catalog);
    println!("size on disk: {} MB", std::fs::metadata(&file)?.len() / 1_000_000);

    let catalog = Catalog::open(&file)?;
    let middle = format!("{:064}", snapshots / 2);
    let folder = path(files / 2).rsplit_once('/').unwrap().0.to_owned();
    time("search, one match", || catalog.search(&format!("-{}.txt", files / 2), 50).unwrap());
    time("search, common word", || catalog.search("invoice", 50).unwrap());
    time("search, no match", || catalog.search("zebra", 50).unwrap());
    time("search, two letters", || catalog.search("zq", 50).unwrap());
    time("open a folder, latest", || catalog.children(&folder, None).unwrap());
    time("open a folder, halfway back", || catalog.children(&folder, Some(&middle)).unwrap());
    time("file history", || catalog.history(&path(31)).unwrap());
    time("pick 50 random files", || catalog.sample_files(50).unwrap());
    Ok(())
}
