//! Discord Rich Presence over Discord's local pipe. It shows the mod's name, its version and the time played, nothing else.
//! Discord takes the status down by itself when the pipe closes.
//! Two states: in the launcher, and playing.
use std::fs::{File, OpenOptions};
use std::io::{Read, Result, Write};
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

/// The pipe and what was last said on it.
struct Presence(File, String);

impl Presence {
    /// None when Discord is not running or refuses.
    fn show(details: &str, version: &str, since: u64) -> Option<Presence> {
        let mut pipe = (0..10).find_map(|n| OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok())?;
        pipe.write_all(&frame(0, &serde_json::json!({ "v": 1, "client_id": APP_ID }).to_string())).ok()?;
        if !answer(&mut pipe).ok()?.contains("READY") {
            return None;
        }
        let mut activity = serde_json::json!({ "details": details, "timestamps": { "start": since } });
        if !version.is_empty() {
            activity["state"] = format!("Version {version}").into();
        }
        let set = serde_json::json!({ "cmd": "SET_ACTIVITY", "nonce": "1", "args": { "pid": std::process::id(), "activity": activity } });
        let mut p = Presence(pipe, set.to_string());
        p.say().then_some(p)
    }

    /// Says it again. False when Discord is gone.
    fn say(&mut self) -> bool {
        if self.0.write_all(&frame(1, &self.1)).is_err() {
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
    pub fn keep(details: &'static str, version: String) -> Status {
        let (stop, stopped) = channel::<()>();
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        std::thread::spawn(move || {
            let mut shown: Option<Presence> = None;
            loop {
                if !shown.as_mut().is_some_and(Presence::say) {
                    shown = Presence::show(details, &version, since);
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
    #[test]
    fn frames_are_op_length_body() {
        assert_eq!(super::frame(1, "{}"), [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }
}
