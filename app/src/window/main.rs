#![windows_subsystem = "windows"]
//! The window. All work on the game folder is in the library part.
mod checks;
mod help;
mod mark;
mod nepedia_page;
mod play;
mod player;
mod saves_page;
mod session;
mod settings_page;
mod tank;
mod theme;
mod ui;

use anyhow::Result;
use aquadimension_neptunia::{
    APP_NAME, CANCELLED, Job, MOD_NAME, REPO, Stage, diagnose, discord, game, install, logs, music, nepedia, profiles, recording, release, saves, settings, story, system, verify,
};
use game::Game;
use gpui::{
    App, AppContext, AsyncApp, Bounds, ClickEvent, ClipboardItem, Context, FocusHandle, IntoElement, KeyBinding, PathPromptOptions, QuitMode, Render, SharedString, TaskExt, TitlebarOptions,
    WeakEntity, Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};
use settings::{OPTIONS, PRESETS, Settings};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use ui::*;

actions!(aqua, [Next, Previous]);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Play,
    Music,
    Saves,
    Nepedia,
    Settings,
    Checks,
    Help,
}

struct Busy {
    what: &'static str,
    progress: Arc<Mutex<(Stage, u64, u64)>>,
    cancel: Arc<AtomicBool>,
    done: mpsc::Receiver<Result<String>>,
}

/// Settings and saves are part of what an install or a repair reads and writes.
const WAIT: &str = "Wait until the current work is finished.";

enum Note {
    Good(String),
    Bad(String),
}

/// What the Saves, Nepedia and Help pages show from the disk. Reading it takes a tenth of a second or more, far too long to do while drawing.
#[derive(Default)]
struct OnDisk {
    /// The save slots and whether each can be loaded.
    slots: Vec<saves::Slot>,
    /// The library in the game's folder, and how many slots each one has.
    library: usize,
    counts: [usize; 3],
    /// What the player has seen of the story.
    seen: story::Events,
    /// Each copy of the saves and what it holds.
    copies: Vec<(PathBuf, profiles::Copied)>,
    logs: Option<PathBuf>,
    backups: Option<PathBuf>,
}

struct AppView {
    focus: FocusHandle,
    page: Page,
    /// None until it has been read for the first time.
    on_disk: Option<OnDisk>,
    /// Something may have changed on the disk since `on_disk` was read.
    stale: bool,
    pc: system::Pc,
    game: Option<Game>,
    settings: Settings,
    /// Published versions, newest first.
    releases: Option<Result<Vec<release::Release>, String>>,
    show_versions: bool,
    /// The new launcher is on its way.
    updating: bool,
    /// An older version waiting for a yes.
    go_back: Option<release::Release>,
    choices: system::Choices,
    music: Option<music::Player>,
    /// Tracks the installed version has.
    tracks: Vec<usize>,
    levels: [f32; music::BANDS],
    /// Since when the game runs, and when that was last looked up.
    playing: Option<Instant>,
    asked: Instant,
    busy: Option<Busy>,
    note: Option<Note>,
    confirm_remove: bool,
    /// A save copy waiting for a yes.
    confirm_restore: Option<PathBuf>,
    /// Every copy is listed, not only the newest.
    all_copies: bool,
    /// The slot whose choices are open.
    open_slot: Option<String>,
    /// The part of the Nepedia that is open.
    section: usize,
    /// None before the first check, and an empty list while one runs.
    checks: Option<Vec<diagnose::Item>>,
    /// What the last look at the installed files found.
    verified: Arc<Mutex<Option<verify::Report>>>,
    /// The window is back after a game.
    after: bool,
    /// The Discord status and what it says.
    status: Option<(bool, String, discord::Status)>,
    /// Water height now, 0 to 1.
    level: f32,
    /// Seconds the water has moved. It stands still when nothing happens.
    clock: f32,
    last: Instant,
}

