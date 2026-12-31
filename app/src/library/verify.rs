//! Checks an installed copy against the list that came with it, and puts back only what is wrong.
//!
//! The mod moves files while it runs: folders wait under another name on dry land, some texture sets change places, and swim clips
//! are swapped for tired ones. All of that is in order and is told apart from damage here. The player's settings are not in the list.
use crate::game::{self, Game, hex};
use crate::{Job, Stage, install, release, system};
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// The names under which the bridge parks a folder.
const PARKED: [&str; 4] = [".dry_off", ".story_off", ".smx_off", ".aqua_off"];
/// Texture sets of `Underwater/Stage` and where they lie while they are in use.
const VISITING: [(&str, &str); 7] = [
    ("underwater/stage/dry1300/texture/", "neptools/data/game2/model/dungeon/map/1300/texture/"),
    ("underwater/stage/toxic/1600/texture/", "neptools/data/game2/model/dungeon/map/1600/texture/"),
    ("underwater/stage/supermax/cells/", MAP_600),
    ("underwater/stage/supermax/admin/", MAP_600),
    ("underwater/stage/supermax/deck/", MAP_600),
    ("underwater/stage/supermax/depths/", MAP_600),
    ("underwater/stage/supermax/storage/", MAP_600),
];
const MAP_600: &str = "neptools/data/game2/model/dungeon/map/0600/";
/// Files the player or this app may change. Old releases still list some of them.
const YOURS: [&str; 6] = ["nep.ini", "reshade.ini", "underwater.ini", "underwater/underwaterbridge.ini", "underwater/fixes.ini", "aquadimensionneptunialauncher.exe"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Files on the list.
    pub total: usize,
    pub missing: Vec<String>,
    pub changed: Vec<String>,
    /// Left over from an older version.
    pub outdated: Vec<String>,
    /// Made from the player's own game at the next start, so nothing is wrong yet.
    pub to_make: usize,
    /// Moved or swapped by the mod itself.
    pub in_use: usize,
}

impl Report {
    pub fn good(&self) -> bool {
        self.missing.is_empty() && self.changed.is_empty() && self.outdated.is_empty()
    }
}

/// Where a listed file lies now, with parked folders taken into account. The parked folder wins: what lies under the real name
/// meanwhile is a visiting set.
fn place(root: &Path, rel: &str) -> PathBuf {
    let mut at = root.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let parked = PARKED.iter().map(|s| at.join(format!("{part}{s}"))).find(|p| i + 1 < parts.len() && p.is_dir());
        at = parked.unwrap_or_else(|| at.join(part));
    }
    at
}

/// The place of a texture set that is out visiting.
fn visiting(root: &Path, rel: &str) -> Option<PathBuf> {
    let low = rel.to_lowercase();
    VISITING.iter().find_map(|(stage, live)| low.strip_prefix(stage).map(|rest| root.join(live).join(rest)))
}

/// ".../chara/101/motion/082.cl3" is ("101", "082.cl3").
fn clip(rel: &str) -> Option<(String, String)> {
    let mut p = rel.rsplit('/');
    let (file, dir, who) = (p.next()?, p.next()?, p.next()?);
    (file.ends_with(".cl3") && dir.starts_with("motion")).then(|| (who.to_string(), file.to_string()))
}

/// The bridge fills a swapped clip up with zeros to the size the game expects.
fn body(b: &[u8]) -> &[u8] {
    &b[..b.iter().rposition(|x| *x != 0).map_or(0, |i| i + 1)]
}

enum Found {
    Fine,
    InUse,
    ToMake,
    Missing,
    Changed,
}

struct List {
    root: PathBuf,
    /// Path as written, SHA-256.
    files: Vec<(String, String)>,
    hashes: HashSet<String>,
    clips: HashMap<(String, String), Vec<String>>,
    /// Rebuilt from the game's own packs.
    made: HashSet<String>,
}

impl List {
    fn read(root: &Path) -> Result<Self> {
        let text = fs::read_to_string(root.join("Underwater/install_manifest.txt")).context("The mod's own file list is missing. Install the mod again.")?;
        let files: Vec<_> = text
            .trim_start_matches('\u{feff}')
            .lines()
            .filter_map(|l| l.split_once('|'))
            .map(|(h, p)| (p.replace('\\', "/"), h.to_lowercase()))
            .filter(|(p, _)| !p.split('/').any(|x| x == ".." || x.is_empty() || x.contains(':')))
            .collect();
        if files.is_empty() {
            bail!("The mod's own file list is empty. Install the mod again.");
        }
        let mut clips: HashMap<_, Vec<String>> = HashMap::new();
        for (p, _) in &files {
            if let Some(c) = clip(&p.to_lowercase()) {
                clips.entry(c).or_default().push(p.clone());
            }
        }
        let made = fs::read_to_string(root.join("Underwater/Data/retail_files.txt")).unwrap_or_default();
        Ok(List {
            root: root.to_path_buf(),
            hashes: files.iter().map(|f| f.1.clone()).collect(),
            clips,
            made: made.lines().filter_map(|l| l.split('|').next()).map(|p| p.replace('\\', "/").to_lowercase()).collect(),
            files,
        })
    }

