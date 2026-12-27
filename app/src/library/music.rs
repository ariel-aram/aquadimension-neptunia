//! The music the mod adds to the game, played straight from the installed files.
//!
//! The mod's sound bank (neptools/sound/SOUND.delta) holds the entry table of the whole bank and the new waves. Waves that
//! come from the game itself stay in data/SOUND.xwb. All music is 48 kHz stereo MS-ADPCM.
use anyhow::{Result, bail, ensure};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::{MMTIME, TIME_SAMPLES};
use windows::core::PSTR;

pub struct Track {
    pub title: &'static str,
    pub place: &'static str,
    wave: u32,
    /// Length in samples. A bank with another length at that number has another wave there.
    samples: u32,
    /// Some sounds are stored quietly, to sit behind the game's own. The player brings them back up.
    gain: f32,
}
impl Track {
    pub fn seconds(&self) -> f32 {
        self.samples as f32 / RATE as f32
    }
}

pub static TRACKS: &[Track] = &[
    Track { title: "Entoxistation", place: "West Wind Valley", wave: 16624, samples: 9_312_000, gain: 1.0 },
    Track { title: "BUKOT Supermax", place: "The prison", wave: 16623, samples: 7_200_000, gain: 1.0 },
    Track { title: "The Embrace", place: "Chapter 6", wave: 16625, samples: 3_122_048, gain: 1.0 },
    Track { title: "Title Waves", place: "Title screen", wave: 16626, samples: 4_608_000, gain: 1.0 },
    Track { title: "Night at Compa's", place: "Chapters 6 and 8", wave: 16728, samples: 1_056_000, gain: 1.0 / 0.35 },
];

pub const BANDS: usize = 24;
const RATE: u32 = 48_000;
const BLOCK: usize = 140; // bytes for both channels
const FRAMES: usize = 128; // samples per channel in a block
const PER_BUFFER: usize = 10; // blocks, 27 ms
const BUFFERS: usize = 6;

/// Where a track's bytes are.
#[derive(Clone, Debug)]
pub struct Source {
    file: PathBuf,
    at: u64,
    blocks: u64,
    gain: f32,
}

fn u32_at(b: &[u8], i: usize) -> u64 {
    u64::from(u32::from_le_bytes(b[i..i + 4].try_into().unwrap()))
}

/// (count, table start, data start, data size)
fn bank(f: &mut File) -> Result<(u64, u64, u64, u64)> {
    let mut h = [0; 52];
    f.read_exact(&mut h)?;
    ensure!(&h[..4] == b"WBND" && u32_at(&h, 4) == 46, "not a sound bank of this game");
    let seg = |i: usize| (u32_at(&h, 12 + i * 8), u32_at(&h, 16 + i * 8));
    let mut c = [0; 8];
    f.seek(SeekFrom::Start(seg(0).0))?;
    f.read_exact(&mut c)?;
    Ok((u32_at(&c, 4), seg(1).0, seg(4).0, seg(4).1))
}

pub fn find(game: &Path, t: &Track) -> Result<Source> {
    let (delta, retail) = (game.join("neptools/sound/SOUND.delta"), game.join("data/SOUND.xwb"));
    let mut d = File::open(&delta)?;
    let (count, table, base, _) = bank(&mut d)?;
    let (_, _, retail_base, retail_size) = bank(&mut File::open(&retail)?)?;
    ensure!(u64::from(t.wave) < count, "this version does not have the track");
    let mut e = [0; 24];
    d.seek(SeekFrom::Start(table + u64::from(t.wave) * 24))?;
    d.read_exact(&mut e)?;
    let (format, at, size) = (u32_at(&e, 4), u32_at(&e, 8), u32_at(&e, 12));
    // MS-ADPCM, two channels, 140-byte blocks. One retail wave says 47999 Hz.
    ensure!(format & 3 == 2 && format >> 2 & 7 == 2 && format >> 23 & 0xff == 48, "unexpected sound format");
    let blocks = size / BLOCK as u64;
    ensure!((blocks * FRAMES as u64).abs_diff(u64::from(t.samples)) < 4096, "this version has another sound there");
    let (file, at) = if at >= retail_size { (delta, base + at - retail_size) } else { (retail, retail_base + at) };
    ensure!(at + size <= file.metadata()?.len(), "the sound bank is cut off");
    Ok(Source { file, at, blocks, gain: t.gain })
}

