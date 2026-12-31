//! The Saves page: the save libraries, the slots of the one in use, and the copies the app made.
use super::*;
use aquadimension_neptunia::profiles::LIBRARIES;

/// How many copies are listed before "Show all".
const SHOWN: usize = 4;

impl AppView {
    /// Reads off the window's thread what the Saves, Nepedia and Help pages show. What was read before stays up meanwhile.
    pub(super) fn read_disk(&mut self, cx: &mut Context<Self>) {
        self.stale = false;
        let game = self.game.clone();
        let task = cx.background_spawn(async move {
            if !system::is_running(game::EXE)
                && let Err(e) = profiles::recover()
            {
                system::log(&format!("the save libraries: {e:#}"));
            }
            let library = profiles::active(game.as_ref().is_some_and(|g| g.installed.is_some()));
            OnDisk {
                slots: game::saves_dir().map(|d| saves::slots(&d)).unwrap_or_default(),
                library,
                counts: profiles::counts(library),
                seen: profiles::events(library),
                copies: saves::copies().into_iter().map(|c| (profiles::copied(&c), c)).map(|(what, c)| (c, what)).collect(),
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

    /// Changes save files. Never while the game runs.
    pub(super) fn saves_job(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Path) -> Result<String>) {
        self.confirm_restore = None;
        self.open_slot = None;
        self.note = Some(match game::saves_dir() {
            _ if self.busy.is_some() => Note::Bad(WAIT.into()),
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

    fn copy_rows(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut rows = div().flex().flex_col();
        let Some(OnDisk { slots, copies, library, .. }) = &self.on_disk else { return rows };
        let library = *library;
        let damaged: Vec<String> = slots.iter().filter(|s| !s.good).map(|s| saves::title(&s.name)).collect();
        let about = if slots.is_empty() {
            "No saves yet.".to_string()
        } else if damaged.is_empty() {
            format!("{} save slots, all readable.", slots.len())
        } else {
            format!("Damaged: {}. Repair brings each back from its newest good copy.", damaged.join(", "))
        };
        rows = rows.child(setting(
            "Condition",
            about,
            div().flex().when(!damaged.is_empty(), |d| {
                d.child(primary(
                    "repair",
                    "Repair",
                    cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                        me.saves_job(cx, |dir| {
                            let copies: Vec<PathBuf> = saves::copies().into_iter().filter(|c| profiles::copied(c).refused(library).is_none()).collect();
                            let (back, lost) = saves::repair(dir, &copies)?;
                            Ok(if lost.is_empty() { format!("{back} brought back.") } else { format!("{back} brought back. No good copy of: {}.", lost.join(", ")) })
                        })
                    }),
                ))
            }),
        ));
        let shown = if self.all_copies { copies.len() } else { SHOWN };
        for (n, (copy, what)) in copies.iter().take(shown).cloned().enumerate() {
            let when = copy.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let asked = self.confirm_restore.as_ref() == Some(&copy);
            let of = match what.library {
                Some(i) => format!("Saves of {}", LIBRARIES[i].name),
                None if what.of_the_mod => "Holds saves of the mod".to_string(),
                None => "No sign of the mod in these saves".to_string(),
            };
            let about = if asked { "The slots in this copy replace today's. Today's are copied away first.".to_string() } else { format!("{of}. Copied at this time (UTC).") };
            let button = secondary(
                SharedString::from(format!("restore-{n}")),
                if asked { "Yes, restore" } else { "Restore" },
                cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                    if asked {
                        let copy = copy.clone();
                        me.saves_job(cx, move |dir| {
                            let (back, left) = saves::restore(&copy, dir, library)?;
                            Ok(if left.is_empty() { format!("{back} save slots restored.") } else { format!("{back} save slots restored. Left out: {}.", left.join(", ")) })
                        });
                    } else {
                        me.confirm_restore = Some(copy.clone());
                        cx.notify();
                    }
                }),
            );
            rows = rows.child(setting(when, about, button));
        }
        if copies.len() > SHOWN {
            let label = if self.all_copies { "Show fewer".to_string() } else { format!("Show all {}", copies.len()) };
            let toggle = cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| {
                me.all_copies = !me.all_copies;
                cx.notify();
            });
            rows = rows.child(div().flex().py_2().child(secondary("all-copies", label, toggle)));
        }
        rows
    }

    fn change_library(&mut self, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.on_disk.as_ref().map(|d| d.library) else { return };
        self.saves_job(cx, |_| {
            profiles::switch(from, to)?;
            Ok(format!("The game now uses the saves of {}. The others are stored.", LIBRARIES[to].name))
        });
    }

    fn import_save(&mut self, cx: &mut Context<Self>) {
        self.pick(cx, false, "Choose a .sav file", |me, path, cx| {
            me.saves_job(cx, |dir| {
                install::backup_saves()?;
                let slot = saves::import(&path, dir)?;
                Ok(format!("Imported as {}.", saves::title(&slot)))
            })
        });
    }

    fn export_save(&mut self, slot: saves::Slot, cx: &mut Context<Self>) {
        self.pick(cx, true, "Choose where to put the copy", move |me, to, cx| {
            me.saves_job(cx, |dir| {
                let out = saves::export(&slot, dir, &to)?;
                Ok(format!("Copied to the folder {}.", out.file_name().unwrap_or_default().to_string_lossy()))
            });
        });
    }

    /// Where a slot came from does not go with the library it lies in.
    fn misplaced(slot: &saves::Slot, library: usize) -> Option<&'static str> {
        match library {
            profiles::ORIGINAL if slot.of_the_mod => Some("Made with the mod"),
            // the clear data of a finished game has hardly any events left to tell from
            profiles::MOD if !slot.of_the_mod && slot.good && slot.events.list().len() > 5 => Some("Can't tell if the mod made it"),
            _ => None,
        }
    }

