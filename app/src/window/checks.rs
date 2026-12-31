//! The Check page: what the app finds out about this PC and this copy of the game.
use super::*;
use diagnose::State;

impl AppView {
    pub(super) fn check_pc(&mut self, cx: &mut Context<Self>) {
        self.checks = Some(vec![]);
        let game = self.game.clone();
        let asked = game.as_ref().map(|g| g.root.clone());
        let task = cx.background_spawn(async move { diagnose::run(game.as_ref()) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let found = task.await;
            let _ = this.update(cx, |me, cx| {
                if me.game.as_ref().map(|g| g.root.clone()) != asked {
                    return; // another folder was chosen meanwhile
                }
                me.checks = Some(found);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn verify_files(&mut self, cx: &mut Context<Self>) {
        let out = self.verified.clone();
        *out.lock().unwrap() = None;
        self.run("Checking", cx, move |g, job| {
            let found = verify::verify(&g.root, job)?;
            let say = if found.good() { "The installed files are in order." } else { "Some files need a repair. The list is on this page." };
            *out.lock().unwrap() = Some(found);
            Ok(say.into())
        });
    }

    /// With the archive of the installed version from GitHub, or one the player chose.
    fn repair_files(&mut self, archive: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(bad) = self.verified.lock().unwrap().clone() else { return };
        let out = self.verified.clone();
        let have = self.game.as_ref().and_then(|g| g.installed.clone());
        let all = self.releases.as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_default();
        self.run("Repairing", cx, move |g, job| {
            let download = archive.is_none();
            let archive = match archive {
                Some(a) => a,
                None => {
                    let have = have.ok_or_else(|| anyhow::anyhow!("The mod is not installed."))?;
                    let same = all.iter().find(|r| r.version == have.version && (have.archive.is_empty() || have.archive == r.sha256));
                    let rel = same.ok_or_else(|| anyhow::anyhow!("The build you have is not on GitHub any more. Update the mod, or repair from the file you installed."))?;
                    release::download(rel, job)?
                }
            };
            let n = verify::repair(g, &bad, &archive, job)?;
            if download {
                let _ = std::fs::remove_file(archive);
            }
            let after = verify::verify(&g.root, job)?;
            let good = after.good();
            *out.lock().unwrap() = Some(after);
            anyhow::ensure!(good, "{n} files were put right, but some are still wrong. The list is on this page.");
            Ok(format!("{n} files were put right. Your settings and saves were not touched."))
        });
    }

    /// The installed files against the list they came with.
    fn files(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let part = div().flex().flex_col().gap_3().child(heading("Installed files"));
        let Some(g) = self.game.as_ref().filter(|g| g.installed.is_some()) else { return part.child(body("The mod is not installed.")) };
        if !verify::has_list(&g.root) {
            return part.child(body("This copy has no file list to check against."));
        }
        if let Some(b) = &self.busy {
            let part = part.child(body(format!("{}...", b.what)));
            return if holds(b) {
                part
            } else {
                part.child(div().flex().child(secondary(
                    "stop-check",
                    "Stop",
                    cx.listener(|me: &mut Self, _: &ClickEvent, _, _| {
                        if let Some(b) = &me.busy {
                            b.cancel.store(true, Ordering::Relaxed);
                        }
                    }),
                )))
            };
        }
        let mut part = part.child(body("Compares every file of the mod with the list it came with. It changes nothing, and your settings do not count."));
        let found = self.verified.lock().unwrap().clone();
        let mut buttons = div().flex().items_center().gap_3();
        if let Some(r) = &found {
            let mut facts = vec![format!("{} files checked.", r.total)];
            if r.in_use > 0 {
                facts.push(format!("{} are moved or swapped by the mod itself, which is normal.", r.in_use));
            }
            if r.to_make > 0 {
                facts.push(format!("{} are made from your game at the next start.", r.to_make));
            }
            part = part.child(body(facts.join(" ")));
            for (what, list) in [("Missing", &r.missing), ("Changed or damaged", &r.changed), ("From an older version", &r.outdated)] {
                if list.is_empty() {
                    continue;
                }
                let mut names = list.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
                if list.len() > 6 {
                    names += &format!("\nand {} more", list.len() - 6);
                }
                part = part.child(setting(format!("{what}: {}", list.len()), names, div()));
            }
            if !r.good() && !g.workshop {
                buttons = buttons.child(primary("repair-files", "Repair", cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.repair_files(None, cx)))).child(secondary(
                    "repair-from",
                    "Repair from a file",
                    cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.pick(cx, false, "Choose the .7z you installed", |me, path, cx| me.repair_files(Some(path), cx))),
                ));
                part = part.child(body("Repair puts back only these files. A changed file is kept in the app's folder first."));
            }
        }
        let label = if found.is_some() { "Verify again" } else { "Verify installation" };
        part.child(buttons.child(secondary("verify", label, cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.verify_files(cx)))))
    }

    pub(super) fn checks_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5().child(title("Check"));
        let items = self.checks.clone().unwrap_or_default();
        if items.is_empty() {
            return page.child(body("Checking..."));
        }
        let count = |s: State| items.iter().filter(|i| i.state == s).count();
        let (bad, look) = (count(State::Bad), count(State::Look));
        let summary = match (bad, look) {
            (0, 0) => "Nothing was found that would keep the mod from running.".to_string(),
            (0, n) => format!("No problems. {n} worth a look."),
            (n, _) => format!("Problems found: {n}. They are at the top."),
        };
        let mut order: Vec<_> = items.iter().collect();
        order.sort_by_key(|i| match i.state {
            State::Bad => 0,
            State::Look => 1,
            _ => 2,
        });
        let mut rows = div().flex().flex_col();
        for i in order {
            let mark = match i.state {
                State::Good => "OK",
                State::Fact => "",
                State::Look => "Look",
                State::Bad => "Problem",
            };
            let about = if i.advice.is_empty() { i.found.clone() } else { format!("{}. {}", i.found, i.advice) };
            rows = rows.child(setting(i.name, about, div().flex_none().when(i.state == State::Bad, |d| d.text_color(gpui::rgb(CORAL))).child(mark)));
        }
        let page = page.child(self.files(cx)).child(heading("Your PC"));
        page.child(body(summary))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(primary(
                        "copy-report",
                        "Copy diagnostic report",
                        cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(diagnose::report(&items)));
                            me.note = Some(Note::Good("Copied. It has no folder names and not your user name. Paste it into your post.".into()));
                            cx.notify();
                        }),
                    ))
                    .child(secondary("check-again", "Check again", cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.check_pc(cx)))),
            )
            .child(rows)
    }
}
