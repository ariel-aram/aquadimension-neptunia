//! The few things only Windows can tell us.
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIDevice, IDXGIFactory1};
use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Interface, PCWSTR, w};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

#[derive(Clone, Debug, Default)]
pub struct Pc {
    pub gpu: String,
    /// Dedicated graphics memory in MB.
    pub vram: u64,
    pub screen: (u32, u32),
    pub hertz: u32,
}

#[derive(Clone, Debug)]
pub struct Chip {
    pub name: String,
    /// Dedicated memory in MB.
    pub memory: u64,
    pub driver: String,
}

/// "32.0.15.6603", and for NVIDIA also the number the maker uses: 566.03.
fn driver_name(v: i64, nvidia: bool) -> String {
    let part = |n: u32| (v >> (n * 16)) & 0xffff;
    let full = format!("{}.{}.{}.{}", part(3), part(2), part(1), part(0));
    let last = format!("{:02}{:04}", part(1), part(0));
    let maker = &last[last.len() - 5..];
    if nvidia { format!("{full} ({}.{})", &maker[..3], &maker[3..]) } else { full }
}

/// The graphics chips Windows knows, without its software one.
pub fn chips() -> Vec<Chip> {
    let mut all = vec![];
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut i = 0;
            while let Ok(adapter) = factory.EnumAdapters1(i) {
                i += 1;
                let Ok(d) = adapter.GetDesc1() else { continue };
                if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                all.push(Chip {
                    name: String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string(),
                    memory: d.DedicatedVideoMemory as u64 / 1_048_576,
                    driver: adapter.CheckInterfaceSupport(&IDXGIDevice::IID).map_or_else(|_| "unknown".into(), |v| driver_name(v, d.VendorId == 0x10de)),
                });
            }
        }
    }
    all
}

/// "Windows 11 (build 26300)". Windows 11 still calls itself 10 in the registry.
pub fn windows_version() -> String {
    let build = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").and_then(|k| k.get_value::<String, _>("CurrentBuildNumber")).unwrap_or_default();
    let n: u32 = build.parse().unwrap_or(0);
    format!("Windows {} (build {build})", if n >= 22000 { "11" } else { "10" })
}

pub fn pc() -> Pc {
    let mut pc = Pc::default();
    for c in chips() {
        if pc.gpu.is_empty() || c.memory > pc.vram {
            (pc.gpu, pc.vram) = (c.name, c.memory);
        }
    }
    unsafe {
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        if EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode).as_bool() {
            pc.screen = (mode.dmPelsWidth, mode.dmPelsHeight);
            pc.hertz = mode.dmDisplayFrequency;
        }
    }
    pc
}

pub fn is_running(exe: &str) -> bool {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more && !found {
            let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            found = String::from_utf16_lossy(&e.szExeFile[..end]).eq_ignore_ascii_case(exe);
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

pub fn free_space(dir: &Path) -> Option<u64> {
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None).ok()? };
    Some(free)
}

/// Opens a file, folder or web page with whatever Windows uses for it.
///
/// Never on the window's own thread: ShellExecuteW handles window messages while it waits, so the app is entered again in
/// the middle of a click and stops ("RefCell already borrowed").
pub fn open(target: &str) {
    let (name, target) = (target.to_string(), HSTRING::from(target));
    std::thread::spawn(move || {
        if unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL).0 as isize } <= 32 {
            log(&format!("Windows could not open {name}"));
        }
    });
}

pub fn start_game(exe: &Path) -> bool {
    let dir = HSTRING::from(exe.parent().unwrap_or(exe));
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(exe), None, &dir, SW_SHOWNORMAL).0 as isize > 32 }
}

/// Starts this app again with administrator rights. False when the player said no.
pub fn restart_as_admin(game: &Path) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    // a backslash before the closing quote would be read as part of the path: D:\ is written D:\\
    let folder = game.display().to_string();
    let end = if folder.ends_with('\\') { "\\" } else { "" };
    let args = HSTRING::from(format!("--game \"{folder}{end}\""));
    // on another thread and waited for: a plain wait leaves the window's messages alone, see open()
    let me = HSTRING::from(me.as_path());
    std::thread::spawn(move || unsafe { ShellExecuteW(None, w!("runas"), &me, &args, None, SW_SHOWNORMAL).0 as isize > 32 }).join().unwrap_or(false)
}

/// The app's own folder: downloads, save backups, log.
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join(crate::MOD_NAME)
}

/// What the player chose in this app itself.
#[derive(Clone, Copy)]
pub struct Choices {
    pub theme: usize,
    pub volume: u32,
    pub repeat: bool,
    /// What Discord shows: 0 nothing, 1 the mod's name only, 2 also the place, the air and the chapter.
    pub discord: u32,
    pub nepedia: bool,
}
pub fn choices() -> Choices {
    let s = std::fs::read_to_string(data_dir().join("app.txt")).unwrap_or_default();
    let n = |key: &str, or: u32| s.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.trim().parse().ok()).unwrap_or(or);
    Choices { theme: n("theme=", 0) as usize, volume: n("volume=", 60).min(100), repeat: n("repeat=", 0) == 1, discord: n("discord=", 1).min(2), nepedia: n("nepedia=", 0) == 1 }
}
pub fn keep(c: Choices) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("app.txt"), format!("theme={}\nvolume={}\nrepeat={}\ndiscord={}\nnepedia={}\n", c.theme, c.volume, u32::from(c.repeat), c.discord, u32::from(c.nepedia)));
}

pub fn log(text: &str) {
    use std::io::Write;
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("app.log");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::rename(&file, dir.join("app.old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "[{secs}] {text}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_drivers_like_their_makers() {
        let v = (32i64 << 48) | (15 << 16) | 6603;
        assert_eq!(super::driver_name(v, true), "32.0.15.6603 (566.03)");
        assert_eq!(super::driver_name(v, false), "32.0.15.6603");
    }
}