    fn look(&self, rel: &str, want: &str) -> Found {
        let low = rel.to_lowercase();
        if YOURS.contains(&low.as_str()) {
            return Found::Fine;
        }
        let at = place(&self.root, rel);
        let Ok(data) = fs::read(&at) else {
            if at.is_file() {
                return Found::Changed; // it is there and cannot be read
            }
            if visiting(&self.root, rel).is_some_and(|p| fs::read(p).is_ok_and(|b| hex(&Sha256::digest(&b)) == want)) {
                return Found::InUse;
            }
            return if self.made.contains(&low) { Found::ToMake } else { Found::Missing };
        };
        let got = hex(&Sha256::digest(&data));
        if got == want {
            return Found::Fine;
        }
        if !data.is_empty() && self.hashes.contains(&got) && (low.starts_with("neptools/") || low.starts_with("underwater/stage/")) {
            return Found::InUse;
        }
        let mine = body(&data);
        let twin = |p: &String| p != rel && fs::read(place(&self.root, p)).is_ok_and(|b| body(&b) == mine);
        if !mine.is_empty() && clip(&low).and_then(|c| self.clips.get(&c)).is_some_and(|all| all.iter().any(twin)) {
            return Found::InUse;
        }
        Found::Changed
    }
}

/// Old files that this version no longer has, still byte for byte as they were shipped.
fn outdated(root: &Path) -> Vec<String> {
    let list = fs::read_to_string(root.join("Underwater/Data/obsolete_files.txt")).unwrap_or_default();
    list.lines()
        .filter_map(|l| {
            let mut p = l.split('|');
            let (rel, size, sum) = (p.next()?, p.next()?, p.next()?.trim());
            if !install::stays_inside(Path::new(rel)) {
                return None;
            }
            let at = root.join(rel);
            let same = fs::metadata(&at).is_ok_and(|m| m.is_file() && m.len().to_string() == size) && release::file_sha256(&at).is_ok_and(|h| h.eq_ignore_ascii_case(sum));
            same.then(|| rel.replace('\\', "/"))
        })
        .collect()
}

pub fn has_list(root: &Path) -> bool {
    root.join("Underwater/install_manifest.txt").is_file()
}

/// Reads every file of the installed mod. Changes nothing.
pub fn verify(root: &Path, job: &Job) -> Result<Report> {
    if system::is_running(game::EXE) {
        bail!("Close the game first. It moves files while it runs.");
    }
    let list = List::read(root)?;
    let (next, done) = (AtomicUsize::new(0), AtomicU64::new(0));
    let report = Mutex::new(Report { total: list.files.len(), ..Default::default() });
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while !job.cancel.load(Ordering::Relaxed) {
                    let Some((rel, want)) = list.files.get(next.fetch_add(1, Ordering::Relaxed)) else { return };
                    let found = list.look(rel, want);
                    let mut r = report.lock().unwrap();
                    match found {
                        Found::Fine => {}
                        Found::InUse => r.in_use += 1,
                        Found::ToMake => r.to_make += 1,
                        Found::Missing => r.missing.push(rel.clone()),
                        Found::Changed => r.changed.push(rel.clone()),
                    }
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    (job.report)(Stage::Verify, n, list.files.len() as u64);
                }
            });
        }
    });
    job.check()?;
    let mut r = report.into_inner().unwrap();
    r.missing.sort();
    r.changed.sort();
    r.outdated = outdated(root);
    Ok(r)
}

