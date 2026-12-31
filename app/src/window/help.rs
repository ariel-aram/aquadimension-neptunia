//! The Help page: logs, links and licences.
use super::*;

impl AppView {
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
            .child(body(if self.game.is_some() {
                "Reporting a problem? Press Gather and attach the zip from your desktop."
            } else {
                "Reporting a problem? Say if your game is from GOG or Steam, and list your DLC."
            }))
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
                    .when_some(backups, |d, b| {
                        d.child(row("saves", "Save backups", "A copy of your saves from before every change the app made. It never deletes them.", "Open folder", b.display().to_string()))
                    })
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
            .child(small(format!("{APP_NAME} {}. {MOD_NAME} is an unofficial fan-made modification.", env!("CARGO_PKG_VERSION"))))
    }
}
