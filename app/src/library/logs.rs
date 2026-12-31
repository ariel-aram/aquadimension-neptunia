//! Everything a bug report needs, in one zip on the desktop. The Windows user name is taken out of the text.
use crate::{diagnose, game::Game, install, saves, system};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

const KEEP: u64 = 4_000_000;

/// The text without the user name: the folder after "Users", then the name itself wherever it stands.
pub fn clean(text: &str) -> String {
    let folder = dirs::home_dir().and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    [std::env::var("USERNAME").unwrap_or_default(), folder].iter().fold(hide_folder(text), |t, name| hide(&t, name))
}

/// C:\Users\<whatever stands here>\... in any letter case, with either slash, also doubled.
fn hide_folder(text: &str) -> String {
    let slash = |c: char| c == '\\' || c == '/';
    let low = text.to_ascii_lowercase();
    let (mut out, mut from) = (String::new(), 0);
    for (at, word) in low.match_indices("users") {
        let after = at + word.len();
        let start = after + text[after..].len() - text[after..].trim_start_matches(slash).len();
        if at < from || start == after || !text[..at].ends_with(slash) {
            continue;
        }
        let end = text[start..].find(|c: char| slash(c) || "\"'<>|\r\n".contains(c)).map_or(text.len(), |i| start + i);
        if end > start {
            out.push_str(&text[from..start]);
            out.push_str("<user>");
            from = end;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// The text without a name, in any letter case.
fn hide(text: &str, name: &str) -> String {
    if name.len() < 3 {
        return text.to_string();
    }
    let (low, key) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    let (mut out, mut from) = (String::new(), 0);
    for (at, _) in low.match_indices(&key) {
        out.push_str(&text[from..at]);
        out.push_str("<user>");
        from = at + key.len();
    }
    out.push_str(&text[from..]);
    out
}

/// Copies the end of a text file.
fn take(from: &Path, to: &Path) -> Result<()> {
    let Ok(mut f) = fs::File::open(from) else { return Ok(()) };
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(KEEP)))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    fs::write(to.join(from.file_name().context("no name")?), clean(&String::from_utf8_lossy(&bytes)))?;
    Ok(())
}

pub fn gather(game: &Game) -> Result<PathBuf> {
    let tmp = system::data_dir().join("logs.tmp");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    let root = &game.root;
    for f in ["ReShade.log", "nep.log", "nep.ini", "Underwater/gpu.log", "Underwater/gpu.txt", "Underwater/UnderwaterShares.log", "Underwater/Fixes.ini", "Underwater/UnderwaterBridge.ini"] {
        take(&root.join(f), &tmp)?;
    }
    for f in fs::read_dir(root.join("Underwater").join("Logs"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("log") || x.eq_ignore_ascii_case("txt")))
    {
        take(&f.path(), &tmp)?;
    }
    take(&system::data_dir().join("app.log"), &tmp)?;
    let pc = system::pc();
    let slots = game.saves_checked();
    let summary = format!(
        "app {}\nmod {}\ngraphics {} ({} MB)\nscreen {}x{} at {} Hz\nsave slots {}, damaged {}\ngame folder {}\n",
        env!("CARGO_PKG_VERSION"),
        game.installed.as_ref().map_or("not installed", |i| i.version.as_str()),
        pc.gpu,
        pc.vram,
        pc.screen.0,
        pc.screen.1,
        pc.hertz,
        slots.len(),
        slots.iter().filter(|s| !s.1).map(|s| saves::title(&s.0)).collect::<Vec<_>>().join(", "),
        root.display(),
    );
    fs::write(tmp.join("summary.txt"), clean(&summary))?;
    fs::write(tmp.join("diagnostics.txt"), diagnose::report(&diagnose::run(Some(game))))?;
    let to = dirs::desktop_dir().context("There is no desktop folder.")?.join(format!("{} logs {}.zip", crate::MOD_NAME, install::now()));
    let tar = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join(r"System32\tar.exe");
    let done = std::process::Command::new(tar).arg("-a").arg("-c").arg("-f").arg(&to).arg("-C").arg(&tmp).arg(".").creation_flags(0x0800_0000).status();
    let _ = fs::remove_dir_all(&tmp);
    ensure!(done.is_ok_and(|s| s.success()), "The logs could not be packed.");
    Ok(to)
}

#[cfg(test)]
mod tests {
    #[test]
    fn takes_the_name_out() {
        assert_eq!(super::hide(r"C:\Users\Maria\x and MARIA", "maria"), r"C:\Users\<user>\x and <user>");
    }
    #[test]
    fn takes_the_folder_out() {
        let t = r#"'C:\Users\jo\x' c:/users/Ana Lu/y "C:\\Users\\jo\\z" 3 users\n and C:\Users\jo"#;
        assert_eq!(super::hide_folder(t), r#"'C:\Users\<user>\x' c:/users/<user>/y "C:\\Users\\<user>\\z" 3 users\n and C:\Users\<user>"#);
    }
}