    pub(super) fn saves_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5().child(title("Saves"));
        let Some(disk) = &self.on_disk else { return page.child(body("Reading your saves...")) };
        let installed = self.game.as_ref().is_some_and(|g| g.installed.is_some());
        let mut libraries = div().flex().flex_col();
        for (i, l) in LIBRARIES.iter().enumerate() {
            let used = i == disk.library;
            let about = format!("{} {} slots.", l.about, disk.counts[i]);
            let control = div().flex_none().map(|d| {
                if used {
                    d.px_4().text_color(gpui::rgb(theme::t().act)).child("In use")
                } else {
                    d.child(secondary(("library", i), "Use", cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| me.change_library(i, cx))))
                }
            });
            libraries = libraries.child(setting(l.name, about, control));
        }
        let mut slots = div().flex().flex_col();
        for (n, slot) in disk.slots.iter().enumerate() {
            let open = self.open_slot.as_ref() == Some(&slot.name);
            let mut about = if slot.good { format!("{}. {}", slot.chapter, slot.about) } else { "Damaged. Repair can bring it back from a copy.".to_string() };
            if let Some(n) = slot.story_chapter() {
                about = format!("{about}. Mod story: Chapter {n}");
            }
            if let Some(why) = Self::misplaced(slot, disk.library) {
                about = format!("{about}. {why}.");
            }
            let (name, copy) = (slot.name.clone(), slot.clone());
            let mut buttons = div().flex().flex_none().gap_2();
            if open {
                buttons = buttons.child(secondary(("export", n), "Export", cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| me.export_save(copy.clone(), cx))));
                for (to, l) in LIBRARIES.iter().enumerate().filter(|(to, _)| *to != disk.library) {
                    let (name, from) = (slot.name.clone(), disk.library);
                    buttons = buttons.child(secondary(
                        SharedString::from(format!("send-{n}-{to}")),
                        format!("To {}", l.name),
                        cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                            me.saves_job(cx, |_| {
                                profiles::send(&name, from, to)?;
                                Ok(format!("{} is now in {}.", saves::title(&name), LIBRARIES[to].name))
                            })
                        }),
                    ));
                }
            }
            buttons = buttons.when(slot.good, |d| {
                d.child(link(
                    ("more", n),
                    if open { "Close" } else { "Export or move" },
                    cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                        me.open_slot = if open { None } else { Some(name.clone()) };
                        cx.notify();
                    }),
                ))
            });
            slots = slots.child(setting(saves::title(&slot.name), about, buttons));
        }
        page.child(body("The original game, the mod and your tests each keep their own saves. The game sees one library at a time. Every change makes a copy first."))
            .children(profiles::warning(disk.library, installed, &disk.slots).map(|w| notice(w, true)))
            .child(libraries)
            .child(heading(format!("In use: {}", LIBRARIES[disk.library].name)))
            .child(slots)
            .child(div().flex().child(secondary("import", "Import a save", cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| me.import_save(cx)))))
            .child(heading("Copies"))
            .child(self.copy_rows(cx))
    }
}
