//! Looks at everything that has kept the mod from running on somebody's PC, and says what it found.
//! The report has no folder names and no user name in it.
use crate::{game, game::Game, logs, saves, system};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::CStr;
use std::fs;
use std::path::{Path, PathBuf};
use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows::Win32::Graphics::OpenGL::*;
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
use windows::core::w;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Good,
    /// Neither good nor bad.
    Fact,
    Look,
    Bad,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub name: &'static str,
    pub found: String,
    pub state: State,
    /// What to do about it.
    pub advice: &'static str,
}

fn item(name: &'static str, found: impl Into<String>, state: State, advice: &'static str) -> Item {
    Item { name, found: found.into(), state, advice }
}

/// What the graphics driver says about itself.
#[derive(Clone, Debug, Default)]
pub struct Gl {
    pub version: String,
    pub chip: String,
    pub extensions: Vec<String>,
}

/// Asks the driver through a hidden window of this app. On a laptop with two chips this may be the other chip than the game's.
pub fn open_gl() -> Option<Gl> {
    // on a thread of its own: the window and the context die with it
    std::thread::spawn(|| unsafe {
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 8, 8, None, None, None, None).ok()?;
        let dc = GetDC(Some(window));
        let ask = PIXELFORMATDESCRIPTOR {
            nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cDepthBits: 24,
            ..Default::default()
        };
        let context = Some(ChoosePixelFormat(dc, &ask)).filter(|f| *f != 0).and_then(|f| SetPixelFormat(dc, f, &ask).ok()).and_then(|_| wglCreateContext(dc).ok());
        let mut found = None;
        if let Some(c) = context {
            if wglMakeCurrent(dc, c).is_ok() {
                let text = |what| {
                    let p = glGetString(what);
                    if p.is_null() { String::new() } else { CStr::from_ptr(p.cast()).to_string_lossy().into_owned() }
                };
                found = Some(Gl { version: text(GL_VERSION), chip: text(GL_RENDERER), extensions: text(GL_EXTENSIONS).split_whitespace().map(str::to_string).collect() });
                let _ = wglMakeCurrent(dc, HGLRC::default());
            }
            let _ = wglDeleteContext(c);
        }
        ReleaseDC(Some(window), dc);
        let _ = DestroyWindow(window);
        found.filter(|g| !g.version.is_empty())
    })
    .join()
    .ok()?
}

/// "4.6.0 NVIDIA 566.03" is (4, 6).
fn number(version: &str) -> (u32, u32) {
    let mut n = version.split(['.', ' ']).map(|x| x.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// Each with the older name that is as good. The game draws with the first four; the last one is for its compressed pictures.
const NEEDED: [&[&str]; 5] =
    [&["GL_ARB_vertex_program"], &["GL_ARB_fragment_program"], &["GL_ARB_vertex_buffer_object"], &["GL_ARB_framebuffer_object", "GL_EXT_framebuffer_object"], &["GL_EXT_texture_compression_s3tc"]];

fn graphics(root: &Path, out: &mut Vec<Item>) {
    let chips = system::chips();
    if chips.is_empty() {
        out.push(item("Graphics chip", "None found", State::Bad, "Install the driver from the maker of your graphics card."));
    }
    for c in &chips {
        out.push(item("Graphics chip", format!("{}, {} MB, driver {}", c.name, c.memory, c.driver), State::Fact, ""));
    }
    let used = fs::read_to_string(root.join("Underwater/gpu.txt")).ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("name=")).map(str::to_string)).filter(|n| !n.is_empty());
    let hybrid = chips.len() > 1;
    if let Some(name) = &used {
        // "NVIDIA GeForce RTX 3050 Laptop GPU/PCIe/SSE2"
        let best = chips.iter().max_by_key(|c| c.memory).is_some_and(|c| name.contains(&c.name) || c.name.contains(name.split('/').next().unwrap_or(name)));
        let slow = hybrid && !best;
        out.push(item(
            "The last game ran on",
            name.clone(),
            if slow { State::Look } else { State::Good },
            if slow { "The other chip is faster. Set Graphics chip to High performance on the Settings page." } else { "" },
        ));
    }
    if hybrid {
        let exe = root.join(game::EXE).display().to_string();
        let wish = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences").and_then(|k| k.get_value::<String, _>(&exe)).unwrap_or_default();
        let said = match wish.split(';').find_map(|p| p.strip_prefix("GpuPreference=")) {
            Some("2") => "High performance",
            Some("1") => "Power saving",
            _ => "Windows decides",
        };
        out.push(item(
            "Two graphics chips",
            format!("Windows setting for the game: {said}"),
            if said == "Power saving" { State::Look } else { State::Fact },
            if said == "Power saving" { "Change it in Windows under Display, Graphics, if the game is slow." } else { "" },
        ));
    }
    match open_gl() {
        None => out.push(item("OpenGL", "Could not be started", State::Bad, "The game draws with OpenGL. Install the newest driver from the maker of your graphics card.")),
        Some(g) => {
            let old = number(&g.version) < (4, 3);
            let which = if hybrid { format!("{} on {}", g.version, g.chip) } else { g.version.clone() };
            out.push(item("OpenGL", which, if old { State::Bad } else { State::Good }, if old { "The underwater picture needs 4.3 or newer. Install the newest driver." } else { "" }));
            let missing: Vec<&str> = NEEDED.iter().filter(|names| !names.iter().any(|n| g.extensions.iter().any(|e| e == n))).map(|names| names[0]).collect();
            out.push(if missing.is_empty() {
                item("OpenGL extensions", format!("All {} that were checked, of {}", NEEDED.len(), g.extensions.len()), State::Good, "")
            } else {
                item("OpenGL extensions", format!("Missing: {}", missing.join(", ")), State::Bad, "Install the newest driver from the maker of your graphics card.")
            });
        }
    }
}

