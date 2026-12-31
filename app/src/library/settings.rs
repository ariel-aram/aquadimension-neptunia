//! The mod's settings files. Values are changed in place; comments, order and line ends stay as they are.
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const NEP: &str = "nep.ini";
pub const PRESET: &str = "Underwater.ini";
pub const FIXES: &str = "Underwater/Fixes.ini";
pub const BRIDGE: &str = "Underwater/UnderwaterBridge.ini";
const FILES: [&str; 5] = [NEP, "ReShade.ini", PRESET, BRIDGE, FIXES];

/// One place a value lives: file, section, key.
pub type At = (&'static str, &'static str, &'static str);

#[derive(Clone)]
struct Line {
    text: String,
    section: String,
    key: String,
    value: String,
}

/// "key=value" (ini) or "Key: value" (nep.ini). ; # and // start a comment. Same rules as the mod's settings_keep.inl.
fn parse(s: &str) -> Vec<Line> {
    let mut section = String::new();
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(|text| {
            let t = text.trim();
            let (mut key, mut value) = (String::new(), String::new());
            if t.starts_with('[') {
                section = t.to_string();
            } else if !(t.starts_with(';') || t.starts_with('#') || t.starts_with("//"))
                && let Some(i) = t.find('=').or_else(|| t.find(':'))
            {
                key = t[..i].trim().to_string();
                value = t[i + 1..].trim().to_string();
            }
            Line { text: text.to_string(), section: section.clone(), key, value }
        })
        .collect()
}

fn with_value(line: &str, value: &str) -> String {
    let i = line.find('=').or_else(|| line.find(':')).unwrap();
    format!("{}{}{value}", &line[..=i], if line.as_bytes()[i] == b':' { " " } else { "" })
}

fn join(lines: &[Line], like: &str) -> String {
    let nl = if like.contains("\r\n") { "\r\n" } else { "\n" };
    let mut s = if like.starts_with('\u{feff}') { "\u{feff}".to_string() } else { String::new() };
    for l in lines {
        s += &l.text;
        s += nl;
    }
    s
}

/// Writes a whole file beside the old one and puts it in its place. A file in the old Windows encoding keeps it.
pub fn write(path: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = PathBuf::from(format!("{}.new", path.display()));
    let old_encoding = fs::read(path).is_ok_and(|b| std::str::from_utf8(&b).is_err());
    let narrow: Option<Vec<u8>> = if old_encoding { text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect() } else { None };
    fs::write(&tmp, narrow.unwrap_or_else(|| text.as_bytes().to_vec()))?;
    fs::rename(&tmp, path).with_context(|| format!("{} could not be saved.", path.display()))
}

/// A settings file as text. Bytes that are not UTF-8 are kept one to one, and `write` gives them back.
pub fn read(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
}

/// Does what the mod does at its first start, so settings can be changed before the game has ever run:
/// a missing file is made from its default, and a changed default takes over the values the player changed.
pub fn prepare(root: &Path) -> Result<()> {
    let defaults = root.join("Underwater/Defaults");
    if !defaults.is_dir() {
        return Ok(()); // the first release and the development folder have live files only
    }
    for rel in FILES {
        let Some(fresh) = read(&defaults.join(rel)) else { continue };
        let (live_path, applied_path) = (root.join(rel), defaults.join("applied").join(rel));
        let Some(live) = read(&live_path) else {
            write(&live_path, &fresh)?;
            write(&applied_path, &fresh)?;
            continue;
        };
        let applied = read(&applied_path);
        if applied.as_deref() == Some(&fresh) {
            continue;
        }
        let base = applied.or_else(|| closest(&defaults.join("old"), rel, &live));
        write(&live_path, &merge(&fresh, &live, base.as_deref()))?;
        write(&applied_path, &fresh)?;
    }
    Ok(())
}

fn keys(s: &str) -> HashMap<(String, String), String> {
    parse(s).into_iter().filter(|l| !l.key.is_empty()).map(|l| ((l.section, l.key), l.value)).collect()
}

fn closest(old: &Path, rel: &str, live: &str) -> Option<String> {
    let mine = keys(live);
    let mut dirs: Vec<_> = fs::read_dir(old).ok()?.flatten().map(|d| d.path()).collect();
    dirs.sort();
    dirs.iter().filter_map(|d| read(&d.join(rel))).min_by_key(|s| keys(s).iter().filter(|(k, v)| mine.get(*k) != Some(*v)).count())
}

fn merge(fresh: &str, live: &str, base: Option<&str>) -> String {
    let (mut out, mine) = (parse(fresh), parse(live));
    let (have, fresh_keys, base) = (keys(live), keys(fresh), base.map(keys));
    let untouched = |k: &(String, String), v: &str| base.as_ref().is_some_and(|b| b.get(k).is_some_and(|x| x == v));
    for l in out.iter_mut().filter(|l| !l.key.is_empty()) {
        let k = (l.section.clone(), l.key.clone());
        if let Some(v) = have.get(&k).filter(|v| **v != l.value && !untouched(&k, v)) {
            l.text = with_value(&l.text, v);
        }
    }
    for l in mine.into_iter().filter(|l| !l.key.is_empty()) {
        let k = (l.section.clone(), l.key.clone());
        if fresh_keys.contains_key(&k) || untouched(&k, &l.value) {
            continue;
        }
        insert(&mut out, l);
    }
    join(&out, fresh)
}

/// Puts a new key at the end of its section.
fn insert(out: &mut Vec<Line>, l: Line) {
    let mut at = out.iter().rposition(|o| o.section == l.section).map_or(0, |i| i + 1);
    if at == 0 && !l.section.is_empty() {
        out.push(Line { text: l.section.clone(), section: l.section.clone(), key: String::new(), value: String::new() });
        at = out.len();
    }
    while at > 0 && out[at - 1].text.trim().is_empty() {
        at -= 1;
    }
    out.insert(at, l);
}

/// All settings files of one game, read once and written together.
#[derive(Clone, Default)]
pub struct Settings {
    root: PathBuf,
    files: HashMap<&'static str, String>,
    /// What was changed since the last save.
    changed: Vec<(At, String)>,
}

impl Settings {
    pub fn load(root: &Path) -> Self {
        let files = [NEP, PRESET, FIXES, BRIDGE].into_iter().filter_map(|f| Some((f, read(&root.join(f)).or_else(|| read(&root.join("Underwater/Defaults").join(f)))?))).collect();
        Settings { root: root.into(), files, changed: vec![] }
    }
    pub fn get(&self, (file, section, k): At) -> Option<String> {
        parse(self.files.get(file)?).into_iter().find(|l| l.key == k && l.section == section).map(|l| l.value)
    }
    /// Changes a value in memory. Files this version of the mod does not have are left out.
    pub fn set(&mut self, at: At, value: &str) {
        let (file, section, k) = at;
        let Some(text) = self.files.get(file) else { return };
        let mut lines = parse(text);
        match lines.iter_mut().find(|l| l.key == k && l.section == section) {
            Some(l) if l.value == value => return,
            Some(l) => l.text = with_value(&l.text, value),
            None => return, // an older version without this setting
        }
        let text = join(&lines, text);
        self.files.insert(file, text);
        self.changed.retain(|(a, _)| *a != at);
        self.changed.push((at, value.to_string()));
    }
    pub fn save(&mut self) -> Result<()> {
        prepare(&self.root)?;
        // the files may have got new settings just now, or the game wrote to them: only what was changed here goes in
        let mut now = Settings::load(&self.root);
        for (at, v) in &self.changed {
            now.set(*at, v);
        }
        for (f, text) in &now.files {
            if now.changed.iter().any(|(at, _)| at.0 == *f) {
                write(&self.root.join(f), text)?;
            }
        }
        now.changed.clear();
        *self = now;
        Ok(())
    }
    /// Every setting the app shows goes back to what the mod ships.
    pub fn reset(&mut self) {
        let fresh = Settings { files: [NEP, PRESET, FIXES, BRIDGE].into_iter().filter_map(|f| Some((f, read(&self.root.join("Underwater/Defaults").join(f))?))).collect(), ..Default::default() };
        for o in OPTIONS {
            for (at, _) in o.choices.iter().flat_map(|c| c.set) {
                if let Some(v) = fresh.get(*at) {
                    self.set(*at, &v);
                }
            }
        }
    }
    pub fn has_defaults(&self) -> bool {
        self.root.join("Underwater/Defaults").is_dir()
    }
    /// The choice that matches the files, if any.
    pub fn choice(&self, o: &Opt) -> Option<usize> {
        o.choices.iter().position(|c| c.set.iter().all(|(at, v)| self.get(*at).is_some_and(|x| same(&x, v))))
    }
    pub fn choose(&mut self, o: &Opt, i: usize) {
        for (at, v) in o.choices[i].set {
            self.set(*at, v);
        }
    }
    /// The installed version knows this setting.
    pub fn knows(&self, o: &Opt) -> bool {
        o.choices.iter().flat_map(|c| c.set).all(|(at, _)| self.get(*at).is_some())
    }
}

fn same(a: &str, b: &str) -> bool {
    a == b || matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if (x - y).abs() < 1e-6)
}

