//! Checks the game's save slots and brings them back from the copies the app made.
//!
//! A slot is two files: dataNNNN.sav and dataNNNN.savslot. The game keeps the MD5 of the first at 0x18 of the second, and
//! shows the slot as NONE when they do not fit.
use crate::{install, profiles, story, system};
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
            profiles::is_slot(&name).then(|| stem.to_string())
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

/// One slot as the Saves page shows it.
#[derive(Clone, Debug)]
pub struct Slot {
    pub name: String,
    pub good: bool,
    /// The game's own line for it, such as "Chapter 1: The Key Fragment".
    pub chapter: String,
    /// Who leads, and the hours played, as the game writes them.
    pub about: String,
    pub of_the_mod: bool,
    pub events: story::Events,
}

fn words(b: &[u8]) -> String {
    String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).trim().to_string()
}

pub fn slots(dir: &Path) -> Vec<Slot> {
    check(dir)
        .into_iter()
        .map(|(name, good)| {
            let (sav, head) = (fs::read(dir.join(format!("{name}.sav"))).unwrap_or_default(), fs::read(dir.join(format!("{name}.savslot"))).unwrap_or_default());
            let events = story::Events::of_save(&sav).unwrap_or_default();
            // the lines are: Save Data 33, Neptune (Lv. 5), World, Play Time 0:59:34. The first is the slot again.
            let lines = words(head.get(0xec..).unwrap_or_default());
            let about = lines.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
            Slot { name, good, chapter: words(head.get(0x6c..0xec).unwrap_or_default()), about, of_the_mod: events.of_the_mod(), events }
        })
        .collect()
}

impl Slot {
    /// The chapter of the mod's story, when the game's own line stays behind it. New Game+ keeps the earlier story, so not there.
    pub fn story_chapter(&self) -> Option<u32> {
        let shown: u32 = self.chapter.strip_prefix("Chapter ")?.split(':').next()?.parse().ok()?;
        let story = self.events.chapter();
        (self.of_the_mod && !self.about.contains("Cycle ") && story > shown).then_some(story)
    }
}

/// The highest slot the app uses for a save from elsewhere.
const LAST: u32 = 99;

/// Takes a save from any folder into the game's. It keeps its number when that is free. Returns the slot it went to.
pub fn import(file: &Path, saves: &Path) -> Result<String> {
    let (from, stem) = (file.parent().context("no folder")?, file.file_stem().context("no name")?.to_string_lossy().into_owned());
    ensure!(from.join(format!("{stem}.savslot")).is_file(), "A save is two files. {stem}.savslot must be in the same folder as {stem}.sav.");
    ensure!(good(from, &stem), "This save is damaged: its two files do not belong together.");
    let free = |s: &str| ["sav", "savslot"].iter().all(|e| !saves.join(format!("{s}.{e}")).exists());
    let own = profiles::is_slot(&format!("{stem}.sav")) && stem.strip_prefix("data").is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n <= LAST));
    let slot = if own && free(&stem) { stem.clone() } else { (0..=LAST).map(|n| format!("data{n:04}")).find(|s| free(s)).context("All save slots are taken.")? };
    fs::create_dir_all(saves)?;
    // the .savslot goes last: without it the game does not list the slot
    for ext in ["sav", "savslot"] {
        fs::copy(from.join(format!("{stem}.{ext}")), saves.join(format!("{slot}.{ext}"))).context("The save could not be copied.")?;
    }
    Ok(slot)
}

/// Copies one slot into a folder of its own inside `to`.
pub fn export(slot: &Slot, saves: &Path, to: &Path) -> Result<PathBuf> {
    let chapter: String = slot.chapter.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    let name = format!("Neptunia {} {chapter}", title(&slot.name));
    let mut dir = to.join(name.trim());
    if dir.exists() {
        dir = to.join(format!("{} {}", name.trim(), install::now()));
    }
    fs::create_dir_all(&dir)?;
    for ext in ["sav", "savslot"] {
        let f = format!("{}.{ext}", slot.name);
        fs::copy(saves.join(&f), dir.join(&f)).context("The save could not be copied.")?;
    }
    Ok(dir)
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

/// Brings back every good slot of a copy into the library in use. Slots the copy does not have stay. Today's saves are copied
/// away first. Returns how many came back, and which were left out because they were moved to another library.
pub fn restore(copy: &Path, saves: &Path, active: usize) -> Result<(usize, Vec<String>)> {
    if let Some(why) = profiles::copied(copy).refused(active) {
        anyhow::bail!(why);
    }
    let slots: Vec<String> = check(copy).into_iter().filter(|s| s.1).map(|s| s.0).collect();
    ensure!(!slots.is_empty(), "That copy has no save that can be loaded.");
    install::backup_saves()?;
    let (mut back, mut left) = (0, vec![]);
    for slot in &slots {
        match profiles::elsewhere(copy, slot, active) {
            Some(i) => left.push(format!("{} is in {}", title(slot), profiles::LIBRARIES[i].name)),
            None => {
                put(copy, saves, slot)?;
                back += 1;
            }
        }
    }
    Ok((back, left))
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
        // a save from elsewhere keeps its number, or takes the next free one
        let other = dir.join("other");
        assert_eq!(import(&dir.join("data0001.sav"), &other).unwrap(), "data0001");
        assert_eq!(import(&dir.join("data0001.sav"), &other).unwrap(), "data0000");
        let out = export(&slots(&other)[1], &other, &dir).unwrap();
        assert!(good(&out, "data0001"));
        fs::remove_file(out.join("data0001.savslot")).unwrap();
        assert!(import(&out.join("data0001.sav"), &other).is_err());
        // the game's line stays at Chapter 5 while the mod's story goes on
        let mut late = slots(&other)[0].clone();
        (late.chapter, late.of_the_mod, late.events) = ("Chapter 5: Lastation".into(), true, story::Events::default());
        late.events.set(693);
        assert_eq!(late.story_chapter(), Some(7));
        late.about = "Cycle 2".into();
        assert_eq!(late.story_chapter(), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
