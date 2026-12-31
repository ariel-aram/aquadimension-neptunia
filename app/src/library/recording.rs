//! Recording mode: a borderless 1080p window, a fixed frame rate, and nothing personal or spoiling on Discord. What was set before
//! is written down and comes back when it is switched off.
use crate::settings::{self, FIXES, Settings};
use crate::{game, system};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::path::PathBuf;

const RATE: (&str, &str, &str) = (FIXES, "[fixes]", "FrameRate");
const FIT: (&str, &str, &str) = (FIXES, "[fixes]", "FitWindow");
pub const RATES: [u32; 2] = [60, 144];
const DISPLAY: [&str; 3] = ["FullScreen=", "Width=", "Height="];

/// `text` with each given `key=value` line in place of the line with the same key. Line endings stay.
pub fn with_lines(text: &str, lines: &[String]) -> String {
    text.split_inclusive('\n')
        .map(|old| {
            let body = old.trim_end_matches(['\r', '\n']);
            match lines.iter().find(|new| new.split_once('=').is_some_and(|(key, _)| body.split_once('=').is_some_and(|(k, _)| k == key))) {
                Some(new) => format!("{new}{}", &old[body.len()..]),
                None => old.to_string(),
            }
        })
        .collect()
}

/// The display lines of the game's Neptune.ini.
pub fn display_lines(text: &str) -> Vec<String> {
    text.lines().filter(|l| DISPLAY.iter().any(|k| l.starts_with(k))).map(str::to_string).collect()
}

fn note() -> PathBuf {
    system::data_dir().join("recording.txt")
}

pub fn on() -> bool {
    note().is_file()
}

/// The installed version has what this needs.
pub fn possible(s: &Settings) -> bool {
    s.get(RATE).is_some() && s.get(FIT).is_some()
}

/// The frame rate of recording mode, None while it is off.
pub fn rate(s: &Settings) -> Option<u32> {
    if on() { s.get(RATE)?.parse().ok() } else { None }
}

/// 1080p, or the whole screen when that is smaller.
fn window(screen: (u32, u32)) -> (u32, u32) {
    if screen.0 == 0 || (screen.0 >= 1920 && screen.1 >= 1080) { (1920, 1080) } else { screen }
}

pub fn start(s: &mut Settings, fps: u32, screen: (u32, u32)) -> Result<()> {
    ensure!(possible(s), "Update the mod first.");
    let ini = game::saves_dir().context("The save folder was not found.")?.join("Neptune.ini");
    let text = settings::read(&ini).context("Start the game once first. It has not written its settings yet.")?;
    if !on() {
        let mut before = display_lines(&text);
        before.push(format!("FrameRate={}", s.get(RATE).unwrap_or_default()));
        before.push(format!("FitWindow={}", s.get(FIT).unwrap_or_default()));
        fs::create_dir_all(system::data_dir())?;
        fs::write(note(), before.join("\n"))?;
    }
    let (w, h) = window(screen);
    settings::write(&ini, &with_lines(&text, &["FullScreen=0".into(), format!("Width={w}"), format!("Height={h}")]))?;
    s.set(RATE, &fps.to_string());
    s.set(FIT, "2"); // no borders at any size; 1.1.1 and older take it for 1
    s.save()
}

pub fn stop(s: &mut Settings) -> Result<()> {
    let Ok(before) = fs::read_to_string(note()) else { return Ok(()) };
    let lines = display_lines(&before);
    if let Some(ini) = game::saves_dir().map(|d| d.join("Neptune.ini")).filter(|f| f.is_file()) {
        let text = settings::read(&ini).context("Neptune.ini could not be read.")?;
        settings::write(&ini, &with_lines(&text, &lines))?;
    }
    for (at, key) in [(RATE, "FrameRate="), (FIT, "FitWindow=")] {
        if let Some(v) = before.lines().find_map(|l| l.strip_prefix(key)).filter(|v| !v.is_empty()) {
            s.set(at, v);
        }
    }
    s.save()?;
    Ok(fs::remove_file(note())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_display_lines_change_and_come_back() {
        let ini = "[GRAPHICS]\r\nFullScreen=1\r\nWidth=1920\r\nHeight=1080\r\n[System]\r\nInput00=1,200,0,0\r\n";
        let window = with_lines(ini, &["FullScreen=0".into()]);
        assert_eq!(window, ini.replace("FullScreen=1", "FullScreen=0"));
        let after = window.replace("Width=1920", "Width=1366").replace("Input00=1,200", "Input00=1,201");
        assert_eq!(with_lines(&after, &display_lines(ini)), ini.replace("Input00=1,200", "Input00=1,201"));
    }
    #[test]
    fn the_window_fits_the_screen() {
        assert_eq!((window((2560, 1440)), window((1366, 768)), window((0, 0))), ((1920, 1080), (1366, 768), (1920, 1080)));
    }
}
