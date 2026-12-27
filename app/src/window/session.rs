//! The app without a window, while the game runs: starts it, keeps the Discord status up, and opens the window again when it closes.
use aquadimension_neptunia::{discord, game, system};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Starts the windowless copy. The window may close when this returns true.
pub fn hand_over(root: &Path) -> bool {
    std::env::current_exe().and_then(|me| Command::new(me).arg("--watch").arg(root).spawn()).is_ok()
}

pub fn watch(root: &Path) {
    let back = |how: &[&str]| {
        let Ok(me) = std::env::current_exe() else { return };
        if let Err(e) = Command::new(me).arg("--game").arg(root).args(how).spawn() {
            system::log(&format!("the window could not be opened again: {e}"));
        }
    };
    // the window that started this needs a moment to close
    sleep(Duration::from_millis(400));
    let version = game::inspect(root).and_then(|g| g.installed).map_or_else(String::new, |i| i.version);
    let idle = !system::is_running(game::EXE);
    if idle {
        Display::restore(Display::left_over());
    }
    let display = (idle && needs_window(&version)).then(Display::windowed).flatten();
    if !system::is_running(game::EXE) && !system::start_game(&root.join(game::EXE)) {
        Display::restore(display);
        return back(&["--no-start"]);
    }
    // Steam and Windows may take a while to start it
    let asked = Instant::now();
    while !system::is_running(game::EXE) {
        if asked.elapsed() > Duration::from_secs(120) {
            Display::restore(display);
            return back(&["--no-start"]);
        }
        sleep(Duration::from_secs(1));
    }
    let began = Instant::now();
    let shown = system::choices().discord.then(|| discord::Status::keep(discord::PLAYING, version));
    let mut gone = 0;
    // gone twice in a row: the Steam version closes and starts itself again once
    while gone < 3 {
        sleep(Duration::from_secs(2));
        gone = if system::is_running(game::EXE) { 0 } else { gone + 1 };
    }
    drop(shown);
    Display::restore(display);
    back(&["--after", &began.elapsed().as_secs().saturating_sub(6).to_string()]);
}

/// 1.0.0 still has the original game's display code: it cannot go full screen.
pub fn needs_window(version: &str) -> bool {
    version == "1.0.0"
}

const DISPLAY: [&str; 3] = ["FullScreen=", "Width=", "Height="];

/// The player's own display lines, to be put back when the game has closed.
struct Display {
    ini: PathBuf,
    lines: Vec<String>,
}

impl Display {
    fn windowed() -> Option<Self> {
        let ini = game::saves_dir()?.join("Neptune.ini");
        let text = std::fs::read_to_string(&ini).ok()?;
        let lines: Vec<String> = text.lines().filter(|l| DISPLAY.iter().any(|k| l.starts_with(k))).map(str::to_string).collect();
        // kept on disk too, in case this process does not live to put them back
        if let Err(e) = std::fs::write(Self::note(), lines.join("\n")).and_then(|_| std::fs::write(&ini, with_lines(&text, &["FullScreen=0".into()]))) {
            system::log(&format!("the game could not be set to run in a window: {e}"));
            return None;
        }
        Some(Self { ini, lines })
    }

    fn note() -> PathBuf {
        system::data_dir().join("display.txt")
    }

    /// The lines a run that was cut off never put back.
    fn left_over() -> Option<Self> {
        let lines = std::fs::read_to_string(Self::note()).ok()?.lines().map(str::to_string).collect();
        Some(Self { ini: game::saves_dir()?.join("Neptune.ini"), lines })
    }

    /// Only the display lines go back: what the player changed in the game meanwhile stays.
    fn restore(display: Option<Self>) {
        let Some(d) = display else { return };
        match std::fs::read_to_string(&d.ini).and_then(|text| std::fs::write(&d.ini, with_lines(&text, &d.lines))) {
            Ok(()) => drop(std::fs::remove_file(Self::note())),
            Err(e) => system::log(&format!("the display settings could not be put back: {e}")),
        }
    }
}

/// `text` with each given `key=value` line in place of the line with the same key. Line endings stay.
fn with_lines(text: &str, lines: &[String]) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_display_lines_change_and_come_back() {
        let ini = "[GRAPHICS]\r\nFullScreen=1\r\nWidth=1920\r\nHeight=1080\r\n[System]\r\nInput00=1,200,0,0\r\n";
        let window = with_lines(ini, &["FullScreen=0".into()]);
        assert_eq!(window, ini.replace("FullScreen=1", "FullScreen=0"));
        let after = window.replace("Width=1920", "Width=1366").replace("Input00=1,200", "Input00=1,201");
        let back = with_lines(&after, &["FullScreen=1".into(), "Width=1920".into(), "Height=1080".into()]);
        assert_eq!(back, ini.replace("Input00=1,200", "Input00=1,201"));
        assert!(needs_window("1.0.0") && !needs_window("1.1.0"));
    }
}