/// Puts back what `verify` found, from the archive of the installed version. Everything else stays as it is, and a changed file is
/// kept in the app's folder first. Returns how many files were put right.
pub fn repair(game: &Game, bad: &Report, archive: &Path, job: &Job) -> Result<usize> {
    let mut only: HashSet<String> = bad.missing.iter().chain(&bad.changed).map(|p| p.to_lowercase()).collect();
    let keep = system::data_dir().join("Replaced files").join(install::now());
    let mut count = 0;
    if !only.is_empty() {
        let staging = install::fetch(game, archive, &mut only, job)?;
        let put = || -> Result<usize> {
            let mut n = 0;
            for rel in bad.missing.iter().chain(&bad.changed) {
                let (from, to) = (staging.join(rel), place(&game.root, rel));
                if !from.is_file() {
                    continue; // made from the player's own game at the next start
                }
                if to.is_file() {
                    let copy = keep.join(rel);
                    fs::create_dir_all(copy.parent().context("no folder")?)?;
                    fs::copy(&to, copy)?;
                }
                fs::create_dir_all(to.parent().context("no folder")?)?;
                install::replace(&from, &to).with_context(|| format!("{rel} could not be written. Close programs that use the game folder and try again."))?;
                n += 1;
                (job.report)(Stage::Copy, n as u64, only.len() as u64);
            }
            Ok(n)
        };
        let r = put();
        let _ = install::clear(&staging);
        count = r?;
        // a changed file that the mod makes itself: gone, it is made again at the next start
        let list = List::read(&game.root)?;
        for rel in bad.changed.iter().filter(|r| list.made.contains(&r.to_lowercase())) {
            let at = place(&game.root, rel);
            if at.is_file() && !list.files.iter().any(|(p, h)| p == rel && release::file_sha256(&at).is_ok_and(|x| x == *h)) {
                let copy = keep.join(rel);
                fs::create_dir_all(copy.parent().context("no folder")?)?;
                fs::copy(&at, copy)?;
                fs::remove_file(&at)?;
                count += 1;
            }
        }
    }
    count += outdated(&game.root).len();
    install::drop_obsolete(&game.root);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn tells_damage_from_the_mods_own_moves() {
        let t = std::env::temp_dir().join(format!("aqua-verify-{}", std::process::id()));
        let put = |rel: &str, b: &[u8]| {
            let p = t.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b).unwrap();
        };
        let c = "neptools/data/GAME2/model/chara";
        let shipped: Vec<(String, &[u8])> = vec![
            (format!("{c}/101/motion/082.cl3"), b"swim"),
            ("Underwater/Stage/o2tiers/t1/101/motion/082.cl3".into(), b"tired"),
            ("Underwater/Stage/dry1300/texture/a.tid".into(), b"dry"),
            ("neptools/data/GAME2/model/dungeon/map/1300/texture/a.tid".into(), b"wet"),
            ("Underwater/Data/Eyes.txt".into(), b"eyes"),
            ("Underwater/Data/Faces.txt".into(), b"faces"),
            ("X3DAudio1_7.dll".into(), b"dll"),
            ("nep.ini".into(), b"old default"),
            ("neptools/DLC/retail.cl3".into(), b"retail"),
        ];
        let rows: Vec<String> = shipped.iter().map(|(p, b)| format!("{}|{}", hex(&Sha256::digest(b)).to_uppercase(), p.replace('/', "\\"))).collect();
        put("Underwater/install_manifest.txt", rows.join("\r\n").as_bytes());
        put("Underwater/Data/retail_files.txt", b"neptools/DLC/retail.cl3|x|y|0|1|z\n");
        for (p, b) in &shipped[..8] {
            put(p, b);
        }
        let (report, cancel) = (|_, _, _| {}, AtomicBool::new(false));
        let job = Job { report: &report, cancel: &cancel };
        let run = || verify(&t, &job).unwrap();
        assert_eq!(run(), Report { total: 9, to_make: 1, ..Default::default() });
        // what the mod does: parks the characters with a tired clip in place, and lends out a texture set
        put(&format!("{c}/101/motion/082.cl3"), b"tired\0\0\0");
        fs::rename(t.join(c), t.join(format!("{c}.dry_off"))).unwrap();
        let map = t.join("neptools/data/GAME2/model/dungeon/map/1300");
        fs::rename(map.join("texture"), map.join("texture.aqua_off")).unwrap();
        fs::rename(t.join("Underwater/Stage/dry1300/texture"), map.join("texture")).unwrap();
        put("nep.ini", b"my own");
        let r = run();
        assert!(r.good(), "{r:?}");
        assert_eq!((r.in_use, r.to_make), (2, 1));
        // damage
        fs::remove_file(t.join("Underwater/Data/Eyes.txt")).unwrap();
        put("X3DAudio1_7.dll", b"other");
        put(&format!("{c}.dry_off/101/motion/082.cl3"), b"broken");
        put("Underwater/Data/Faces.txt", b"");
        let r = run();
        assert_eq!(r.missing, ["Underwater/Data/Eyes.txt"]);
        assert_eq!(r.changed, ["Underwater/Data/Faces.txt".to_string(), "X3DAudio1_7.dll".into(), format!("{c}/101/motion/082.cl3")]);
        fs::remove_dir_all(t).unwrap();
    }
}
