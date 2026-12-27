//! The Help page: logs, save copies and licences.
use super::*;

impl AppView {
    /// Reads off the window's thread what the Help page shows. What was read before stays up meanwhile.
    pub(super) fn read_disk(&mut self, cx: &mut Context<Self>) {
        self.stale = false;
        let game = self.game.clone();
        let task = cx.background_spawn(async move {
            OnDisk {
                slots: game.as_ref().map(|g| g.saves_checked()).unwrap_or_default(),
                copies: saves::copies(),
                logs: game.map(|g| g.root.join("Underwater").join("Logs")).filter(|d| d.is_dir()),
                backups: Some(system::data_dir().join("Save backups")).filter(|d| d.is_dir()),
            }
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let read = task.await;
            let _ = this.update(cx, |me, cx| {
                me.on_disk = Some(read);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn gather_logs(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.game.clone() else { return };
        self.note = Some(Note::Good("Gathering the logs...".into()));
        let task = cx.background_spawn(async move { logs::gather(&game).map_err(|e| e.to_string()) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                me.note = Some(match r {
                    Ok(zip) => {
                        if let Some(dir) = zip.parent() {
                            system::open(&dir.display().to_string());
                        }
                        Note::Good(format!("The logs are on your desktop: {}", zip.file_name().unwrap_or_default().to_string_lossy()))
                    }
                    Err(e) => Note::Bad(e),
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Changes save files. Never while the game runs.
    pub(super) fn saves_job(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Path) -> Result<String>) {
        self.confirm_restore = None;
        self.note = Some(match game::saves_dir() {
            _ if system::is_running(game::EXE) => Note::Bad("Close the game first.".into()),
            None => Note::Bad("The save folder was not found.".into()),
            Some(dir) => match work(&dir) {
                Ok(s) => Note::Good(s),
                Err(e) => Note::Bad(format!("{e:#}")),
            },
        });
        self.stale = true;
        cx.notify();
    }

    pub(super) fn save_rows(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut rows = div().flex().flex_col();
        let Some(OnDisk { slots, copies, .. }) = &self.on_disk else {
            return rows.child(body("Checking your saves..."));
        };
        let damaged: Vec<String> = slots.iter().filter(|s| !s.1).map(|s| saves::title(&s.0)).collect();
        let about =
            if damaged.is_empty() { format!("{} save slots, all readable.", slots.len()) } else { format!("Damaged: {}. Repair brings each back from its newest good copy.", damaged.join(", ")) };
        rows = rows.child(setting(
            "Your saves",
            about,
            div().flex().when(!damaged.is_empty(), |d| {
                d.child(primary(
                    "repair",
                    "Repair",
                    cx.listener(|me, _, _, cx| {
                        me.saves_job(cx, |dir| {
                            let (back, lost) = saves::repair(dir, &saves::copies())?;
                            Ok(if lost.is_empty() { format!("{back} brought back.") } else { format!("{back} brought back. No good copy of: {}.", lost.join(", ")) })
                        })
                    }),
                ))
            }),
        ));
        for (n, copy) in copies.iter().take(4).cloned().enumerate() {
            let when = copy.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let asked = self.confirm_restore.as_ref() == Some(&copy);
            let about = if asked { "The slots in this copy replace today's. Today's are copied away first." } else { "A copy of your saves from this time (UTC)." };
            let button = secondary(
                SharedString::from(format!("restore-{n}")),
                if asked { "Yes, restore" } else { "Restore" },
                cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                    if asked {
                        let copy = copy.clone();
                        me.saves_job(cx, move |dir| Ok(format!("{} save slots restored.", saves::restore(&copy, dir)?)));
                    } else {
                        me.confirm_restore = Some(copy.clone());
                        cx.notify();
                    }
                }),
            );
            rows = rows.child(setting(when, about, button));
        }
        rows
    }

    pub(super) fn help_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let logs = self.on_disk.as_ref().and_then(|d| d.logs.clone());
        let backups = self.on_disk.as_ref().and_then(|d| d.backups.clone());
        let row = |id: &'static str, name: &'static str, about: &'static str, button: &'static str, target: String| {
            setting(
                name,
                about,
                secondary(id, button, move |_, _, _| {
                    system::open(&target);
                }),
            )
        };
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(title("Help"))
            .child(body("Reporting a problem? Say if your game is from GOG or Steam, list your DLC, and attach underwater.log from the logs folder."))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(self.game.is_some(), |d| {
                        d.child(setting(
                            "Gather logs",
                            "Everything a report needs, as one zip on your desktop. Your Windows user name is taken out.",
                            secondary("gather", "Gather", cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.gather_logs(cx))),
                        ))
                    })
                    .when_some(logs, |d, l| d.child(row("logs", "Mod logs", "What the mod wrote during the last games.", "Open folder", l.display().to_string())))
                    .when_some(backups, |d, b| d.child(row("saves", "Save backups", "One folder for every install and removal. The app never deletes them.", "Open folder", b.display().to_string())))
                    .child(row("issues", "Report a problem", "Opens the mod's page on GitHub.", "Open page", format!("https://github.com/{REPO}/issues")))
                    .child(row("news", "What is new", "The notes of every version.", "Open page", format!("https://github.com/{REPO}/releases")))
                    .child(setting(
                        "Open source licenses",
                        "The libraries this app is built with.",
                        secondary("licenses", "Open", |_, _, _| {
                            let file = system::data_dir().join("Licenses.txt");
                            if std::fs::create_dir_all(system::data_dir()).and_then(|_| std::fs::write(&file, include_str!("../../THIRD_PARTY.txt"))).is_ok() {
                                system::open(&file.display().to_string());
                            }
                        }),
                    )),
            )
            .child(self.save_rows(cx))
            .child(small(format!("{APP_NAME} {}. {MOD_NAME} is an unofficial fan-made modification.", env!("CARGO_PKG_VERSION"))))
    }
}