/// 32-bit, and allowed to use 4 GB.
fn program(exe: &Path) -> Option<(bool, bool)> {
    let b = fs::read(exe).ok()?;
    let pe = u32::from_le_bytes(b.get(0x3c..0x40)?.try_into().ok()?) as usize;
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    Some((u16_at(pe + 4)? == 0x14c, u16_at(pe + 22)? & 0x20 != 0))
}

const OF_THE_GAME: [&str; 6] = ["cg.dll", "cgGL.dll", "bink2w32.dll", "msvcp110.dll", "msvcr110.dll", "steam_api.dll"];
const OF_THE_MOD: [(&str, &str); 7] = [
    ("opengl32.dll", "ReShade"),
    ("opengl32_nepwrap.dll", "graphics wrapper"),
    ("dinput8.dll", "file loader"),
    ("X3DAudio1_7.dll", "sound and fixes"),
    ("UnderwaterBridge.addon32", "bridge loader"),
    ("Underwater/UnderwaterBridge.fablogic", "bridge"),
    ("Underwater/UnderwaterShares.dll", "Shares"),
];
/// Names under which other mods and tools hook into a game. The game and this mod have none of them.
const STRANGERS: [&str; 11] = ["d3d9.dll", "d3d10.dll", "d3d11.dll", "dxgi.dll", "ddraw.dll", "dsound.dll", "version.dll", "winmm.dll", "winhttp.dll", "xinput1_3.dll", "dinput.dll"];

/// Files that are not the ones the release came with. Empty for a copy without a list.
fn changed(root: &Path) -> Vec<&'static str> {
    let list = fs::read_to_string(root.join("Underwater/install_manifest.txt")).unwrap_or_default();
    let want: HashMap<String, String> = list.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('|')).map(|(h, p)| (p.replace('\\', "/").to_lowercase(), h.to_lowercase())).collect();
    let differs = |rel: &str| want.get(&rel.to_lowercase()).is_some_and(|h| fs::read(root.join(rel)).is_ok_and(|b| game::hex(&Sha256::digest(&b)) != *h));
    OF_THE_MOD.iter().map(|f| f.0).filter(|f| differs(f)).collect()
}

