//! The newest release on GitHub, and its download.
use crate::game::hex;
use crate::{Job, REPO, Stage, system};
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// 2026-12-20
    pub date: String,
    /// The launcher that came out with this version, when the release names one.
    pub launcher: Option<Launcher>,
}

/// The launcher's own file in a release. Its version is the label of the file: "Launcher 1.1.0".
#[derive(Clone, Debug)]
pub struct Launcher {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

const LAUNCHER_FILE: &str = "AquadimensionNeptuniaLauncher.exe";

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A file of a release, only from this project's own releases and only with a checksum.
fn checked(a: &serde_json::Value) -> Option<(String, String)> {
    let url = a["browser_download_url"].as_str()?;
    let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    (url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) && is_sha256(&sha256)).then(|| (url.to_string(), sha256))
}

fn launcher_of(v: &serde_json::Value) -> Option<Launcher> {
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == LAUNCHER_FILE)?;
    let version = a["label"].as_str()?.strip_prefix("Launcher ")?.trim().to_string();
    let (url, sha256) = checked(a)?;
    Some(Launcher { version, url, size: a["size"].as_u64()?, sha256 })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("AquadimensionNeptuniaLauncher")
        .max_idle_connections_per_host(8)
        .build()
        .into()
}

/// Every published version with an archive, newest first.
pub fn all() -> Result<Vec<Release>> {
    let body = agent()
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=100"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("GitHub could not be reached. Check your internet connection.")?
        .body_mut()
        .read_to_string()?;
    parse_all(&body)
}

fn parse_all(body: &str) -> Result<Vec<Release>> {
    let v: serde_json::Value = serde_json::from_str(body).context("GitHub sent an answer the app does not understand.")?;
    let list = v.as_array().context("GitHub sent an answer the app does not understand.")?;
    let mut all = Vec::new();
    let mut why = anyhow::anyhow!("There is no release yet.");
    for r in list.iter().filter(|r| r["draft"] != true && r["prerelease"] != true) {
        match parse(r) {
            Ok(r) => all.push(r),
            Err(e) => why = e,
        }
    }
    if all.is_empty() {
        return Err(why);
    }
    all.sort_by_key(|r| std::cmp::Reverse(numbers(&r.version)));
    Ok(all)
}

fn parse(v: &serde_json::Value) -> Result<Release> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|a| text(&a["name"]).to_lowercase().ends_with(".7z"))).context("The newest release has no mod archive yet.")?;
    let url = text(&asset["browser_download_url"]);
    if !url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        bail!("The release points to an unexpected download address.");
    }
    let sha256 = text(&asset["digest"]).trim_start_matches("sha256:").to_lowercase();
    if !is_sha256(&sha256) {
        bail!("GitHub gave no checksum for the archive, so the download could not be checked.");
    }
    let date = text(&v["published_at"]).chars().take(10).collect();
    Ok(Release { version: text(&v["tag_name"]).trim_start_matches('v').to_string(), url, size: asset["size"].as_u64().unwrap_or(0), sha256, date, launcher: launcher_of(v) })
}

pub fn file_sha256(path: &Path) -> Result<String> {
    let (mut f, mut h, mut buf) = (File::open(path)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        match f.read(&mut buf)? {
            0 => return Ok(hex(&h.finalize())),
            n => h.update(&buf[..n]),
        }
    }
}

/// Downloads the archive. A stopped download goes on where it ended. The result always has the published checksum.
pub fn download(rel: &Release, job: &Job) -> Result<PathBuf> {
    download_into(&system::data_dir().join("Downloads"), rel, job, CHUNK)
}

/// How many connections fetch at the same time.
const CONNECTIONS: usize = 4;
/// The archive is taken in pieces of this size. A free connection takes the next one, so a slow connection holds up
/// no more than its own piece.
const CHUNK: u64 = 8 << 20;

