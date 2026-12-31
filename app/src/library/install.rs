//! Puts the mod into the game folder and takes it out again.
//!
//! Install: unpack next to the game -> check every file against the release's own list -> only then move the files in.
//! Until the move starts nothing in the game has changed. If the move is cut off, `finish` goes on from there.
use crate::game::{self, BACKUP, Game, READY, STAGING, STAMP, hex};
use crate::{Job, Stage, profiles, release, settings, system};
use anyhow::{Context, Result, bail};
use sevenz_rust2::{ArchiveReader, Password};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::SystemTime;

const MANIFEST: &str = "underwater/install_manifest.txt";
const DAMAGED: &str = "The archive is damaged. Download it again.";
const RETAIL: &str = "underwater/data/retail_files.txt";

fn guard(game: &Game) -> Result<()> {
    if game.workshop {
        bail!("This is the folder the mod is developed in. The app does not install or remove anything here.");
    }
    if system::is_running(game::EXE) {
        bail!("The game is running. Close it and try again.");
    }
    if !game.writable {
        bail!("Windows does not let the app write to the game folder.");
    }
    Ok(())
}

/// Installs or updates from a release archive.
pub fn install(game: &Game, archive: &Path, job: &Job) -> Result<()> {
    guard(game)?;
    let mut game = game.clone();
    if game.unfinished {
        // The half-moved version is replaced as a whole: finish it first, so its file list is in place.
        finish(&game, job)?;
        game = game::inspect(&game.root).context("The game folder is gone.")?;
    }
    let game = &game;
    let sum = release::file_sha256(archive)?;
    let staging = game.root.join(STAGING);
    clear(&staging)?;
    let unpacked = unpack(archive, &staging, &game.root, None, job).and_then(|hashes| check(&staging, &hashes));
    if let Err(e) = unpacked {
        let _ = clear(&staging);
        return Err(e);
    }
    let version = game::readme_version(&staging).unwrap_or_else(|| "1.0.0".into());
    fs::write(staging.join(STAMP), format!("{version}\n{sum}\n"))?;
    backup_saves()?;
    // An older version does not know what a newer one added, so the newer one goes out completely first.
    if game.installed.as_ref().is_some_and(|i| release::newer(&i.version, &version)) {
        remove(game, job)?;
    }
    set_aside(game, &staging)?;
    fs::write(staging.join(READY), b"")?;
    finish(game, job)
}

/// Unpacks a few files of the installed version next to the game, after checking the whole archive. The caller deletes the folder.
pub fn fetch(game: &Game, archive: &Path, only: &mut HashSet<String>, job: &Job) -> Result<PathBuf> {
    guard(game)?;
    if game.unfinished {
        bail!("The last install was cut off. Finish it first.");
    }
    only.extend([MANIFEST.to_string(), RETAIL.to_string()]);
    let staging = game.root.join(STAGING);
    clear(&staging)?;
    fs::create_dir_all(&staging)?;
    let ready = unpack(archive, &staging, &game.root, Some(only), job).and_then(|hashes| check(&staging, &hashes)).and_then(|()| {
        if manifest(&staging)? != manifest(&game.root)? {
            bail!("This archive is not the build you have installed. Install it as an update instead.");
        }
        Ok(())
    });
    if let Err(e) = ready {
        let _ = clear(&staging);
        return Err(e);
    }
    Ok(staging)
}

/// Moves the checked files into the game. Safe to run again after a crash or a full stop.
pub fn finish(game: &Game, job: &Job) -> Result<()> {
    guard(game)?;
    let staging = game.root.join(STAGING);
    if !staging.join(READY).is_file() {
        bail!("There is no unfinished install.");
    }
    let mut files = list(&staging)?;
    files.retain(|f| f != Path::new(READY));
    // The file list goes first: whatever happens next, "Remove" then knows every new file.
    files.sort_by_key(|f| key(f) != MANIFEST);
    let total = files.len() as u64;
    let mut made: HashSet<PathBuf> = HashSet::new();
    for (i, rel) in files.iter().enumerate() {
        let to = game.root.join(rel);
        if let Some(dir) = to.parent()
            && made.insert(dir.to_path_buf())
        {
            fs::create_dir_all(dir)?;
        }
        replace(&staging.join(rel), &to).with_context(|| format!("{} could not be written. Close programs that use the game folder, then choose \"Finish installing\".", rel.display()))?;
        if i % 50 == 0 || i + 1 == files.len() {
            (job.report)(Stage::Copy, i as u64 + 1, total);
        }
    }
    clear(&staging)?;
    drop_obsolete(&game.root);
    settings::prepare(&game.root)
}

