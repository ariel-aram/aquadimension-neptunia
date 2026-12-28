//! The Play page: what state the game folder is in, and what can be done with it.
use super::*;

impl AppView {
    pub(super) fn play_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5();
        let Some(g) = &self.game else {
            return page
                .child(title("Where is the game?"))
                .child(body("The usual GOG and Steam folders do not have it. Choose the folder with NeptuniaReBirth1.exe in it."))
                .child(div().flex().child(primary("choose", "Choose game folder", cx.listener(|me, _: &ClickEvent, _, cx| me.choose_folder(cx)))));
        };
        let latest = self.latest();
        let (head, text): (String, String) = if let Some(b) = &self.busy {
            (format!("{} the mod", b.what), "Leave this window open and the game closed.".into())
        } else if self.playing.is_some() {
            ("The game is running".into(), "Installing, removing and settings are open again when you close it.".into())
        } else if g.workshop {
            ("This is the development folder".into(), "Installing or removing here would destroy work, so both are switched off. Settings work as usual.".into())
        } else if g.unfinished {
            ("The last install was cut off".into(), "All files are already here and checked. Finish it before you play.".into())
        } else if let Some(i) = &g.installed {
            if self.update_ready() {
                let v = &latest.unwrap().version;
                (if *v == i.version { format!("A newer build of {v} is out") } else { format!("Version {v} is out") }, format!("You have {}. Your saves and settings stay.", i.version))
            } else {
                ("The mod is installed".into(), if latest.is_some() { "You have the newest version.".into() } else { "".into() })
            }
        } else {
            match (&self.releases, latest) {
                (_, Some(r)) => (format!("Ready to install {}", r.version), format!("The download is {} MB. You can remove the mod at any time and get the original game back.", r.size / 1_000_000)),
                (None, _) => ("Ready to install".into(), "Looking for the newest version.".into()),
                _ => ("Ready to install from a file".into(), "The newest version could not be looked up. If you already have the .7z archive, install from that.".into()),
            }
        };
        let windowed = self.busy.is_none() && g.installed.as_ref().is_some_and(|i| session::needs_window(&i.version));
        let text = if windowed { format!("{text} Version 1.0.0 cannot go full screen, so Play opens it in a window.") } else { text };
        let mut buttons = div().flex().flex_wrap().items_center().gap_3();
        if let Some(b) = &self.busy {
            let stage = b.progress.lock().unwrap().0;
            if matches!(stage, Stage::Download | Stage::Unpack) && b.what == "Installing" {
                buttons = buttons.child(secondary(
                    "cancel",
                    "Cancel",
                    cx.listener(|me, _, _, _| {
                        if let Some(b) = &me.busy {
                            b.cancel.store(true, Ordering::Relaxed);
                        }
                    }),
                ));
            }
        } else if self.playing.is_some() {
        } else if !g.writable {
            let root = g.root.clone();
            buttons = buttons.child(primary("admin", "Restart as administrator", move |_, _, cx| {
                if system::restart_as_admin(&root) {
                    cx.quit();
                }
            }));
        } else if g.unfinished && !g.workshop {
            buttons = buttons.child(primary(
                "finish",
                "Finish installing",
                cx.listener(|me, _, _, cx| {
                    me.run("Installing", cx, |g, job| {
                        install::finish(g, job)?;
                        Ok("The mod is installed. The first start takes a little longer.".into())
                    })
                }),
            ));
        } else {
            let play = cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(g) = &me.game {
                    if session::hand_over(&g.root) {
                        me.music = None;
                        cx.quit();
                    } else {
                        me.note = Some(Note::Bad("Windows could not start the game.".into()));
                        cx.notify();
                    }
                }
            });
            let update = self.update_ready();
            if g.installed.is_some() && !update {
                buttons = buttons.child(primary("play", "Play", play));
            } else if !g.workshop {
                if let Some(r) = latest.cloned() {
                    let label = if update { format!("Update to {}", r.version) } else { format!("Install {}", r.version) };
                    buttons = buttons.child(primary("install", label, cx.listener(move |me, _, _, cx| me.install_release(r.clone(), cx))));
                }
                if update {
                    buttons = buttons.child(secondary("play", "Play", play));
                }
            }
            if self.after {
                buttons = buttons.child(secondary("after-logs", "Gather logs", cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.gather_logs(cx))));
            }
            if !g.workshop {
                buttons = buttons.child(secondary("file", "Install from a file", cx.listener(|me, _, _, cx| me.install_file(cx))));
                if g.installed.is_some() {
                    buttons = buttons.child(secondary(
                        "remove",
                        "Remove",
                        cx.listener(|me, _, _, cx| {
                            me.confirm_remove = true;
                            me.note = None;
                            cx.notify();
                        }),
                    ));
                }
            }
        }
        let quiet = self.busy.is_none() && self.playing.is_none();
        let mut page = page.child(title(head)).when(!text.is_empty(), |p| p.child(body(text)));
        if quiet && let Some(new) = self.launcher_update() {
            let panel = panel().child(body(format!("A newer launcher is out: {}. You have {}.", new.version, env!("CARGO_PKG_VERSION"))));
            page = page.child(if self.updating {
                panel.child(body("Downloading it. The app starts again by itself."))
            } else {
                panel.child(div().flex().child(primary("launcher", "Update the launcher", cx.listener(move |me, _, _, cx| me.update_launcher(new.clone(), cx)))))
            });
        }
        if self.confirm_remove && self.busy.is_none() {
            page = page.child(panel().child(body("Remove the mod from the game? Your saves stay. Changed mod settings are deleted.")).child(
                div().flex().gap_3().child(danger("yes", "Remove the mod", cx.listener(|me, _, _, cx| me.remove(cx)))).child(secondary(
                    "no",
                    "Keep it",
                    cx.listener(|me, _, _, cx| {
                        me.confirm_remove = false;
                        cx.notify();
                    }),
                )),
            ));
        } else if let Some(r) = self.go_back.clone().filter(|_| quiet) {
            let v = r.version.clone();
            page = page.child(
                panel()
                    .child(body(format!("Go back to {v}? The newer version is taken out first, and mod settings go back to their defaults. {v} may not load saves made with the newer version. Your saves are copied before anything changes.")))
                    .child(div().flex().gap_3().child(danger("back", format!("Go back to {v}"), cx.listener(move |me, _, _, cx| me.install_release(r.clone(), cx)))).child(secondary("no", "Stay", cx.listener(|me, _, _, cx| {
                        me.go_back = None;
                        cx.notify();
                    })))),
            );
        } else {
            page = page.child(buttons);
        }
        if quiet && g.writable && !g.workshop && !g.unfinished && latest.is_some() {
            page = page.child(self.versions(cx));
        }
        if !g.writable && self.busy.is_none() {
            page = page.child(body("Windows protects this folder, so the app needs administrator rights to change it."));
        }
        let dlc = if g.missing_dlc.is_empty() {
            fact("Swimsuit DLC", "Packs 010, 011 and 012 are there.", false)
        } else {
            let packs = g.missing_dlc.iter().map(|n| format!("{n:03}")).collect::<Vec<_>>().join(", ");
            fact("Swimsuit DLC", format!("Missing: {packs}. The mod does not start without them. Install them in GOG or Steam first."), true)
        };
        let version = if g.supported {
            fact("Game version", "GOG version, the one the mod is made for.", false)
        } else {
            fact("Game version", "Not the GOG version. The story and voices load, but the underwater look, oxygen and most fixes stay off.", true)
        };
        let folder = fact("Game folder", g.root.display().to_string(), false);
        page.child(
            div()
                .flex()
                .flex_col()
                .child(folder.when(self.busy.is_none(), |f| f.child(link("change", "Change", cx.listener(|me, _, _, cx| me.choose_folder(cx))))))
                .child(version)
                .child(dlc)
                .child(fact("Your saves", "Copied to a safe place before every install and removal.", false)),
        )
    }

    /// Every published version, folded away until asked for.
    pub(super) fn versions(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut list = div().flex().flex_col().child(div().flex().child(link(
            "versions",
            if self.show_versions { "Hide other versions" } else { "Other versions" },
            cx.listener(|me, _, _, cx| {
                me.show_versions = !me.show_versions;
                cx.notify();
            }),
        )));
        let Some(Ok(all)) = self.releases.as_ref().filter(|_| self.show_versions) else { return list };
        let have = self.game.as_ref().and_then(|g| g.installed.as_ref()).map(|i| i.version.clone());
        list = list.child(div().h_2());
        for (n, r) in all.iter().enumerate() {
            let (r, older) = (r.clone(), have.as_ref().is_some_and(|h| release::newer(h, &r.version)));
            let row = div()
                .flex()
                .items_center()
                .gap_4()
                .py_2()
                .border_t_1()
                .border_color(gpui::rgb(theme::t().line))
                .child(div().w(px(120.)).child(r.version.clone()))
                .child(div().flex_1().child(small(format!("{}, {} MB", r.date, r.size / 1_000_000))));
            list = list.child(if have.as_deref() == Some(r.version.as_str()) {
                row.child(div().px_4().py(px(8.)).child(small("Installed")))
            } else {
                row.child(secondary(
                    ("version", n),
                    "Install",
                    cx.listener(move |me, _, _, cx| {
                        if older {
                            me.go_back = Some(r.clone());
                            me.confirm_remove = false;
                            cx.notify();
                        } else {
                            me.install_release(r.clone(), cx);
                        }
                    }),
                ))
            });
        }
        list
    }
}
