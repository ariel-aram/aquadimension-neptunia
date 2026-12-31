//! Discord Rich Presence over Discord's local pipe. It shows the mod's name, its version and the time played. Only when the player
//! asks for it, it also shows the place, the air and the chapter.
//! Discord takes the status down by itself when the pipe closes.
use crate::story::{self, Now};
use std::fs::{File, OpenOptions};
use std::io::{Read, Result, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The application "Aquadimension Neptunia" in Discord's developer portal. Public by design.
pub const APP_ID: &str = "1586205144859811883";
pub const LAUNCHER: &str = "In the launcher";
pub const PLAYING: &str = "Playing the underwater mod";

fn frame(op: u32, json: &str) -> Vec<u8> {
    let mut f = Vec::with_capacity(8 + json.len());
    f.extend_from_slice(&op.to_le_bytes());
    f.extend_from_slice(&(json.len() as u32).to_le_bytes());
    f.extend_from_slice(json.as_bytes());
    f
}

fn answer(pipe: &mut File) -> Result<String> {
    let mut head = [0; 8];
    pipe.read_exact(&mut head)?;
    let len = u32::from_le_bytes(head[4..8].try_into().unwrap()).min(65_536);
    let mut body = vec![0; len as usize];
    pipe.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// The two lines of a status.
pub type Lines = (String, String);

/// The lines that name no place and no part of the story.
pub fn plain(what: &str, version: &str) -> Lines {
    (what.into(), if version.is_empty() { String::new() } else { format!("Version {version}") })
}

/// The lines for a player who shares where they are.
pub fn detailed(now: &Now) -> Lines {
    let place = story::place(now.dungeon);
    let first = match (now.doing.as_str(), place) {
        ("title", _) => return ("On the title screen".into(), String::new()),
        ("battle", Some(p)) => format!("In a battle, {p}"),
        ("battle", None) => "In a battle".into(),
        ("field", Some(p)) => format!("Exploring {p}"),
        ("field", None) => "Exploring".into(),
        ("world", _) => "On the world map".into(),
        ("scene", _) => "In a story scene".into(),
        _ => "In town".into(),
    };
    let mut rest = vec![];
    if now.chapter > 0 {
        rest.push(format!("Chapter {}", now.chapter));
    }
    if matches!(now.doing.as_str(), "battle" | "field") {
        match now.water.as_str() {
            "toxic" => rest.push("Toxic sludge".into()),
            "cold" => rest.push("Ice-cold water".into()),
            "clean" => rest.push("Under water".into()),
            _ => {}
        }
        rest.extend(now.air.map(|a| format!("O\u{2082} {a} %")));
    }
    (first, rest.join(", "))
}

/// SECURITY_IDENTIFICATION: another program behind the pipe's name may not act with this app's rights.
const NO_IMPERSONATION: u32 = 0x0001_0000;

struct Presence(File);

impl Presence {
    /// None when Discord is not running or refuses.
    fn open() -> Option<Presence> {
        let mut pipe = (0..10).find_map(|n| OpenOptions::new().read(true).write(true).security_qos_flags(NO_IMPERSONATION).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok())?;
        pipe.write_all(&frame(0, &serde_json::json!({ "v": 1, "client_id": APP_ID }).to_string())).ok()?;
        if !answer(&mut pipe).ok()?.contains("READY") {
            return None;
        }
        Some(Presence(pipe))
    }

    /// False when Discord is gone.
    fn say(&mut self, (details, state): &Lines, since: u64) -> bool {
        let mut activity = serde_json::json!({ "details": details, "timestamps": { "start": since } });
        if !state.is_empty() {
            activity["state"] = state.as_str().into();
        }
        let set = serde_json::json!({ "cmd": "SET_ACTIVITY", "nonce": "1", "args": { "pid": std::process::id(), "activity": activity } });
        if self.0.write_all(&frame(1, &set.to_string())).is_err() {
            return false;
        }
        match answer(&mut self.0) {
            Ok(said) if said.contains("\"evt\":\"ERROR\"") => {
                crate::system::log(&format!("Discord refused the status: {said}"));
                false
            }
            said => said.is_ok(),
        }
    }
}

/// A status kept up on its own thread until this is dropped. It comes back when Discord starts late or restarts.
pub struct Status(#[allow(dead_code, reason = "dropping it ends the thread")] Sender<()>);

impl Status {
    /// Asks `lines` anew every 20 seconds, so the status follows the game.
    pub fn keep(lines: impl Fn() -> Lines + Send + 'static) -> Status {
        let (stop, stopped) = channel::<()>();
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        std::thread::spawn(move || {
            let mut shown: Option<Presence> = None;
            loop {
                let now = lines();
                if !shown.as_mut().is_some_and(|p| p.say(&now, since)) {
                    shown = Presence::open().and_then(|mut p| p.say(&now, since).then_some(p));
                }
                if stopped.recv_timeout(Duration::from_secs(20)) != Err(RecvTimeoutError::Timeout) {
                    break;
                }
            }
        });
        Status(stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_where_the_player_is() {
        let now = |doing: &str, water: &str, air| Now { doing: doing.into(), dungeon: 3, water: water.into(), air, chapter: 2 };
        assert_eq!(detailed(&now("field", "toxic", Some(87))), ("Exploring West Wind Valley".into(), "Chapter 2, Toxic sludge, O\u{2082} 87 %".into()));
        assert_eq!(detailed(&now("battle", "dry", None)), ("In a battle, West Wind Valley".into(), "Chapter 2".into()));
        assert_eq!(detailed(&now("town", "dry", None)), ("In town".into(), "Chapter 2".into()));
        assert_eq!(plain(PLAYING, "1.1.2"), (PLAYING.into(), "Version 1.1.2".into()));
    }
    #[test]
    fn frames_are_op_length_body() {
        assert_eq!(super::frame(1, "{}"), [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }
}