impl AppView {
    fn new(start: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let root = start.filter(|p| p.join(game::EXE).is_file()).or_else(|| game::find().into_iter().next());
        let mut me = AppView {
            focus: cx.focus_handle(),
            page: Page::Play,
            on_disk: None,
            stale: true,
            pc: system::pc(),
            game: None,
            settings: Settings::default(),
            releases: None,
            show_versions: false,
            updating: false,
            go_back: None,
            choices: system::choices(),
            music: None,
            tracks: vec![],
            levels: [0.; music::BANDS],
            playing: None,
            asked: Instant::now(),
            busy: None,
            note: None,
            confirm_remove: false,
            confirm_restore: None,
            all_copies: false,
            open_slot: None,
            section: 0,
            checks: None,
            verified: Arc::default(),
            after: false,
            status: None,
            level: 0.0,
            clock: 3.0,
            last: Instant::now(),
        };
        if let Some(r) = root {
            me.look_at(&r);
        }
        theme::choose(me.choices.theme);
        me.level = me.target();
        me.check_release(cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let Ok(moving) = this.update(cx, |me, cx| me.tick(cx)) else { return };
                // 30 pictures a second while something moves, otherwise nothing is drawn at all
                cx.background_executor().timer(Duration::from_millis(if moving { 33 } else { 150 })).await;
            }
        })
        .detach();
        me
    }

    /// The window opened again after a game.
    fn came_back(&mut self, after: Option<u64>, no_start: bool) {
        if no_start {
            self.note = Some(Note::Bad("The game did not start.".into()));
            return;
        }
        let Some(secs) = after else { return };
        self.after = true;
        let damaged = self.game.as_ref().is_some_and(|g| g.saves_checked().iter().any(|s| !s.1));
        self.note = Some(if damaged {
            Note::Bad("A save slot is damaged. The Saves page can bring it back.".into())
        } else if secs < 45 {
            Note::Bad("The game closed again after a short time. If it crashed, gather the logs.".into())
        } else {
            Note::Good(format!("You played for {} minutes.", secs.div_ceil(60)))
        });
    }

    fn look_at(&mut self, root: &Path) {
        self.stale = true;
        self.game = game::inspect(root);
        if self.game.is_some() {
            game::remember(root);
        }
        self.settings = Settings::load(root);
        self.tracks = (0..music::TRACKS.len()).filter(|i| self.game.is_some() && music::find(root, &music::TRACKS[*i]).is_ok()).collect();
    }

    fn refresh(&mut self) {
        if let Some(root) = self.game.as_ref().map(|g| g.root.clone()) {
            self.look_at(&root);
        }
    }

    fn check_release(&mut self, cx: &mut Context<Self>) {
        self.releases = None;
        let task = cx.background_spawn(async { release::all().map_err(|e| e.to_string()) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                me.releases = Some(r);
                cx.notify();
            });
        })
        .detach();
    }

    fn latest(&self) -> Option<&release::Release> {
        self.releases.as_ref()?.as_ref().ok()?.first()
    }

    /// The Discord status follows what the player is doing.
    fn show_status(&mut self) {
        let playing = self.playing.is_some();
        let version = self.game.as_ref().and_then(|g| g.installed.as_ref()).map_or_else(String::new, |i| i.version.clone());
        if self.choices.discord == 0 {
            self.status = None;
        } else if !self.status.as_ref().is_some_and(|s| s.0 == playing && s.1 == version) {
            let root = self.game.as_ref().map(|g| g.root.clone()).unwrap_or_default();
            self.status = session::status(root, version.clone(), playing).map(|s| (playing, version, s));
        }
    }

    /// Notices the game starting and closing.
    fn watch_game(&mut self, cx: &mut Context<Self>) {
        if self.asked.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.asked = Instant::now();
        self.show_status();
        match (system::is_running(game::EXE), self.playing) {
            (true, None) => {
                self.playing = Some(Instant::now());
                self.note = None;
                self.confirm_remove = false;
                self.go_back = None;
                if let Some(m) = &self.music {
                    m.pause(true);
                }
                cx.notify();
            }
            (false, Some(since)) => {
                self.playing = None;
                if since.elapsed() < Duration::from_secs(45) {
                    let tip = if self.settings.knows(&OPTIONS[0]) { "try Safe start on the Settings page" } else { "the Help page has the mod's logs" };
                    self.note = Some(Note::Bad(format!("The game closed again after a short time. If it crashed, {tip}.")));
                }
                self.refresh(); // the first start changes files
                cx.notify();
            }
            _ => {}
        }
    }

    fn target(&self) -> f32 {
        let installed = self.game.as_ref().is_some_and(|g| g.installed.is_some());
        match &self.busy {
            Some(b) if b.what == "Removing" => tank::LOW,
            Some(b) if !installed => tank::LOW + (tank::WET - tank::LOW) * share(&b.progress.lock().unwrap()),
            _ if installed => tank::WET,
            _ => tank::DRY,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(b) = &self.busy {
            let end = match b.done.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("The work stopped unexpectedly."))),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(r) = end {
                self.busy = None;
                self.refresh();
                self.note = match r {
                    Ok(s) => Some(Note::Good(s)),
                    Err(e) if e.to_string() == CANCELLED => None,
                    Err(e) => {
                        system::log(&format!("{e:#}"));
                        Some(Note::Bad(e.to_string()))
                    }
                };
                cx.notify();
            }
        }
        self.watch_game(cx);
        self.tick_music(cx);
        if self.stale && matches!(self.page, Page::Saves | Page::Nepedia | Page::Help) {
            self.read_disk(cx);
        }
        let gap = self.target() - self.level;
        self.level = if gap.abs() < 0.002 { self.target() } else { self.level + gap * 0.09 };
        let moving = self.busy.is_some() || gap.abs() >= 0.002 || self.music.as_ref().is_some_and(|m| !m.paused()) || self.levels.iter().any(|l| *l > 0.);
        let now = Instant::now();
        if moving {
            self.clock += (now - self.last).as_secs_f32().min(0.1);
            cx.notify();
        }
        self.last = now;
        moving
    }

    /// Runs work off the window's thread.
    fn run(&mut self, what: &'static str, cx: &mut Context<Self>, work: impl FnOnce(&Game, &Job) -> Result<String> + Send + 'static) {
        let (Some(game), None) = (self.game.clone(), &self.busy) else { return };
        if self.updating {
            // the app closes when its update is in place, and would cut this off
            self.note = Some(Note::Bad("The launcher is being updated. It starts again in a moment.".into()));
            return cx.notify();
        }
        self.music = None; // lets go of the sound files
        let (progress, cancel) = (Arc::new(Mutex::new((Stage::Download, 0, 0))), Arc::new(AtomicBool::new(false)));
        let (tx, done) = mpsc::channel();
        let (p, c) = (progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let report = |s, n, all| *p.lock().unwrap() = (s, n, all);
            let _ = tx.send(work(&game, &Job { report: &report, cancel: &c }));
        });
        self.note = None;
        self.confirm_remove = false;
        self.go_back = None;
        self.show_versions = false;
        self.busy = Some(Busy { what, progress, cancel, done });
        cx.notify();
    }

    fn launcher_update(&self) -> Option<release::Launcher> {
        release::newer_launcher(self.releases.as_ref()?.as_ref().ok()?, env!("CARGO_PKG_VERSION"))
    }

    /// Replaces this program with the newer one and starts that.
    fn update_launcher(&mut self, new: release::Launcher, cx: &mut Context<Self>) {
        if self.updating || self.busy.is_some() {
            return;
        }
        self.updating = true;
        self.note = None;
        let task = cx.background_spawn(async move {
            let me = std::env::current_exe()?;
            let (report, cancel) = (|_, _, _| {}, AtomicBool::new(false));
            release::replace_launcher(&new, &me, &Job { report: &report, cancel: &cancel })?;
            std::process::Command::new(&me).spawn()?;
            anyhow::Ok(())
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                me.updating = false;
                match r {
                    Ok(()) => cx.quit(),
                    Err(e) => me.note = Some(Note::Bad(e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn install_release(&mut self, rel: release::Release, cx: &mut Context<Self>) {
        self.run("Installing", cx, move |g, job| {
            let archive = release::download(&rel, job)?;
            install::install(g, &archive, job)?;
            let _ = std::fs::remove_file(archive);
            Ok(format!("Version {} is installed. The first start takes a little longer.", rel.version))
        });
    }

    fn install_file(&mut self, cx: &mut Context<Self>) {
        self.pick(cx, false, "Choose Aquadimension Neptunia.7z", |me, path, cx| {
            me.run("Installing", cx, move |g, job| {
                install::install(g, &path, job)?;
                Ok("The mod is installed. The first start takes a little longer.".into())
            })
        });
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        self.run("Removing", cx, |g, job| {
            let left = install::remove(g, job)?;
            Ok(if left.is_empty() {
                "The mod is removed. Your game is back to the original.".into()
            } else {
                format!("The mod is removed. {} or more files that belong to other mods were left in place.", left.len())
            })
        });
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        self.pick(cx, true, "Choose the folder with NeptuniaReBirth1.exe", |me, path, _| {
            if me.busy.is_some() {
                me.note = Some(Note::Bad(WAIT.into())); // work began while the choice was open
            } else if path.join(game::EXE).is_file() {
                // nothing that was said or asked about the old folder holds for this one
                me.note = None;
                me.confirm_remove = false;
                me.go_back = None;
                me.after = false;
                me.checks = None;
                me.status = None;
                me.music = None;
                me.look_at(&path);
                *me.verified.lock().unwrap() = None;
            } else {
                me.note = Some(Note::Bad(format!("{} is not in that folder. Choose the folder the game is installed in.", game::EXE)));
            }
        });
    }

    fn pick(&mut self, cx: &mut Context<Self>, folder: bool, title: &'static str, then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: !folder, directories: folder, multiple: false, prompt: Some(title.into()) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(p) = paths.into_iter().next()
            {
                let _ = this.update(cx, |me, cx| {
                    then(me, p, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Settings)) {
        self.note = Some(if self.busy.is_some() {
            Note::Bad(WAIT.into())
        } else if system::is_running(game::EXE) {
            Note::Bad("Close the game first. It would overwrite the change.".into())
        } else {
            f(&mut self.settings);
            match self.settings.save() {
                Ok(()) => Note::Good("Saved. The game uses it from its next start.".into()),
                Err(e) => {
                    self.refresh();
                    Note::Bad(format!("The setting could not be saved: {e}"))
                }
            }
        });
        cx.notify();
    }

    fn update_ready(&self) -> bool {
        let (Some(r), Some(i)) = (self.latest(), self.game.as_ref().and_then(|g| g.installed.as_ref())) else { return false };
        release::newer(&r.version, &i.version) || (r.version == i.version && !i.archive.is_empty() && i.archive != r.sha256)
    }
}

/// One number for the whole job. The parts are weighted by how long they take.
fn share(&(stage, n, all): &(Stage, u64, u64)) -> f32 {
    let x = if all == 0 { 0.0 } else { n as f32 / all as f32 };
    match stage {
        Stage::Download => x * 0.5,
        Stage::Unpack => 0.5 + x * 0.42,
        Stage::Copy => 0.92 + x * 0.08,
        Stage::Remove | Stage::Verify => x,
    }
}
fn holds(b: &Busy) -> bool {
    b.what == "Removing" || matches!(b.progress.lock().unwrap().0, Stage::Copy | Stage::Remove)
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = match &self.busy {
            Some(b) if b.what == "Removing" => Some(("Draining".to_string(), "This can take a minute".to_string())),
            Some(b) => {
                let p = *b.progress.lock().unwrap();
                let what = match p.0 {
                    Stage::Download if p.2 == 0 => "Checking".to_string(),
                    Stage::Download => format!("Downloading, {} of {} MB", p.1 / 1_000_000, p.2 / 1_000_000),
                    Stage::Unpack => "Unpacking and checking".into(),
                    Stage::Verify => "Checking the installed files".into(),
                    Stage::Remove => "Taking out the newer version".into(),
                    _ => "Copying into the game".into(),
                };
                let done = if p.0 == Stage::Remove { 0.92 } else { share(&p) };
                Some((format!("{} %", (done * 100.0) as u32), what))
            }
            None => self.game.as_ref().and_then(|g| g.installed.as_ref()).map(|i| (i.version.clone(), "installed".to_string())),
        };
        let tab = |id, label, page: Page| {
            nav(
                id,
                label,
                self.page == page,
                cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                    me.page = page;
                    me.stale = true;
                    me.note = None;
                    me.confirm_remove = false;
                    me.go_back = None;
                    me.confirm_restore = None;
                    me.all_copies = false;
                    me.open_slot = None;
                    if page == Page::Checks && me.checks.is_none() {
                        me.check_pc(cx);
                    }
                    cx.notify();
                }),
            )
        };
        let tabs = div()
            .flex()
            .gap_5()
            .child(tab("play-tab", "Play", Page::Play))
            .child(tab("music-tab", "Music", Page::Music))
            .child(tab("saves-tab", "Saves", Page::Saves))
            .child(tab("nepedia-tab", "Nepedia", Page::Nepedia))
            .child(tab("settings", "Settings", Page::Settings))
            .child(tab("checks-tab", "Check", Page::Checks))
            .child(tab("help", "Help", Page::Help));
        let content = match self.page {
            Page::Play => self.play_page(cx).into_any_element(),
            Page::Music => self.music_page(cx).into_any_element(),
            Page::Saves => self.saves_page(cx).into_any_element(),
            Page::Nepedia => self.nepedia_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
            Page::Checks => self.checks_page(cx).into_any_element(),
            Page::Help => self.help_page(cx).into_any_element(),
        };
        let note = self.note.as_ref().map(|n| match n {
            Note::Good(s) => notice(s.clone(), false),
            Note::Bad(s) => notice(s.clone(), true),
        });
        shell()
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Next, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, w, cx| w.focus_prev(cx)))
            .child(tank::tank(self.level, self.clock, caption))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(div().flex().items_center().justify_between().pl_10().child(tabs).child(window_buttons()))
                    .child(div().id(("page", self.page as usize)).flex_1().min_h_0().overflow_y_scroll().px_10().pt_6().pb_8().child(content))
                    .children(note),
            )
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(root) = args.iter().position(|a| a == "--watch").and_then(|i| args.get(i + 1)) {
        std::panic::set_hook(Box::new(|p| system::log(&format!("crash while waiting for the game: {p}"))));
        return session::watch(Path::new(root));
    }
    let after: Option<u64> = args.iter().position(|a| a == "--after").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
    let no_start = args.iter().any(|a| a == "--no-start");
    let start = args.iter().position(|a| a == "--game").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    std::panic::set_hook(Box::new(|p| system::log(&format!("crash: {p}"))));
    if let Ok(me) = std::env::current_exe() {
        release::tidy_after_update(&me);
    }
    gpui_platform::application().with_quit_mode(QuitMode::LastWindowClosed).run(move |cx: &mut App| {
        cx.bind_keys([KeyBinding::new("tab", Next, None), KeyBinding::new("shift-tab", Previous, None)]);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1060.), px(680.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some(APP_NAME.into()), appears_transparent: true, ..Default::default() }),
            window_min_size: Some(size(px(960.), px(600.))),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| {
                let mut me = AppView::new(start, cx);
                me.came_back(after, no_start);
                me.show_status();
                me
            });
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            let v = view.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                // A download may be cut short, moving files may not.
                v.update(cx, |me, cx| {
                    let hold = me.busy.as_ref().is_some_and(holds);
                    if hold {
                        me.note = Some(Note::Bad("Wait until the files are in place, then close the app.".into()));
                        cx.notify();
                    } else if let Some(b) = &me.busy {
                        b.cancel.store(true, Ordering::Relaxed);
                    }
                    !hold
                })
                .unwrap_or(true)
            });
            view
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