/// One block to 128 stereo samples.
fn decode(b: &[u8], out: &mut Vec<i16>) {
    const STEP: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
    const COEF: [(i32, i32); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
    let word = |i: usize| i32::from(i16::from_le_bytes([b[i], b[i + 1]]));
    let mut ch = [0, 1].map(|c| (COEF[usize::from(b[c]).min(6)], word(2 + c * 2), word(6 + c * 2), word(10 + c * 2)));
    out.extend([ch[0].3 as i16, ch[1].3 as i16, ch[0].2 as i16, ch[1].2 as i16]);
    for &byte in &b[14..BLOCK] {
        for (c, n) in [byte >> 4, byte & 15].into_iter().enumerate() {
            let (coef, delta, one, two) = &mut ch[c];
            let signed = i32::from(n) - if n > 7 { 16 } else { 0 };
            let s = ((*one * coef.0 + *two * coef.1) / 256 + signed * *delta).clamp(-32768, 32767);
            *two = *one;
            *one = s;
            *delta = (STEP[usize::from(n)] * *delta / 256).max(16);
            out.push(s as i16);
        }
    }
}

/// Loudness of 24 bands, low to high, each 0 to 1.
fn bands(pcm: &[i16]) -> [f32; BANDS] {
    const N: usize = 1024;
    let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
    for i in 0..N.min(pcm.len() / 2) {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
        re[i.reverse_bits() >> (usize::BITS - 10)] = (f32::from(pcm[i * 2]) + f32::from(pcm[i * 2 + 1])) / 65536. * w;
    }
    let mut len = 2;
    while len <= N {
        for k in 0..len / 2 {
            let (s, c) = (-std::f32::consts::TAU * k as f32 / len as f32).sin_cos();
            for i in (k..N).step_by(len) {
                let j = i + len / 2;
                let (x, y) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - x, im[i] - y);
                (re[i], im[i]) = (re[i] + x, im[i] + y);
            }
        }
        len *= 2;
    }
    // 47 Hz to 12 kHz in even musical steps
    let edge = |i: usize| (256f32.powf(i as f32 / BANDS as f32)).max(1.);
    std::array::from_fn(|b| {
        let (lo, hi) = (edge(b) as usize, (edge(b + 1).ceil() as usize).max(edge(b) as usize + 1));
        let peak = (lo..hi).map(|i| re[i].hypot(im[i])).fold(0., f32::max) / (N as f32 / 4.);
        // high notes carry less energy than low ones: lift them a little
        let db = 20. * peak.max(1e-6).log10() + b as f32 * 0.9;
        ((db + 62.) / 50.).clamp(0., 1.)
    })
}

struct Shared {
    stop: AtomicBool,
    paused: AtomicBool,
    ended: AtomicBool,
    repeat: AtomicBool,
    volume: AtomicU32, // percent
    /// Block to jump to, plus one.
    seek: AtomicU64,
    heard: AtomicU64, // samples from the start of the track
    levels: Mutex<[f32; BANDS]>,
}