/// A relative path without "..", a drive or a root.
pub fn stays_inside(rel: &Path) -> bool {
    rel.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Files an older release had and this one does not (path|size|SHA-256). The mod does the same at its first start;
/// here it matters when the player removes the mod before that. A file goes only while it is byte for byte the old one.
pub fn drop_obsolete(root: &Path) {
    let listed = fs::read_to_string(root.join("Underwater/Data/obsolete_files.txt")).unwrap_or_default();
    for l in listed.lines() {
        let mut part = l.split('|');
        let (Some(rel), Some(size), Some(sum)) = (part.next(), part.next(), part.next()) else { continue };
        if !stays_inside(Path::new(rel)) {
            continue;
        }
        let p = root.join(rel);
        if fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len().to_string() == size) && release::file_sha256(&p).is_ok_and(|h| h.eq_ignore_ascii_case(sum.trim())) {
            let _ = fs::remove_file(&p);
        }
    }
}

pub fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if tries == 12 => return Err(e),
            Err(_) => {
                tries += 1;
                if let Ok(m) = fs::metadata(to) {
                    let mut p = m.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    p.set_readonly(false);
                    let _ = fs::set_permissions(to, p);
                }
                std::thread::sleep(std::time::Duration::from_millis(150)); // a virus scanner looking at the file
            }
        }
    }
}

fn key(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// The path of an archive entry inside the game folder, or None for the archive's own top folder.
fn inside(name: &str) -> Result<Option<PathBuf>> {
    let p = PathBuf::from(name.replace('\\', "/"));
    if !stays_inside(&p) || name.contains(':') {
        bail!("The archive has a file with an unsafe path: {name}");
    }
    let rest: PathBuf = p.components().skip(1).collect();
    Ok((!rest.as_os_str().is_empty()).then_some(rest))
}

/// `only`: the files to write. All of them are read and hashed either way.
fn unpack(archive: &Path, staging: &Path, root: &Path, only: Option<&HashSet<String>>, job: &Job) -> Result<HashMap<String, String>> {
    let mut reader = ArchiveReader::open(archive, Password::empty()).map_err(|_| anyhow::anyhow!("This file is not a complete release archive of the mod."))?;
    let entries = &reader.archive().files;
    let has = |tail: &str| entries.iter().any(|e| inside(e.name()).ok().flatten().is_some_and(|p| key(&p) == tail));
    if !has(MANIFEST) {
        bail!("This file is not a complete release archive of the mod.");
    }
    let wanted = |rel: &Path| only.is_none_or(|o| o.contains(&key(rel)));
    let total: u64 = entries.iter().map(|e| e.size()).sum();
    let written: u64 = entries.iter().filter(|e| inside(e.name()).ok().flatten().is_some_and(|p| wanted(&p))).map(|e| e.size()).sum();
    if let Some(free) = system::free_space(root) {
        let need = written + 200_000_000;
        if free < need {
            bail!("Not enough space on the game's drive: {:.1} GB needed, {:.1} GB free.", need as f64 / 1e9, free as f64 / 1e9);
        }
    }
    // One thread unpacks, a few write: thousands of small files would otherwise wait for the disk and the virus scanner one by one.
    let hashes = Mutex::new(HashMap::new());
    let failed: Mutex<Option<anyhow::Error>> = Mutex::new(None);
    let (tx, rx) = mpsc::sync_channel::<(PathBuf, Vec<u8>, Option<SystemTime>)>(16);
    let rx = Mutex::new(rx);
    let put = |rel: PathBuf, sum: String| drop(hashes.lock().unwrap().insert(key(&rel), sum));
    let stopped = |e: anyhow::Error| {
        failed.lock().unwrap().get_or_insert(e);
    };
    let result = std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let next = rx.lock().unwrap().recv();
                    let Ok((rel, data, time)) = next else { return };
                    let write = || -> Result<()> {
                        if !wanted(&rel) {
                            return Ok(());
                        }
                        let mut f = File::create(staging.join(&rel))?;
                        f.write_all(&data)?;
                        if let Some(t) = time {
                            let _ = f.set_modified(t);
                        }
                        Ok(())
                    };
                    match write() {
                        Ok(()) => put(rel, hex(&Sha256::digest(&data))),
                        Err(e) => stopped(e),
                    }
                }
            });
        }
        let (mut done, mut buf, mut made) = (0, vec![0; 1 << 18], HashSet::new());
        let result = reader.for_each_entries(|entry, data| {
            let mut one = || -> Result<()> {
                job.check()?;
                let Some(rel) = inside(entry.name())? else { return Ok(()) };
                let to = staging.join(&rel);
                if entry.is_directory() {
                    if only.is_none() {
                        fs::create_dir_all(&to)?;
                    }
                    return Ok(());
                }
                let dir = to.parent().unwrap().to_path_buf();
                if wanted(&rel) && !made.contains(&dir) {
                    fs::create_dir_all(&dir)?;
                    made.insert(dir);
                }
                let time = entry.has_last_modified_date.then(|| SystemTime::from(entry.last_modified_date()));
                if entry.size() <= 16 << 20 {
                    let mut all = Vec::with_capacity(entry.size() as usize);
                    data.read_to_end(&mut all).context(DAMAGED)?;
                    done += all.len() as u64;
                    let _ = tx.send((rel, all, time));
                } else {
                    // a big file goes to the disk piece by piece, or only through the checksum when it is not wanted
                    let (mut f, mut h) = (if wanted(&rel) { Some(File::create(&to)?) } else { None }, Sha256::new());
                    loop {
                        let n = data.read(&mut buf).context(DAMAGED)?;
                        if n == 0 {
                            break;
                        }
                        h.update(&buf[..n]);
                        if let Some(f) = &mut f {
                            f.write_all(&buf[..n])?;
                        }
                        done += n as u64;
                        job.check()?;
                    }
                    if let (Some(f), Some(t)) = (&f, time) {
                        let _ = f.set_modified(t);
                    }
                    put(rel, hex(&h.finalize()));
                }
                (job.report)(Stage::Unpack, done, total);
                Ok(())
            };
            let r = one();
            let bad = r.is_err();
            if let Err(e) = r {
                stopped(e);
            }
            if bad || failed.lock().unwrap().is_some() { Err(std::io::Error::other("stopped").into()) } else { Ok(true) }
        });
        drop(tx);
        result
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }
    result.context(DAMAGED)?;
    Ok(hashes.into_inner().unwrap())
}