pub struct Choice {
    pub label: &'static str,
    pub set: &'static [(At, &'static str)],
}
pub struct Opt {
    pub group: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub choices: &'static [Choice],
}

const FX: &str = "[fixes]";
const O2: &str = "[o2]";
macro_rules! opt {
    ($group:expr, $name:expr, $about:expr, $($label:expr => [$(($f:expr, $s:expr, $k:expr) = $v:expr),+]),+) => {
        Opt { group: $group, name: $name, about: $about, choices: &[$(Choice { label: $label, set: &[$((($f, $s, $k), $v)),+] }),+] }
    };
}

const G: &str = "Graphics";
const P: &str = "Play and sound";
const T: &str = "If something goes wrong";

pub static OPTIONS: &[Opt] = &[
    opt!(G, "Frame rate", "Lower is cooler and quieter. This saves more power than any other setting.",
        "60" => [(FIXES, FX, "FrameRate") = "60"], "90" => [(FIXES, FX, "FrameRate") = "90"], "120" => [(FIXES, FX, "FrameRate") = "120"],
        "Same as screen" => [(FIXES, FX, "FrameRate") = "0"]),
    opt!(G, "3D resolution", "Lower is lighter on the graphics card and looks softer.",
        "720p" => [(FIXES, FX, "ScreenResolution") = "0", (NEP, "", "Render width") = "1280", (NEP, "", "Render height") = "720"],
        "1080p" => [(FIXES, FX, "ScreenResolution") = "0", (NEP, "", "Render width") = "1920", (NEP, "", "Render height") = "1080"],
        "Same as screen" => [(FIXES, FX, "ScreenResolution") = "1"]),
    opt!(G, "Shadow detail", "Sharper shadow edges use more graphics memory.",
        "Low" => [(NEP, "", "Shadow resolution") = "1.0"], "Medium" => [(NEP, "", "Shadow resolution") = "2.0"], "High" => [(NEP, "", "Shadow resolution") = "4.0"]),
    opt!(G, "Menu and battle pictures", "Sharp draws them at twice the size.",
        "Original" => [(FIXES, FX, "SharpUI") = "0"], "Sharp" => [(FIXES, FX, "SharpUI") = "1"]),
    opt!(G, "Story portraits", "Sharp draws them at twice the size.",
        "Original" => [(FIXES, FX, "SharpPortraits") = "0"], "Sharp" => [(FIXES, FX, "SharpPortraits") = "1"]),
    opt!(G, "Hair and faces in 3D", "Sharp uses textures at twice the size.",
        "Original" => [(FIXES, FX, "SharpTextures") = "0"], "Sharp" => [(FIXES, FX, "SharpTextures") = "1"]),
    opt!(G, "Soft shading in corners", "Gives scenery more depth. Needs Glow and vivid colours above Off.",
        "Off" => [(BRIDGE, O2, "SoftShadows") = "0"], "On" => [(BRIDGE, O2, "SoftShadows") = "1"]),
    opt!(G, "Glow and vivid colours", "The soft light and richer colours on top of the water.",
        "Off" => [(PRESET, "[Underwater.fx]", "RvAmount") = "0.000000"], "Half" => [(PRESET, "[Underwater.fx]", "RvAmount") = "0.500000"], "Full" => [(PRESET, "[Underwater.fx]", "RvAmount") = "1.000000"]),
    opt!(P, "Mod language", "Lines without a Japanese version stay in English.",
        "Follow the game" => [(BRIDGE, "[bridge]", "Language") = "auto"], "English" => [(BRIDGE, "[bridge]", "Language") = "en"], "Japanese" => [(BRIDGE, "[bridge]", "Language") = "ja"]),
    opt!(P, "Floating", "Swim up and down on the open field.",
        "Off" => [(BRIDGE, O2, "FloatSwim") = "0"], "On" => [(BRIDGE, O2, "FloatSwim") = "1"]),
    opt!(P, "Breath and bubble sounds", "Heartbeat, coughing, bubbles and other water sounds.",
        "Off" => [(BRIDGE, O2, "Sfx") = "0"], "On" => [(BRIDGE, O2, "Sfx") = "1"]),
    opt!(P, "Music when air runs low", "Dims the music a little as the gauge empties.",
        "Keep volume" => [(BRIDGE, O2, "MusicFade") = "0"], "Dim" => [(BRIDGE, O2, "MusicFade") = "1"]),
    opt!(P, "Stick dead zone", "Raise it when a worn stick moves by itself.",
        "10 %" => [(FIXES, FX, "StickDeadZone") = "10"], "20 %" => [(FIXES, FX, "StickDeadZone") = "20"], "35 %" => [(FIXES, FX, "StickDeadZone") = "35"], "50 %" => [(FIXES, FX, "StickDeadZone") = "50"]),
    opt!(P, "Free camera", "On the field, F5 or both sticks pressed frees the camera from the party. Monsters and air go on meanwhile.",
        "Off" => [(FIXES, FX, "FreeCamera") = "0"], "On" => [(FIXES, FX, "FreeCamera") = "1"]),
    opt!(P, "Controller vibration", "Hits in battle, story scenes and the heartbeat at low air. For Xbox-type controllers.",
        "Off" => [(FIXES, FX, "Vibration") = "0"], "Weak" => [(FIXES, FX, "Vibration") = "1"], "Normal" => [(FIXES, FX, "Vibration") = "2"], "Strong" => [(FIXES, FX, "Vibration") = "3"]),
    opt!(T, "Safe start", "Starts with the optional improvements off. The game does this once by itself after two crashes at the start.",
        "Off" => [(FIXES, FX, "SafeMode") = "0"], "On" => [(FIXES, FX, "SafeMode") = "1"]),
    opt!(T, "Black screen in 3D", "Use the standard path when the 3D picture stays black.",
        "Automatic" => [(FIXES, FX, "ShaderPath") = "1"], "Standard path" => [(FIXES, FX, "ShaderPath") = "2"]),
    opt!(T, "4 GB memory", "Lets the game use more memory. The original program is kept as a copy.",
        "Off" => [(FIXES, FX, "LargeMemory") = "0"], "On" => [(FIXES, FX, "LargeMemory") = "1"]),
    opt!(T, "Graphics chip", "Laptops with two chips. High performance asks Windows for the faster one; a choice made in Windows is kept.",
        "Windows decides" => [(FIXES, FX, "HighPerformanceGpu") = "0"], "High performance" => [(FIXES, FX, "HighPerformanceGpu") = "1"]),
    opt!(T, "Speed optimisations", "Tested on NVIDIA only. On AMD or Intel Arc try Any card, and go back if it is slower or the picture is wrong.",
        "NVIDIA only" => [(FIXES, FX, "RenderOptimizations") = "1", (FIXES, FX, "StateFilter") = "1", (FIXES, FX, "GeometryCache") = "1", (FIXES, FX, "TextureListener") = "1"], "Any card" => [(FIXES, FX, "RenderOptimizations") = "1", (FIXES, FX, "StateFilter") = "2", (FIXES, FX, "GeometryCache") = "2", (FIXES, FX, "TextureListener") = "2"], "Off" => [(FIXES, FX, "RenderOptimizations") = "0", (FIXES, FX, "StateFilter") = "1", (FIXES, FX, "GeometryCache") = "1", (FIXES, FX, "TextureListener") = "1"]),
];