fn files(game: &Game, out: &mut Vec<Item>) {
    let root = &game.root;
    let gone = |names: &[&'static str]| names.iter().filter(|n| !root.join(n).is_file()).copied().collect::<Vec<_>>().join(", ");
    let lost = gone(&OF_THE_GAME);
    if !lost.is_empty() {
        out.push(item("Files of the game", format!("Missing: {lost}"), State::Bad, "Repair the game in GOG Galaxy or Steam."));
    }
    let windows = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("SysWOW64");
    if !windows.join("xactengine3_7.dll").is_file() {
        out.push(item("DirectX sound", "xactengine3_7.dll is missing in Windows", State::Bad, "Install Microsoft's DirectX End-User Runtimes (June 2010)."));
    }
    if game.installed.is_some() {
        let names: Vec<&str> = OF_THE_MOD.iter().map(|f| f.0).collect();
        let (lost, other) = (gone(&names), changed(root));
        out.push(if !lost.is_empty() {
            item("Files of the mod", format!("Missing: {lost}"), State::Bad, "Security software may have removed them. Allow the game folder there, then install the mod again.")
        } else if !other.is_empty() {
            item("Files of the mod", format!("Not from this version: {}", other.join(", ")), State::Look, "Another mod or a tool may have replaced them. Install the mod again.")
        } else {
            item("Files of the mod", format!("All {} program files are there", names.len()), State::Good, "")
        });
    }
    let strangers: Vec<&str> = STRANGERS.into_iter().filter(|n| root.join(n).is_file()).collect();
    out.push(if strangers.is_empty() {
        item("Other tools in the game folder", "None", State::Good, "")
    } else {
        item("Other tools in the game folder", strangers.join(", "), State::Look, "These belong to another mod or tool. If the game does not start, move them out and try again.")
    });
}

/// What ReShade wrote at the last start of the game.
fn picture(log: &str, out: &mut Vec<Item>) {
    let Some(start) = log.lines().find(|l| l.contains("Initializing crosire's ReShade version")) else {
        return out.push(item("ReShade", "Its log has no start in it", State::Look, "Start the game once, then check again."));
    };
    let version = start.split("version '").nth(1).and_then(|s| s.split('\'').next()).unwrap_or("?");
    if log.contains("does not seem to support OpenGL 4.3") {
        out.push(item("ReShade", format!("{version} could not start"), State::Bad, "The graphics driver does not offer OpenGL 4.3. Install the newest driver."));
    } else {
        out.push(item("ReShade", format!("{version} started"), State::Good, ""));
    }
    let bridge = log.contains("Registered add-on \"UnderwaterBridge\"");
    out.push(item(
        "Underwater bridge",
        if bridge { "Loaded by ReShade" } else { "Not loaded" },
        if bridge { State::Good } else { State::Bad },
        if bridge { "" } else { "Without it there is no air and no water picture. Install the mod again." },
    ));
    let failed: Vec<&str> = log.lines().filter(|l| l.contains("Failed to compile") || (l.contains("| ERROR |") && l.contains(".fx"))).collect();
    out.push(if let Some(first) = failed.first() {
        // the file's name alone: its folder is private
        let file = first.split(['\\', '/', '\'']).find(|p| p.ends_with(".fx")).unwrap_or("a shader");
        item("Shaders", format!("{} did not compile, first {file}", failed.len()), State::Bad, "Gather the logs and report it. ReShade.log has the reason.")
    } else {
        item("Shaders", "No errors at the last start", State::Good, "")
    });
}

/// Reads a lot of files and starts OpenGL: never on the window's thread.
pub fn run(game: Option<&Game>) -> Vec<Item> {
    let mut out = vec![];
    let root = game.map_or_else(PathBuf::new, |g| g.root.clone());
    if let Some(g) = game {
        out.push(match (program(&root.join(game::EXE)), g.supported) {
            (Some((true, _)), true) => item("Game program", "The GOG program the mod is made for", State::Good, ""),
            (Some((true, _)), false) => {
                item("Game program", "Another version than the mod is made for", State::Look, "The mod is tested with the GOG game. Fixes for that program stay off in others.")
            }
            _ => item("Game program", "Not a program of this game", State::Bad, "Repair the game in GOG Galaxy or Steam."),
        });
        if let Some((_, large)) = program(&root.join(game::EXE)) {
            out.push(item(
                "4 GB memory",
                if large { "On" } else { "Off, the game stops at 2 GB" },
                if large { State::Good } else { State::Look },
                if large { "" } else { "Set 4 GB memory to On on the Settings page and start the game twice." },
            ));
        }
        out.push(match &g.installed {
            Some(i) => item("Mod", format!("Version {}", i.version), State::Fact, ""),
            None => item("Mod", "Not installed", State::Fact, ""),
        });
        if !g.missing_dlc.is_empty() {
            let list = g.missing_dlc.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            out.push(item("Swimsuit DLC", format!("Missing pack: {list}"), State::Bad, "The mod needs the three swimsuit packs. They are DLC of the game on GOG and Steam."));
        }
        if !g.writable {
            out.push(item("Game folder", "Cannot be written to", State::Look, "Start this app as administrator to install or change settings."));
        }
    }
    graphics(&root, &mut out);
    if let Some(g) = game {
        files(g, &mut out);
        if g.installed.is_some() {
            match fs::read(root.join("ReShade.log")) {
                Ok(b) => picture(&String::from_utf8_lossy(&b), &mut out),
                Err(_) => out.push(item("ReShade", "No log yet", State::Look, "Start the game once, then check again.")),
            }
            let crashes = fs::read_dir(root.join("Underwater/Logs")).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("crash_")).count();
            if crashes > 0 {
                out.push(item("Crash reports", format!("{crashes} in the mod's logs"), State::Look, "Gather the logs and attach them when you report a problem."));
            }
        }
        if let Some(free) = system::free_space(&root) {
            let gb = free as f64 / 1e9;
            let state = if gb < 1. {
                State::Bad
            } else if gb < 5. {
                State::Look
            } else {
                State::Good
            };
            out.push(item("Free space", format!("{gb:.1} GB on the game's drive"), state, if state == State::Good { "" } else { "Installing and updating need about 5 GB for a moment." }));
        }
        let slots = g.saves_checked();
        let damaged: Vec<String> = slots.iter().filter(|s| !s.1).map(|s| saves::title(&s.0)).collect();
        out.push(if damaged.is_empty() {
            item("Saves", format!("{} slots, all readable", slots.len()), State::Good, "")
        } else {
            item("Saves", format!("Damaged: {}", damaged.join(", ")), State::Bad, "The Saves page can bring them back.")
        });
    } else {
        out.push(item("Game", "Not found", State::Bad, "Choose its folder on the Play page."));
    }
    out
}

