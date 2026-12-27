//! Checks the game's save slots and brings them back from the copies the app made.
//!
//! A slot is two files: dataNNNN.sav and dataNNNN.savslot. The game keeps the MD5 of the first at 0x18 of the second, and
//! shows the slot as NONE when they do not fit.
use crate::{install, system};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::path::{Path, PathBuf};
use windows::Win32::Security::Cryptography::{BCRYPT_MD5_ALG_HANDLE, BCryptHash};

fn md5(data: &[u8]) -> Option<[u8; 16]> {
    let mut out = [0; 16];
    unsafe { BCryptHash(BCRYPT_MD5_ALG_HANDLE, None, data, &mut out).ok().ok()? };
    Some(out)
}

/// The names of the slots in a folder, such as data0046, and whether each one can be loaded.
pub fn check(dir: &Path) -> Vec<(String, bool)> {
    let mut slots: Vec<(String, bool)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".savslot").or_else(|| name.strip_suffix(".sav"))?;
            stem.starts_with("data").then(|| stem.to_string())
        })
        .map(|stem| {
            let good = good(dir, &stem);
            (stem, good)
        })
        .collect();
    slots.sort();
    slots.dedup();
    slots
}

fn good(dir: &Path, slot: &str) -> bool {
    let (Ok(sav), Ok(head)) = (fs::read(dir.join(format!("{slot}.sav"))), fs::read(dir.join(format!("{slot}.savslot")))) else { return false };
    !sav.is_empty() && head.len() >= 0x28 && md5(&sav).is_some_and(|h| h[..] == head[0x18..0x28])
}

/// "File 47" as the game counts, for data0046.
pub fn title(slot: &str) -> String {
    slot.trim_start_matches("data").parse::<u32>().map_or_else(|_| slot.to_string(), |n| format!("File {}", n + 1))
}

/// The app's copies of the save folder, newest first.
pub fn copies() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(system::data_dir().join("Save backups")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect();
    all.sort();
    all.reverse();
    all
}

/// Puts one slot back, both files. Each file is written whole beside the old one first.
fn put(from: &Path, to: &Path, slot: &str) -> Result<()> {
    for ext in ["sav", "savslot"] {
        let name = format!("{slot}.{ext}");
        let new = to.join(format!("{name}.new"));
        fs::copy(from.join(&name), &new).context("A save could not be copied back.")?;
        fs::rename(&new, to.join(&name)).context("A save could not be put back.")?;
    }
    Ok(())
}

/// Brings back every good slot of a copy. Slots the copy does not have stay. Today's saves are copied away first.
pub fn restore(copy: &Path, saves: &Path) -> Result<usize> {
    let slots: Vec<String> = check(copy).into_iter().filter(|s| s.1).map(|s| s.0).collect();
    ensure!(!slots.is_empty(), "That copy has no save that can be loaded.");
    install::backup_saves()?;
    for slot in &slots {
        put(copy, saves, slot)?;
    }
    Ok(slots.len())
}

/// Replaces each damaged slot with its newest good copy. Returns how many came back and which have none.
pub fn repair(saves: &Path, copies: &[PathBuf]) -> Result<(usize, Vec<String>)> {
    let damaged: Vec<String> = check(saves).into_iter().filter(|s| !s.1).map(|s| s.0).collect();
    if damaged.is_empty() {
        return Ok((0, vec![]));
    }
    install::backup_saves()?;
    let (mut back, mut lost) = (0, vec![]);
    for slot in damaged {
        match copies.iter().find(|c| good(c, &slot)) {
            Some(c) => {
                put(c, saves, &slot)?;
                back += 1;
            }
            None => lost.push(title(&slot)),
        }
    }
    Ok((back, lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_damaged_slot() {
        let dir = std::env::temp_dir().join(format!("aqua-saves-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut head = vec![0; 0x40];
        head[0x18..0x28].copy_from_slice(&md5(b"save").unwrap());
        for (slot, data) in [("data0000", &b"save"[..]), ("data0001", b"sav")] {
            fs::write(dir.join(format!("{slot}.sav")), data).unwrap();
            fs::write(dir.join(format!("{slot}.savslot")), &head).unwrap();
        }
        assert_eq!(check(&dir), vec![("data0000".into(), true), ("data0001".into(), false)]);
        assert_eq!(title("data0046"), "File 47");
        // putting the good slot back mends the damaged one
        let copy = dir.join("copy");
        fs::create_dir_all(&copy).unwrap();
        fs::write(copy.join("data0001.sav"), b"save").unwrap();
        fs::write(copy.join("data0001.savslot"), &head).unwrap();
        put(&copy, &dir, "data0001").unwrap();
        assert!(check(&dir).iter().all(|s| s.1));
        fs::remove_dir_all(dir).unwrap();
    }
}