/// Choice per graphics option, in the order of OPTIONS.
pub struct Preset {
    pub name: &'static str,
    pub about: &'static str,
    pub picks: [usize; 8],
}
pub static PRESETS: [Preset; 3] = [
    Preset { name: "Light", about: "For built-in graphics and older laptops.", picks: [0, 0, 0, 0, 0, 0, 0, 0] },
    Preset { name: "Balanced", about: "Sharp pictures at a steady 60 frames.", picks: [0, 1, 1, 1, 1, 1, 0, 2] },
    Preset { name: "Full", about: "Everything on, as the mod ships.", picks: [3, 2, 2, 1, 1, 1, 1, 2] },
];

impl Settings {
    pub fn preset(&self) -> Option<usize> {
        if !self.knows(&OPTIONS[0]) {
            return None;
        }
        PRESETS.iter().position(|p| p.picks.iter().zip(OPTIONS).all(|(i, o)| !self.knows(o) || self.choice(o) == Some(*i)))
    }
    pub fn apply(&mut self, preset: usize) {
        for (i, o) in PRESETS[preset].picks.iter().zip(OPTIONS) {
            self.choose(o, *i);
        }
    }
}

/// A starting point from the graphics memory alone. It is a guess, not a measurement.
pub fn suggest(vram_mb: u64) -> usize {
    match vram_mb {
        0..1500 => 0,
        1500..3500 => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OLD: &str = "; hi\r\n[fixes]\r\nA=1\r\nB=2\r\n";

    #[test]
    fn keeps_what_the_player_changed() {
        let live = OLD.replace("A=1", "A=9") + "Mine=5\r\n";
        let fresh = "; new\r\n[fixes]\r\nA=1\r\nB=3\r\nC=4\r\n\r\n[more]\r\nD=1\r\n";
        assert_eq!(merge(fresh, &live, Some(OLD)), "; new\r\n[fixes]\r\nA=9\r\nB=3\r\nC=4\r\nMine=5\r\n\r\n[more]\r\nD=1\r\n");
    }
    #[test]
    fn edits_only_the_value() {
        let mut s = Settings { files: HashMap::from([(NEP, "// Shadow resolution: x\nShadow resolution: 4.0\nSafe mode: No\n".to_string())]), ..Default::default() };
        s.set((NEP, "", "Shadow resolution"), "1.0");
        s.set((NEP, "", "Unknown"), "1.0");
        assert_eq!(s.files[NEP], "// Shadow resolution: x\nShadow resolution: 1.0\nSafe mode: No\n");
        assert_eq!(s.choice(&OPTIONS[2]), Some(0));
    }
    #[test]
    fn saving_keeps_new_settings_and_the_encoding() {
        let t = std::env::temp_dir().join(format!("aqua-settings-{}", std::process::id()));
        let put = |rel: &str, b: &[u8]| {
            fs::create_dir_all(t.join(rel).parent().unwrap()).unwrap();
            fs::write(t.join(rel), b).unwrap();
        };
        put(FIXES, b"; caf\xe9\r\n[fixes]\r\nFrameRate=60\r\n");
        let mut s = Settings::load(&t);
        s.set((FIXES, "[fixes]", "FrameRate"), "90");
        // meanwhile the file gets a setting this copy in memory does not know
        put(FIXES, b"; caf\xe9\r\n[fixes]\r\nFrameRate=60\r\nNew=1\r\n");
        s.save().unwrap();
        assert_eq!(fs::read(t.join(FIXES)).unwrap(), b"; caf\xe9\r\n[fixes]\r\nFrameRate=90\r\nNew=1\r\n");
        assert_eq!(s.get((FIXES, "[fixes]", "New")).as_deref(), Some("1"));
        fs::remove_dir_all(t).unwrap();
    }
    #[test]
    fn presets_match_the_graphics_group() {
        assert_eq!(OPTIONS.iter().filter(|o| o.group == G).count(), PRESETS[0].picks.len());
        for p in &PRESETS {
            for (i, o) in p.picks.iter().zip(OPTIONS) {
                assert!(*i < o.choices.len(), "{}", o.name);
            }
        }
    }
}
