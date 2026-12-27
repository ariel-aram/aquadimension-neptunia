//! Finds the game and says what state its folder is in.
use crate::system;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

pub const EXE: &str = "NeptuniaReBirth1.exe";
/// The GOG game program the mod is built for, hashed without the "4 GB" flag that the mod itself may set.
const GOG_EXE: &str = "f0f7c58ccb854429a6b21b3469d36df0e760ed2e17339fd005ecc0bf4438c05a";
const GOG_ID: &str = "1445338941";
const STEAM_ID: &str = "282900";
pub const STAGING: &str = ".aquadimension-new";
/// Present in the staging folder once everything in it is checked and files start to move.
pub const READY: &str = ".ready";
pub const BACKUP: &str = "Files replaced by Aquadimension Neptunia";
pub const STAMP: &str = "Underwater/app_install.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub version: String,
    /// SHA-256 of the archive it came from. Empty when the mod was copied in by hand.
    pub archive: String,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub root: PathBuf,
    /// The game program is the one the mod is made for.
    pub supported: bool,
    /// Swimsuit packs that are not there (10, 11, 12).
    pub missing_dlc: Vec<u32>,
    pub installed: Option<Installed>,
    /// An install stopped after files began to move. It can be finished without a download.
    pub unfinished: bool,
    /// The folder the mod is developed in. Installing there would destroy work.
    pub workshop: bool,
    pub writable: bool,
}

pub fn inspect(root: &Path) -> Option<Game> {
    let exe = root.join(EXE);
    if !exe.is_file() {
        return None;
    }
    Some(Game {
        supported: exe_hash(&exe).is_some_and(|h| h == GOG_EXE),
        missing_dlc: (10..=12).filter(|n| !has_dlc(root, *n)).collect(),
        installed: installed(root),
        unfinished: root.join(STAGING).join(READY).is_file(),
        workshop: root.join("package_mod.py").is_file() || root.join("tools_reshade").is_dir(),
        writable: writable(root),
        root: root.to_path_buf(),
    })
}

fn exe_hash(exe: &Path) -> Option<String> {
    let mut b = std::fs::read(exe).ok()?;
    let pe = u32::from_le_bytes(b.get(0x3c..0x40)?.try_into().ok()?) as usize;
    *b.get_mut(pe + 22)? &= !0x20; // IMAGE_FILE_LARGE_ADDRESS_AWARE
    Some(hex(&Sha256::digest(&b)))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn has_dlc(root: &Path, n: u32) -> bool {
    let dir = root.join("DLC").join(format!("NRB1DLC{n:09}"));
    std::fs::read_dir(dir).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pac") || x.eq_ignore_ascii_case("cpk")))))
}

fn installed(root: &Path) -> Option<Installed> {
    if !root.join("Underwater").is_dir() || !root.join("UnderwaterBridge.addon32").is_file() {
        return None;
    }
    if let Ok(s) = std::fs::read_to_string(root.join(STAMP)) {
        let mut l = s.lines();
        if let Some(version) = l.next() {
            return Some(Installed { version: version.into(), archive: l.next().unwrap_or("").into() });
        }
    }
    Some(Installed { version: readme_version(root).or_else(|| fixes_version(root)).unwrap_or_else(|| "1.0.0".into()), archive: String::new() })
}

/// "; Aquadimension Neptunia 1.1.0 - ..." on top of Fixes.ini, for the development folder, which has no read-me.
fn fixes_version(root: &Path) -> Option<String> {
    let b = std::fs::read(root.join("Underwater/Fixes.ini")).ok()?;
    let s = String::from_utf8_lossy(&b);
    let v = s.lines().next()?.split("Aquadimension Neptunia ").nth(1)?.split_whitespace().next()?;
    v.starts_with(|c: char| c.is_ascii_digit()).then(|| v.to_string())
}

/// "Version 1.1.0" in the read-me. The first release has no such line.
pub fn readme_version(dir: &Path) -> Option<String> {
    let s = std::fs::read(dir.join("README_Aquadimension_Neptunia.txt")).ok()?;
    let s = String::from_utf8_lossy(&s).into_owned();
    s.lines().take(5).find_map(|l| l.strip_prefix("Version ")).and_then(|v| v.split_whitespace().next()).map(str::to_string)
}

fn writable(root: &Path) -> bool {
    let probe = root.join(".aquadimension-probe");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Every place the game is likely to be, best guess first.
pub fn find() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        let same = |q: &PathBuf| q.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy());
        if p.join(EXE).is_file() && !found.iter().any(same) {
            found.push(p);
        }
    };
    if let Ok(s) = std::fs::read_to_string(system::data_dir().join("game.txt")) {
        add(PathBuf::from(s.trim()));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        add(dir);
    }
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(k) = hklm.open_subkey_with_flags(format!("SOFTWARE\\GOG.com\\Games\\{GOG_ID}"), KEY_READ | KEY_WOW64_32KEY)
        && let Ok(p) = k.get_value::<String, _>("path")
    {
        add(PathBuf::from(p));
    }
    for lib in steam_libraries() {
        let apps = lib.join("steamapps");
        if let Some(name) = std::fs::read_to_string(apps.join(format!("appmanifest_{STEAM_ID}.acf"))).ok().and_then(|s| vdf_values(&s, "installdir").pop()) {
            add(apps.join("common").join(name));
        }
        add(apps.join("common/Hyperdimension Neptunia Re;Birth1"));
    }
    for drive in ["C:", "D:", "E:", "F:"] {
        for dir in ["GOG Games", "Program Files/GOG Galaxy/Games", "Program Files (x86)/GOG Galaxy/Games", "Games"] {
            add(PathBuf::from(format!("{drive}\\{}\\Hyperdimension Neptunia ReBirth1", dir.replace('/', "\\"))));
        }
    }
    found
}

fn steam_libraries() -> Vec<PathBuf> {
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") else { return vec![] };
    let Ok(steam) = k.get_value::<String, _>("SteamPath") else { return vec![] };
    let steam = PathBuf::from(steam.replace('/', "\\"));
    let mut libs = vec![steam.clone()];
    if let Ok(s) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
        libs.extend(vdf_values(&s, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
    }
    libs
}

fn vdf_values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            (q.nth(1)? == key).then(|| q.nth(1).map(str::to_string))?
        })
        .collect()
}

pub fn remember(root: &Path) {
    let _ = std::fs::create_dir_all(system::data_dir());
    let _ = std::fs::write(system::data_dir().join("game.txt"), root.to_string_lossy().as_bytes());
}

pub fn saves_dir() -> Option<PathBuf> {
    Some(dirs::document_dir()?.join("My Games/Idea Factory International, Inc/Hyperdimension Neptunia Re;Birth1"))
}

impl Game {
    /// The save slots and whether each can be loaded.
    pub fn saves_checked(&self) -> Vec<(String, bool)> {
        saves_dir().map(|d| crate::saves::check(&d)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_steam_files() {
        let s = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Steam Library\"\n\t\t\"label\"\t\t\"\"\n";
        assert_eq!(vdf_values(s, "path"), ["D:\\\\Steam Library"]);
        assert_eq!(vdf_values("\t\"installdir\"\t\t\"Neptunia\"", "installdir"), ["Neptunia"]);
    }
}