pub struct Player {
    pub track: usize,
    blocks: u64,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Player {
    pub fn start(game: &Path, track: usize, volume: u32, repeat: bool) -> Result<Self> {
        let source = find(game, &TRACKS[track])?;
        let blocks = source.blocks;
        let shared = Arc::new(Shared {
            stop: false.into(),
            paused: false.into(),
            ended: false.into(),
            repeat: repeat.into(),
            volume: volume.into(),
            seek: 0.into(),
            heard: 0.into(),
            levels: Mutex::new([0.; BANDS]),
        });
        let (s, (tx, rx)) = (shared.clone(), std::sync::mpsc::channel());
        let thread = std::thread::spawn(move || {
            if let Err(e) = play(&source, &s, &tx) {
                crate::system::log(&format!("music: {e}"));
                let _ = tx.send(Err(e));
                s.ended.store(true, Relaxed);
            }
        });
        rx.recv().unwrap_or_else(|_| bail!("no sound"))?;
        Ok(Player { track, blocks, shared, thread: Some(thread) })
    }
    pub fn pause(&self, on: bool) {
        self.shared.paused.store(on, Relaxed);
    }
    pub fn paused(&self) -> bool {
        self.shared.paused.load(Relaxed)
    }
    pub fn ended(&self) -> bool {
        self.shared.ended.load(Relaxed)
    }
    pub fn volume(&self, percent: u32) {
        self.shared.volume.store(percent, Relaxed);
    }
    pub fn repeat(&self, on: bool) {
        self.shared.repeat.store(on, Relaxed);
    }
    /// 0 to 1.
    pub fn seek(&self, to: f32) {
        let block = (to.clamp(0., 0.999) * self.blocks as f32) as u64;
        self.shared.heard.store(block * FRAMES as u64, Relaxed);
        self.shared.seek.store(block + 1, Relaxed);
    }
    pub fn seconds(&self) -> f32 {
        self.shared.heard.load(Relaxed) as f32 / RATE as f32
    }
    pub fn length(&self) -> f32 {
        (self.blocks * FRAMES as u64) as f32 / RATE as f32
    }
    pub fn levels(&self) -> [f32; BANDS] {
        if self.paused() { [0.; BANDS] } else { *self.shared.levels.lock().unwrap() }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join(); // the files are closed when this returns, so the mod can be removed
        }
    }
}

/// The Windows sound output. Closes itself.
struct Out(HWAVEOUT);
impl Drop for Out {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.0);
            waveOutClose(self.0);
        }
    }
}

