//! Separate save libraries. The game knows one save folder; the library in use lies there and the others wait in the app's own
//! folder. Changing the library stores the slots that are in the game's folder and puts the other ones in their place.
//! The game's settings file in the same folder is shared and never moved.
use crate::{game, install, saves, story, system};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Library {
    /// The name of its folder.
    id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}
pub static LIBRARIES: [Library; 3] = [
    Library { id: "original", name: "Original game", about: "For playing Re;Birth1 without the mod." },
    Library { id: "aquadimension", name: "Aquadimension", about: "For the mod's story." },
    Library { id: "testing", name: "Testing", about: "For trying things out. Nothing here counts." },
];
pub const ORIGINAL: usize = 0;
pub const MOD: usize = 1;

fn base() -> PathBuf {
    system::data_dir().join("Save libraries")
}

pub fn is_slot(name: &str) -> bool {
    name.strip_suffix(".savslot").or_else(|| name.strip_suffix(".sav")).is_some_and(|s| s.strip_prefix("data").is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())))
}

fn files(dir: &Path) -> Result<Vec<String>> {
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    let mut all = vec![];
    for f in fs::read_dir(dir)? {
        if let Ok(name) = f?.file_name().into_string()
            && is_slot(&name)
        {
            all.push(name);
        }
    }
    Ok(all)
}

/// Copies the slot files and reads each one back.
fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for name in files(from)? {
        let data = fs::read(from.join(&name)).with_context(|| format!("{name} could not be read."))?;
        let new = to.join(format!("{name}.new"));
        fs::write(&new, &data)?;
        ensure!(fs::read(&new)? == data, "{name} was not written correctly.");
        fs::rename(&new, to.join(&name))?;
    }
    Ok(())
}

fn chosen(base: &Path) -> Option<usize> {
    let id = fs::read_to_string(base.join("active.txt")).ok()?;
    LIBRARIES.iter().position(|l| l.id == id.trim())
}

/// The library in the game's folder. Before the first change it is told from the saves themselves.
pub fn active(installed: bool) -> usize {
    chosen(&base()).unwrap_or_else(|| {
        let of_mod = game::saves_dir().is_some_and(|d| saves::slots(&d).iter().any(|s| s.of_the_mod));
        if installed || of_mod { MOD } else { ORIGINAL }
    })
}

/// The file in a copy that says which library it is of.
pub const LABEL: &str = "library.txt";

/// The library in the game's folder, for a copy made now. None when that was never written down or a change was cut off.
pub fn label() -> Option<&'static str> {
    let base = base();
    (!base.join("changing.txt").exists()).then(|| chosen(&base).map(|i| LIBRARIES[i].id)).flatten()
}

/// What a copy of the saves holds. Copies of earlier versions of this app do not say which library they are of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Copied {
    pub library: Option<usize>,
    pub of_the_mod: bool,
}

pub fn copied(copy: &Path) -> Copied {
    let library = fs::read_to_string(copy.join(LABEL)).ok().and_then(|id| LIBRARIES.iter().position(|l| l.id == id.trim()));
    // the story marks lie in the first 4 KB of a save, so a whole copy is not read
    let of_the_mod = files(copy).unwrap_or_default().iter().filter(|n| n.ends_with(".sav")).any(|n| {
        let mut head = vec![];
        fs::File::open(copy.join(n)).is_ok_and(|f| f.take(4096).read_to_end(&mut head).is_ok()) && story::Events::of_save(&head).is_some_and(|e| e.of_the_mod())
    });
    Copied { library, of_the_mod }
}

impl Copied {
    /// Why this copy must not go into the library in use.
    pub fn refused(self, active: usize) -> Option<String> {
        match self.library {
            Some(i) if i != active => Some(format!("This copy is of {}. Change to that library first.", LIBRARIES[i].name)),
            None if active == ORIGINAL && self.of_the_mod => Some("This copy holds saves of the mod. Change to their library first.".into()),
            _ => None,
        }
    }
}

fn elsewhere_in(base: &Path, data: &[u8], slot: &str, active: usize) -> Option<usize> {
    let name = format!("{slot}.sav");
    (0..LIBRARIES.len()).filter(|i| *i != active).find(|i| fs::read(base.join(LIBRARIES[*i].id).join(&name)).is_ok_and(|d| d == data))
}

/// The waiting library that already holds this very save.
pub fn elsewhere(copy: &Path, slot: &str, active: usize) -> Option<usize> {
    elsewhere_in(&base(), &fs::read(copy.join(format!("{slot}.sav"))).ok()?, slot, active)
}