/// hash|path lines. Paths use / and lower case here.
fn manifest(dir: &Path) -> Result<HashMap<String, String>> {
    let s = fs::read_to_string(dir.join(MANIFEST))?;
    Ok(s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('|')).map(|(h, p)| (key(Path::new(p)), h.to_lowercase())).collect())
}

fn check(staging: &Path, got: &HashMap<String, String>) -> Result<()> {
    let want = manifest(staging)?;
    // Files the mod rebuilds from the player's own game at the first start are listed but not shipped.
    let rebuilt: HashSet<String> = fs::read_to_string(staging.join(RETAIL)).unwrap_or_default().lines().filter_map(|l| l.split('|').next()).map(|p| key(Path::new(p))).collect();
    for (p, h) in got {
        if p != MANIFEST && want.get(p) != Some(h) {
            bail!("The archive is damaged or was changed: {p}");
        }
    }
    if let Some(p) = want.keys().find(|p| !got.contains_key(*p) && !rebuilt.contains(*p)) {
        bail!("The archive is incomplete: {p} is missing.");
    }
    Ok(())
}

/// Files of another mod (or the player) that the install would overwrite are kept in a folder and come back on removal.
fn set_aside(game: &Game, staging: &Path) -> Result<()> {
    let ours = manifest(&game.root).unwrap_or_default();
    let new = manifest(staging)?;
    for rel in list(staging)? {
        let (at, k) = (game.root.join(&rel), key(&rel));
        if !at.is_file() || ours.contains_key(&k) || k == MANIFEST || k == STAMP.to_lowercase() {
            continue;
        }
        if new.get(&k).is_some_and(|h| release::file_sha256(&at).is_ok_and(|x| x == *h)) {
            continue;
        }
        let keep = game.root.join(BACKUP).join(&rel);
        if !keep.exists() {
            fs::create_dir_all(keep.parent().unwrap())?;
            fs::copy(&at, &keep)?;
        }
    }
    Ok(())
}