fn play(src: &Source, s: &Shared, ready: &std::sync::mpsc::Sender<Result<()>>) -> Result<()> {
    let mut f = File::open(&src.file)?;
    let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
    let head = size_of::<WAVEHDR>() as u32;
    // Buffers are declared before the output, so they outlive it.
    let mut pcm: Vec<Vec<i16>> = (0..BUFFERS).map(|_| Vec::with_capacity(PER_BUFFER * FRAMES * 2)).collect();
    let mut heads: Vec<WAVEHDR> = vec![WAVEHDR::default(); BUFFERS];
    let mut h = HWAVEOUT::default();
    if unsafe { waveOutOpen(Some(&mut h), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) } != 0 {
        bail!("Windows has no sound output to play on.");
    }
    let out = Out(h);
    let _ = ready.send(Ok(()));
    let (mut block, mut written) = (0u64, 0u64);
    // When each buffer starts on the output's clock, where that is in the track, and how loud it is.
    let mut marks: VecDeque<(u64, u64, [f32; BANDS])> = VecDeque::new();
    let (mut raw, mut paused) = (vec![0; BLOCK * PER_BUFFER], false);
    while !s.stop.load(Relaxed) {
        let to = s.seek.swap(0, Relaxed);
        if to > 0 {
            unsafe { waveOutReset(out.0) }; // hands all buffers back and sets its clock to zero
            (block, written) = (to - 1, 0);
            marks.clear();
            if paused {
                unsafe { waveOutPause(out.0) };
            }
        }
        if s.paused.load(Relaxed) != paused {
            paused = !paused;
            unsafe { if paused { waveOutPause(out.0) } else { waveOutRestart(out.0) } };
        }
        let mut waiting = 0;
        for i in 0..BUFFERS {
            let hd = &raw mut heads[i];
            let free = unsafe { (*hd).dwUser == 0 || (*hd).dwFlags & WHDR_DONE != 0 };
            if !free {
                waiting += 1;
                continue;
            }
            if block >= src.blocks && s.repeat.load(Relaxed) {
                block = 0;
            }
            if block >= src.blocks || paused {
                continue;
            }
            let n = (src.blocks - block).min(PER_BUFFER as u64) as usize;
            f.seek(SeekFrom::Start(src.at + block * BLOCK as u64))?;
            f.read_exact(&mut raw[..n * BLOCK])?;
            let p = &mut pcm[i];
            p.clear();
            raw[..n * BLOCK].as_chunks::<BLOCK>().0.iter().for_each(|b| decode(b, p));
            if src.gain != 1.0 {
                p.iter_mut().for_each(|x| *x = (f32::from(*x) * src.gain) as i16);
            }
            marks.push_back((written, block * FRAMES as u64, bands(p)));
            let v = (s.volume.load(Relaxed) as f32 / 100.).powi(2);
            p.iter_mut().for_each(|x| *x = (f32::from(*x) * v) as i16);
            unsafe {
                if (*hd).dwUser != 0 {
                    waveOutUnprepareHeader(out.0, hd, head);
                }
                *hd = WAVEHDR { lpData: PSTR(p.as_mut_ptr().cast()), dwBufferLength: p.len() as u32 * 2, dwUser: 1, ..Default::default() };
                waveOutPrepareHeader(out.0, hd, head);
                if waveOutWrite(out.0, hd, head) != 0 {
                    bail!("The sound output stopped.");
                }
            }
            waiting += 1;
            block += n as u64;
            written += (n * FRAMES) as u64;
        }
        let mut t = MMTIME { wType: TIME_SAMPLES, ..Default::default() };
        unsafe { waveOutGetPosition(out.0, &mut t, size_of::<MMTIME>() as u32) };
        if t.wType == TIME_SAMPLES && s.seek.load(Relaxed) == 0 {
            let now = u64::from(unsafe { t.u.sample });
            while marks.len() > 1 && marks[1].0 <= now {
                marks.pop_front();
            }
            if let Some((start, at, l)) = marks.front() {
                s.heard.store(at + now.saturating_sub(*start).min((PER_BUFFER * FRAMES) as u64), Relaxed);
                *s.levels.lock().unwrap() = *l;
            }
        }
        if waiting == 0 && block >= src.blocks {
            s.ended.store(true, Relaxed);
            *s.levels.lock().unwrap() = [0.; BANDS];
            // stays here for a jump back, or until it is dropped
            while !s.stop.load(Relaxed) && s.seek.load(Relaxed) == 0 {
                std::thread::sleep(Duration::from_millis(20));
            }
            s.ended.store(false, Relaxed);
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

/// The first seconds of a track as 16-bit stereo, for tests.
pub fn samples(game: &Path, track: usize, seconds: u64) -> Result<Vec<i16>> {
    let s = find(game, &TRACKS[track])?;
    let mut f = File::open(&s.file)?;
    f.seek(SeekFrom::Start(s.at))?;
    let mut raw = vec![0; (seconds * u64::from(RATE) / FRAMES as u64).min(s.blocks) as usize * BLOCK];
    f.read_exact(&mut raw)?;
    let mut out = Vec::new();
    raw.as_chunks::<BLOCK>().0.iter().for_each(|b| decode(b, &mut out));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pure_note_lands_in_one_place() {
        let note = |hz: f32| -> Vec<i16> { (0..1280).flat_map(|i| [((i as f32 * hz / 48000. * std::f32::consts::TAU).sin() * 20000.) as i16; 2]).collect() };
        let top = |hz| bands(&note(hz)).iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert!(top(100.) < top(1000.) && top(1000.) < top(8000.));
        assert_eq!(bands(&vec![0; 2560]), [0.; BANDS]);
    }
    #[test]
    fn silence_decodes_to_silence() {
        let (mut b, mut out) = ([0u8; BLOCK], Vec::new());
        (b[2], b[4]) = (16, 16);
        decode(&b, &mut out);
        assert_eq!(out, vec![0; FRAMES * 2]);
    }
}
