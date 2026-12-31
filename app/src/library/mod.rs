//! Everything the app does to a game folder. No user interface in here, so it can be tested on its own.
pub mod diagnose;
pub mod discord;
pub mod game;
pub mod install;
pub mod logs;
pub mod music;
pub mod nepedia;
pub mod profiles;
pub mod recording;
pub mod release;
pub mod saves;
pub mod settings;
pub mod story;
pub mod system;
pub mod verify;

pub const MOD_NAME: &str = "Aquadimension Neptunia";
/// What this app is called, so it is not taken for the mod.
pub const APP_NAME: &str = "Aquadimension Neptunia Launcher";
pub const REPO: &str = "ariel-aram/aquadimension-neptunia";

/// What a long job tells the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Download,
    Unpack,
    Copy,
    Remove,
    Verify,
}

pub struct Job<'a> {
    pub report: &'a (dyn Fn(Stage, u64, u64) + Sync),
    pub cancel: &'a std::sync::atomic::AtomicBool,
}

impl Job<'_> {
    pub fn check(&self) -> anyhow::Result<()> {
        if self.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            anyhow::bail!(CANCELLED);
        }
        Ok(())
    }
}
pub const CANCELLED: &str = "Cancelled.";