/// The same as text, for a post on Reddit or GitHub.
pub fn report(items: &[Item]) -> String {
    let pc = system::pc();
    let mut s = format!("**{} {}, {}**\n\n", crate::APP_NAME, env!("CARGO_PKG_VERSION"), system::windows_version());
    s += &format!("- Screen: {}x{} at {} Hz\n", pc.screen.0, pc.screen.1, pc.hertz);
    for i in items {
        let mark = match i.state {
            State::Good => "OK. ",
            State::Fact => "",
            State::Look => "CHECK. ",
            State::Bad => "PROBLEM. ",
        };
        s += &format!("- {}: {mark}{}\n", i.name, i.found);
    }
    logs::clean(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions() {
        assert_eq!((number("4.6.0 NVIDIA 566.03"), number("4.3.0 - Build 31.0"), number("")), ((4, 6), (4, 3), (0, 0)));
    }

    #[test]
    fn reads_the_log_of_reshade() {
        let good = "x | INFO  | Initializing crosire's ReShade version '6.9.0.2242' (32-bit) loaded from 'C:\\Users\\Maria\\x'\nx | INFO  | Registered add-on \"UnderwaterBridge\" v0\n";
        let mut out = vec![];
        picture(good, &mut out);
        assert!(out.len() == 3 && out.iter().all(|i| i.state == State::Good), "{out:?}");
        let mut out = vec![];
        picture(&format!("{good}x | ERROR | Failed to compile 'C:\\Users\\Maria\\Shaders\\Underwater.fx':\n"), &mut out);
        assert_eq!((out[2].state, out[2].found.as_str()), (State::Bad, "1 did not compile, first Underwater.fx"));
        let mut out = vec![];
        picture("", &mut out);
        assert_eq!(out[0].state, State::Look);
    }

    #[test]
    fn the_report_hides_nothing_needed_and_names_nobody() {
        let r = report(&[item("Saves", "2 slots", State::Good, "advice")]);
        assert!(r.contains("- Saves: OK. 2 slots\n") && !r.contains("advice"));
    }
}