fn download_into(dir: &Path, rel: &Release, job: &Job, chunk: u64) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let done = dir.join(format!("{}.7z", &rel.sha256[..16]));
    if done.is_file() && file_sha256(&done)? == rel.sha256 {
        return Ok(done);
    }
    // The .part file has the full size from the start and each piece is written to its own place in it.
    // The .map file holds one byte per piece: 1 = that piece is on the disk.
    let (part, map) = (done.with_extension("part"), done.with_extension("map"));
    for old in fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| *p != part && *p != map) {
        let _ = fs::remove_file(old); // archives of other versions
    }
    let count = rel.size.div_ceil(chunk) as usize;
    let length = |i: usize| chunk.min(rel.size - i as u64 * chunk);
    let kept = fs::metadata(&part).is_ok_and(|m| m.len() == rel.size);
    let mut have = fs::read(&map).unwrap_or_default();
    if !kept || have.len() != count {
        have = vec![0; count];
    }
    if !kept && system::free_space(dir).is_some_and(|f| f < rel.size + 100_000_000) {
        bail!("Not enough space on the drive with your user folder: the download needs {} MB.", (rel.size + 100_000_000) / 1_000_000);
    }
    let out = OpenOptions::new().create(true).write(true).truncate(false).open(&part)?;
    out.set_len(rel.size)?;
    fs::write(&map, &have)?;
    let marks = OpenOptions::new().write(true).open(&map)?;
    let todo: Vec<usize> = (0..count).filter(|&i| have[i] != 1).collect();
    let total = AtomicU64::new((0..count).filter(|&i| have[i] == 1).map(length).sum());
    let (next, stop, whole_only) = (AtomicUsize::new(0), AtomicBool::new(false), AtomicBool::new(false));
    let agent = agent();
    let results: Vec<Result<()>> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..CONNECTIONS)
            .map(|_| {
                s.spawn(|| -> Result<()> {
                    while !stop.load(Ordering::Relaxed) {
                        let Some(&i) = todo.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                        let from = i as u64 * chunk;
                        let piece = Piece { agent: &agent, rel, out: &out, total: &total, stop: &stop, whole_only: &whole_only, job };
                        // only a piece that arrived whole is marked, and only once it is on the disk
                        let got = piece.fill(from, from + length(i)).and_then(|whole| {
                            if whole {
                                out.sync_data()?;
                                marks.seek_write(&[1], i as u64)?;
                            }
                            Ok(())
                        });
                        if got.is_err() {
                            stop.store(true, Ordering::Relaxed);
                        }
                        got?;
                    }
                    Ok(())
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap_or_else(|_| Err(anyhow::anyhow!("The download stopped unexpectedly.")))).collect()
    });
    drop((out, marks));
    job.check()?;
    if whole_only.load(Ordering::Relaxed) {
        // the server does not give out parts: take the file in one piece
        let _ = fs::remove_file(&map);
        let mut res = agent.get(&rel.url).call()?;
        let mut file = File::create(&part)?;
        let mut body = res.body_mut().as_reader();
        let (mut buf, mut at) = (vec![0; 1 << 18], 0);
        loop {
            job.check()?;
            let n = body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            at += n as u64;
            if at > rel.size {
                bail!("The server sent more than the release has. Try again later.");
            }
            file.write_all(&buf[..n])?;
            (job.report)(Stage::Download, at.min(rel.size), rel.size);
        }
    } else {
        results.into_iter().collect::<Result<()>>()?;
    }
    let _ = fs::remove_file(&map);
    if file_sha256(&part)? != rel.sha256 {
        fs::remove_file(&part)?;
        bail!("The download was damaged on the way and has been thrown away. Try again.");
    }
    fs::rename(&part, &done)?;
    Ok(done)
}

/// What one connection needs to fetch a piece.
struct Piece<'a> {
    agent: &'a ureq::Agent,
    rel: &'a Release,
    out: &'a File,
    total: &'a AtomicU64,
    stop: &'a AtomicBool,
    whole_only: &'a AtomicBool,
    job: &'a Job<'a>,
}