/// Takes the mod out with the uninstall script that came with the installed version: it knows best what that version made.
/// Returns what the script said about files it left alone.
pub fn remove(game: &Game, job: &Job) -> Result<Vec<String>> {
    guard(game)?;
    (job.report)(Stage::Remove, 0, 1);
    if game.unfinished {
        finish(game, job)?;
        (job.report)(Stage::Remove, 0, 1);
    }
    let script = game.root.join("Underwater").join("uninstall.ps1");
    if !script.is_file() {
        bail!("Underwater\\uninstall.ps1 is missing, so the app cannot tell which files belong to the mod. Install the mod again, then remove it.");
    }
    backup_saves()?;
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let out = std::process::Command::new(Path::new(&windows).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .current_dir(&windows) // not the game folder: it may have to delete folders there
        .creation_flags(0x0800_0000) // no console window
        .output()
        .context("Windows PowerShell could not be started.")?;
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).into_owned();
        system::log(&format!("uninstall failed: {said}\n{why}"));
        bail!("The mod could not be removed completely. {}", said.lines().last().unwrap_or("").trim());
    }
    let _ = fs::remove_file(game.root.join("Uninstall Aquadimension Neptunia.bat"));
    let backup = game.root.join(BACKUP);
    if backup.is_dir() {
        for rel in list(&backup)? {
            let to = game.root.join(&rel);
            if !to.exists() {
                fs::create_dir_all(to.parent().unwrap())?;
                fs::rename(backup.join(&rel), &to)?;
            }
        }
        if list(&backup)?.is_empty() {
            clear(&backup)?;
        }
    }
    (job.report)(Stage::Remove, 1, 1);
    Ok(said.lines().filter(|l| l.starts_with("  ")).map(|l| l.trim().to_string()).collect())
}

/// A copy of the save folder before every change. Copies are never deleted.
pub fn backup_saves() -> Result<()> {
    let Some(saves) = game::saves_dir().filter(|d| d.is_dir()) else { return Ok(()) };
    let all = system::data_dir().join("Save backups");
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let to = all.join(stamp(secs));
    fs::create_dir_all(&to)?;
    for f in fs::read_dir(&saves)?.flatten().filter(|f| f.path().is_file()) {
        fs::copy(f.path(), to.join(f.file_name())).context("Your saves could not be copied to a safe place, so nothing was changed.")?;
    }
    if let Some(id) = profiles::label() {
        fs::write(to.join(profiles::LABEL), id)?;
    }
    Ok(())
}

/// The time now as a file name part.
pub fn now() -> String {
    stamp(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// 2026-12-25 19-04-05 (UTC), from days since 1970.
fn stamp(secs: u64) -> String {
    let (d, s) = ((secs / 86400) as i64 + 719_468, secs % 86400);
    let era = d / 146_097;
    let doe = d - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}-{:02}-{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Files below a folder, as paths relative to it. Links are not followed.
fn list(dir: &Path) -> Result<Vec<PathBuf>> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let t = e.file_type()?;
            if t.is_dir() {
                walk(base, &e.path(), out)?;
            } else if t.is_file() {
                out.push(e.path().strip_prefix(base)?.to_path_buf());
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

/// Deletes one of the app's own two folders.
pub fn clear(dir: &Path) -> Result<()> {
    let name = dir.file_name().unwrap_or_default();
    assert!(name == STAGING || name == BACKUP);
    if dir.exists() {
        fs::remove_dir_all(dir).with_context(|| format!("{} could not be deleted.", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_paths_stay_inside() {
        assert_eq!(inside("Aquadimension Neptunia/Underwater/a.txt").unwrap(), Some(PathBuf::from("Underwater/a.txt")));
        assert_eq!(inside("Aquadimension Neptunia").unwrap(), None);
        for bad in ["A/../../x", "/etc/x", "C:/x/y", "A/b:stream"] {
            assert!(inside(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn dates() {
        assert_eq!(stamp(0), "1970-01-01 00-00-00");
        assert_eq!(stamp(1_798_225_445), "2026-12-25 19-04-05");
    }
}