fn write(path: &Path, text: &str) -> Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    Ok(fs::rename(new, path)?)
}

fn change(base: &Path, saves: &Path, from: usize, to: usize) -> Result<()> {
    fs::create_dir_all(base)?;
    let (dir, new, old) = (base.join(LIBRARIES[from].id), base.join("storing.new"), base.join("storing.old"));
    for d in [&new, &old] {
        if d.exists() {
            fs::remove_dir_all(d)?;
        }
    }
    copy(saves, &new).context("Your saves could not be stored, so nothing was changed.")?;
    if dir.exists() {
        fs::rename(&dir, &old)?;
    }
    fs::rename(&new, &dir)?;
    let _ = fs::remove_dir_all(&old);
    // from here on the slots are safe in the library, and a change that is cut off can be finished
    write(&base.join("changing.txt"), LIBRARIES[to].id)?;
    finish(base, saves, to)
}

fn finish(base: &Path, saves: &Path, to: usize) -> Result<()> {
    fs::create_dir_all(saves)?;
    for name in files(saves)? {
        fs::remove_file(saves.join(name)).context("A save could not be moved. Close programs that use the save folder and open this app again.")?;
    }
    copy(&base.join(LIBRARIES[to].id), saves)?;
    write(&base.join("active.txt"), LIBRARIES[to].id)?;
    let _ = fs::remove_file(base.join("changing.txt"));
    Ok(())
}

/// Puts another library in the game's folder.
pub fn switch(from: usize, to: usize) -> Result<()> {
    let saves = game::saves_dir().context("The save folder was not found.")?;
    recover()?;
    if from == to {
        return Ok(());
    }
    // written down first, so that the copy says which library it is of
    fs::create_dir_all(base())?;
    write(&base().join("active.txt"), LIBRARIES[from].id)?;
    install::backup_saves()?;
    change(&base(), &saves, from, to)
}

/// Finishes a change that was cut off. True when there was one.
pub fn recover() -> Result<bool> {
    let base = base();
    let Ok(id) = fs::read_to_string(base.join("changing.txt")) else { return Ok(false) };
    let to = LIBRARIES.iter().position(|l| l.id == id.trim()).context("The note about the save libraries is damaged.")?;
    let saves = game::saves_dir().context("The save folder was not found.")?;
    install::backup_saves()?;
    finish(&base, &saves, to)?;
    Ok(true)
}

fn send_in(base: &Path, saves: &Path, slot: &str, to: usize) -> Result<()> {
    let dir = base.join(LIBRARIES[to].id);
    let names = [format!("{slot}.sav"), format!("{slot}.savslot")];
    ensure!(names.iter().all(|n| !dir.join(n).exists()), "{} already has a {}.", LIBRARIES[to].name, saves::title(slot));
    fs::create_dir_all(&dir)?;
    for n in &names {
        let data = fs::read(saves.join(n))?;
        fs::write(dir.join(n), &data)?;
        ensure!(fs::read(dir.join(n))? == data, "{n} was not written correctly.");
    }
    for n in &names {
        fs::remove_file(saves.join(n))?;
    }
    Ok(())
}

/// Moves one slot from the game's folder into a library that waits.
pub fn send(slot: &str, from: usize, to: usize) -> Result<()> {
    let saves = game::saves_dir().context("The save folder was not found.")?;
    recover()?;
    ensure!(from != to, "The save is already there.");
    // from now on the library in use is written down, not guessed from the slots
    fs::create_dir_all(base())?;
    write(&base().join("active.txt"), LIBRARIES[from].id)?;
    install::backup_saves()?;
    send_in(&base(), &saves, slot, to)
}

/// How many slots each library has. The one in use is counted in the game's folder.
pub fn counts(active: usize) -> [usize; 3] {
    let count = |d: &Path| files(d).map_or(0, |f| f.iter().filter(|n| n.ends_with(".sav")).count());
    std::array::from_fn(|i| if i == active { game::saves_dir().map_or(0, |d| count(&d)) } else { count(&base().join(LIBRARIES[i].id)) })
}

/// The story events of every save of the mod, in all libraries but Testing.
pub fn events(active: usize) -> story::Events {
    let mut all = story::Events::default();
    for i in [ORIGINAL, MOD] {
        let dir = if i == active { game::saves_dir() } else { Some(base().join(LIBRARIES[i].id)) };
        for s in dir.iter().flat_map(|d| saves::slots(d)).filter(|s| s.good && s.of_the_mod) {
            all.add(&s.events);
        }
    }
    all
}