impl Piece<'_> {
    /// Writes the bytes `from..to` of the archive. A broken connection goes on where it stopped.
    /// false = given up because another connection failed or the server does not give out parts.
    fn fill(&self, from: u64, to: u64) -> Result<bool> {
        let (mut at, mut failures) = (from, 0);
        while at < to {
            self.job.check()?;
            if self.stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let before = at;
            if let Err(e) = self.fetch(&mut at, to) {
                self.job.check()?;
                failures = if at > before { 0 } else { failures + 1 };
                if failures >= 4 {
                    return Err(e.context("The download stopped. What has arrived is kept; try again to continue."));
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        }
        Ok(true)
    }

    /// One request for the bytes `at..to`; `at` follows what has been written.
    fn fetch(&self, at: &mut u64, to: u64) -> Result<()> {
        let mut res = self.agent.get(&self.rel.url).header("Range", format!("bytes={}-{}", *at, to - 1)).call()?;
        if res.status().as_u16() != 206 {
            self.whole_only.store(true, Ordering::Relaxed);
            self.stop.store(true, Ordering::Relaxed);
            return Ok(());
        }
        let mut body = res.body_mut().as_reader();
        let mut buf = vec![0; 1 << 16];
        while *at < to {
            self.job.check()?;
            let n = body.read(&mut buf)?.min((to - *at) as usize);
            if n == 0 {
                bail!("connection closed early");
            }
            let mut written = 0;
            while written < n {
                written += self.out.seek_write(&buf[written..n], *at + written as u64)?;
            }
            *at += n as u64;
            (self.job.report)(Stage::Download, self.total.fetch_add(n as u64, Ordering::Relaxed) + n as u64, self.rel.size);
        }
        let _ = body.read(&mut buf); // seeing the end lets the connection be used again
        Ok(())
    }
}

/// The newest launcher in any release, when it is newer than this one.
pub fn newer_launcher(all: &[Release], running: &str) -> Option<Launcher> {
    all.iter().filter_map(|r| r.launcher.clone()).max_by_key(|l| numbers(&l.version)).filter(|l| newer(&l.version, running))
}

/// Downloads the new launcher and puts it where `running` is. Windows lets a running program be renamed, not overwritten:
/// the old file stays beside it until the next start.
pub fn replace_launcher(new: &Launcher, running: &Path, job: &Job) -> Result<()> {
    let rel = Release { version: new.version.clone(), url: new.url.clone(), size: new.size, sha256: new.sha256.clone(), date: String::new(), launcher: None };
    let got = download_into(&system::data_dir().join("Update"), &rel, job, CHUNK)?;
    swap(&got, running, &new.sha256)?;
    let _ = fs::remove_file(got);
    Ok(())
}

fn swap(got: &Path, running: &Path, sha256: &str) -> Result<()> {
    let old = running.with_extension("old");
    let _ = fs::remove_file(&old);
    fs::rename(running, &old).context("The folder the app is in does not allow changes. Download the new launcher by hand.")?;
    let placed = fs::copy(got, running).map_err(anyhow::Error::from).and_then(|_| file_sha256(running));
    if !placed.as_ref().is_ok_and(|s| s == sha256) {
        let _ = fs::remove_file(running);
        fs::rename(&old, running)?;
        bail!("The new launcher could not be put in place. The old one is still there.");
    }
    Ok(())
}

/// What the last update left behind.
pub fn tidy_after_update(running: &Path) {
    let _ = fs::remove_file(running.with_extension("old"));
}

/// The numbers of a version, and whether it is the finished one: 1.1 is 1.1.0, and 1.1.2-beta comes before 1.1.2.
fn numbers(v: &str) -> (Vec<u32>, bool) {
    let (main, test) = v.split_once('-').map_or((v, false), |(m, _)| (m, true));
    let mut n: Vec<u32> = main.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    while n.last() == Some(&0) {
        n.pop();
    }
    (n, !test)
}
/// 1.10.0 is newer than 1.9.2.
pub fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("1.10.0", "1.9.2") && newer("1.1.0", "1.0.0") && !newer("1.1.0", "1.1.0") && !newer("1.0.0", "1.1.0"));
        assert!(!newer("1.1.0", "1.1") && !newer("1.1.2-beta", "1.1.2") && newer("1.1.2", "1.1.2-beta") && newer("1.1.3-beta", "1.1.2"));
    }
    #[test]
    fn offers_only_a_newer_labelled_launcher() {
        let asset = |label: &str| {
            format!(
                r#"{{"name":"{LAUNCHER_FILE}","label":"{label}","size":9,"digest":"sha256:{}","browser_download_url":"https://github.com/{REPO}/releases/download/v1/{LAUNCHER_FILE}"}}"#,
                "b".repeat(64)
            )
        };
        let release = |label: &str| {
            let zip = format!(r#"{{"name":"A.7z","size":5,"digest":"sha256:{}","browser_download_url":"https://github.com/{REPO}/releases/download/v1/A.7z"}}"#, "a".repeat(64));
            parse_all(&format!(r#"[{{"tag_name":"v1.1.1","assets":[{zip},{}]}}]"#, asset(label))).unwrap()
        };
        assert_eq!(newer_launcher(&release("Launcher 1.2.0"), "1.1.0").unwrap().version, "1.2.0");
        assert!(newer_launcher(&release("Launcher 1.1.0"), "1.1.0").is_none());
        assert!(newer_launcher(&release(""), "1.0.0").is_none());
    }

    #[test]
    fn swaps_the_file_or_keeps_the_old_one() {
        let dir = std::env::temp_dir().join(format!("adn-swap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (app, got) = (dir.join("app.exe"), dir.join("got"));
        fs::write(&app, "old").unwrap();
        fs::write(&got, "new").unwrap();
        assert!(swap(&got, &app, "wrong").is_err());
        assert_eq!(fs::read_to_string(&app).unwrap(), "old");
        swap(&got, &app, &file_sha256(&got).unwrap()).unwrap();
        assert_eq!(fs::read_to_string(&app).unwrap(), "new");
        tidy_after_update(&app);
        assert!(!app.with_extension("old").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuses_foreign_or_unchecked_downloads() {
        let j = |tag: &str, url: &str, digest: &str| {
            format!(r#"{{"tag_name":"{tag}","published_at":"2026-12-20T10:00:00Z","assets":[{{"name":"app.exe"}},{{"name":"A.7z","size":5,"digest":"{digest}","browser_download_url":"{url}"}}]}}"#)
        };
        let good = format!("https://github.com/{REPO}/releases/download/v1.1.0/A.7z");
        let sum = format!("sha256:{}", "a".repeat(64));
        let list = |l: &[String]| parse_all(&format!("[{}]", l.join(",")));
        let all = list(&[j("v1.0.0", &good, &sum), j("v1.10.0", &good, &sum), j("v1.9.0", &good, &sum), j("v2.0.0", &good, ""), j("v3.0.0", &good, &format!("sha256:{}", "/".repeat(64)))]).unwrap();
        assert_eq!(all.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["1.10.0", "1.9.0", "1.0.0"]);
        assert_eq!(all[0].date, "2026-12-20");
        assert!(list(&[j("v1.1.0", "https://example.com/A.7z", &sum)]).is_err());
        assert!(list(&[]).is_err());
    }

    /// A small web server on this computer: gives out parts, and breaks off one answer in three half way.
    fn serve(data: &'static [u8], parts: bool) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/A.7z", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (nr, stream) in listener.incoming().enumerate() {
                let mut s = stream.unwrap();
                std::thread::spawn(move || {
                    let mut req = Vec::new();
                    let mut byte = [0];
                    while !req.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap_or(0) == 1 {
                        req.push(byte[0]);
                    }
                    let req = String::from_utf8_lossy(&req).to_lowercase();
                    let range = req.split("range: bytes=").nth(1).and_then(|r| r.lines().next()).and_then(|r| r.split_once('-'));
                    let (from, to, status) = match range {
                        Some((a, b)) if parts => (a.parse().unwrap(), b.parse::<usize>().unwrap() + 1, "206 Partial Content"),
                        _ => (0, data.len(), "200 OK"),
                    };
                    let body = &data[from..to];
                    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(if parts && nr % 3 == 0 { &body[..body.len() / 2] } else { body });
                });
            }
        });
        url
    }

    #[test]
    fn downloads_in_pieces_stops_and_resumes() {
        let data: &'static [u8] = (0..300_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect::<Vec<_>>().leak();
        let sha256 = hex(&Sha256::digest(data));
        for (parts, name) in [(true, "parts"), (false, "whole")] {
            let rel = Release { version: "1.0.0".into(), url: serve(data, parts), size: data.len() as u64, sha256: sha256.clone(), date: String::new(), launcher: None };
            let dir = std::env::temp_dir().join(format!("aqua-pieces-{name}-{}", std::process::id()));
            let cancel = AtomicBool::new(false);
            let stop = |_, n: u64, size: u64| {
                if n > size / 2 {
                    cancel.store(true, Ordering::Relaxed);
                }
            };
            assert!(download_into(&dir, &rel, &Job { report: &stop, cancel: &cancel }, 16_384).is_err());
            let again = AtomicBool::new(false);
            let done = download_into(&dir, &rel, &Job { report: &|_, _, _| {}, cancel: &again }, 16_384).unwrap();
            assert_eq!(fs::read(&done).unwrap(), data);
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    /// Needs the internet: takes the newest release, stops half way, goes on and checks the sum.
    /// cargo test --release --lib -- --ignored --nocapture
    #[test]
    #[ignore]
    fn downloads_and_resumes() {
        let rel = all().unwrap().remove(0);
        let dir = std::env::temp_dir().join(format!("aqua-download-{}", std::process::id()));
        let cancel = AtomicBool::new(false);
        let stop = |_, n: u64, size: u64| {
            if n > size / 2 {
                cancel.store(true, Ordering::Relaxed);
            }
        };
        let began = std::time::Instant::now();
        assert!(download_into(&dir, &rel, &Job { report: &stop, cancel: &cancel }, CHUNK).is_err());
        let again = AtomicBool::new(false);
        let done = download_into(&dir, &rel, &Job { report: &|_, _, _| {}, cancel: &again }, CHUNK).unwrap();
        println!("{} MB in {:.1} s", rel.size / 1_000_000, began.elapsed().as_secs_f32());
        assert_eq!(fs::metadata(&done).unwrap().len(), rel.size);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
