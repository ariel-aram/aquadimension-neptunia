//! The app without a window, while the game runs: starts it, keeps the Discord status up, and opens the window again when it closes.
use aquadimension_neptunia::recording::{display_lines, with_lines};
use aquadimension_neptunia::{discord, game, profiles, recording, settings, story, system};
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
        // never start the game on half of a save library
        if let Err(e) = profiles::recover() {
            system::log(&format!("the save libraries: {e:#}"));
            return back(&["--no-start"]);
        }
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
    let shown = status(root.to_path_buf(), version, true);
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

/// The Discord status the player chose, None when it is off. While recording it never names a place.
pub fn status(root: PathBuf, version: String, playing: bool) -> Option<discord::Status> {
    let share = system::choices().discord;
    let what = if playing { discord::PLAYING } else { discord::LAUNCHER };
    (share > 0).then(|| {
        discord::Status::keep(move || match story::now(&root) {
            Some(now) if playing && share == 2 && !recording::on() => discord::detailed(&now),
            _ => discord::plain(what, &version),
        })
    })
}

/// 1.0.0 still has the original game's display code: it cannot go full screen.
pub fn needs_window(version: &str) -> bool {
    version == "1.0.0"
}

/// The player's own display lines, to be put back when the game has closed.
struct Display {
    ini: PathBuf,
    lines: Vec<String>,
}

impl Display {
    fn windowed() -> Option<Self> {
        let ini = game::saves_dir()?.join("Neptune.ini");
        let text = settings::read(&ini)?;
        let lines = display_lines(&text);
        // kept on disk too, in case this process does not live to put them back
        if let Err(e) = settings::write(&Self::note(), &lines.join("\n")).and_then(|()| settings::write(&ini, &with_lines(&text, &["FullScreen=0".into()]))) {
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
        let Some(text) = settings::read(&d.ini) else { return system::log("the display settings could not be put back: Neptune.ini cannot be read") };
        match settings::write(&d.ini, &with_lines(&text, &d.lines)) {
            Ok(()) => drop(std::fs::remove_file(Self::note())),
            Err(e) => system::log(&format!("the display settings could not be put back: {e:#}")),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_first_version_needs_a_window() {
        assert!(super::needs_window("1.0.0") && !super::needs_window("1.1.0"));
    }
}