/// Why this library and this game do not go together.
pub fn warning(active: usize, installed: bool, slots: &[saves::Slot]) -> Option<String> {
    let of_mod = slots.iter().filter(|s| s.of_the_mod).count();
    match (active, installed) {
        (ORIGINAL, true) => Some("The mod is installed, but the saves of the original game are in use. Saving would put the mod's story into them.".into()),
        (MOD, false) => Some("The mod is not installed, but its saves are in use. Their story, party and equipment do not fit the original game.".into()),
        (ORIGINAL, false) if of_mod > 0 => Some(format!("{of_mod} of these saves were made with the mod. They do not fit the original game.")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(d: &Path) -> Vec<String> {
        let mut f = files(d).unwrap();
        f.sort();
        f
    }

    #[test]
    fn libraries_change_places_and_survive_a_cut() {
        let t = std::env::temp_dir().join(format!("aqua-lib-{}", std::process::id()));
        let (base, saves) = (t.join("base"), t.join("saves"));
        fs::create_dir_all(&saves).unwrap();
        for n in ["data0000.sav", "data0000.savslot", "data0001.sav", "data0001.savslot", "Neptune.ini"] {
            fs::write(saves.join(n), n).unwrap();
        }
        change(&base, &saves, MOD, ORIGINAL).unwrap();
        assert_eq!((names(&saves).len(), names(&base.join("aquadimension")).len(), chosen(&base)), (0, 4, Some(ORIGINAL)));
        assert!(saves.join("Neptune.ini").is_file());
        fs::write(saves.join("data0005.sav"), "v").unwrap();
        change(&base, &saves, ORIGINAL, MOD).unwrap();
        assert_eq!(names(&saves).len(), 4);
        assert_eq!(fs::read_to_string(saves.join("data0001.savslot")).unwrap(), "data0001.savslot");
        assert_eq!(names(&base.join("original")), ["data0005.sav"]);
        // cut off after half of the slots were gone
        write(&base.join("changing.txt"), "original").unwrap();
        fs::remove_file(saves.join("data0000.sav")).unwrap();
        finish(&base, &saves, ORIGINAL).unwrap();
        assert_eq!((names(&saves), chosen(&base)), (vec!["data0005.sav".to_string()], Some(ORIGINAL)));
        assert_eq!(names(&base.join("aquadimension")).len(), 4);
        assert!(!base.join("changing.txt").exists());
        // one slot moves, and never over another
        change(&base, &saves, ORIGINAL, MOD).unwrap();
        send_in(&base, &saves, "data0001", 2).unwrap();
        assert_eq!((names(&saves).len(), names(&base.join("testing")).len()), (2, 2));
        fs::write(saves.join("data0001.sav"), "x").unwrap();
        fs::write(saves.join("data0001.savslot"), "x").unwrap();
        assert!(send_in(&base, &saves, "data0001", 2).is_err());
        assert!(saves.join("data0001.sav").is_file());
        fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn a_copy_goes_back_only_where_it_came_from() {
        let t = std::env::temp_dir().join(format!("aqua-copy-{}", std::process::id()));
        fs::create_dir_all(t.join("testing")).unwrap();
        let mut sav = vec![0u8; 0x1000];
        sav[0x918 + 699 / 8] |= 1 << (699 % 8);
        fs::write(t.join("data0001.sav"), &sav).unwrap();
        let old = copied(&t);
        assert_eq!(old, Copied { library: None, of_the_mod: true });
        assert!(old.refused(ORIGINAL).is_some() && old.refused(MOD).is_none());
        fs::write(t.join(LABEL), "original").unwrap();
        assert!(copied(&t).refused(MOD).is_some() && copied(&t).refused(ORIGINAL).is_none());
        fs::write(t.join("testing").join("data0001.sav"), &sav).unwrap();
        assert_eq!(elsewhere_in(&t, &sav, "data0001", MOD), Some(2));
        assert_eq!(elsewhere_in(&t, &sav, "data0001", 2), None);
        assert_eq!(elsewhere_in(&t, b"other", "data0001", MOD), None);
        fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn only_real_slots_are_moved() {
        assert!(is_slot("data0046.sav") && is_slot("data0046.savslot"));
        assert!(!is_slot("Neptune.ini") && !is_slot("data1.sav") && !is_slot("data0001.sav.new"));
    }
}
