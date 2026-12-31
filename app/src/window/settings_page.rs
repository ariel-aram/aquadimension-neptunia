//! The Settings page: the mod's settings and the app's own look.
use super::*;

impl AppView {
    pub(super) fn look(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut seg = segments();
        for (i, th) in theme::THEMES.iter().enumerate() {
            seg = seg.child(segment(
                SharedString::from(format!("theme-{i}")),
                th.name,
                theme::now() == i,
                cx.listener(move |me, _, _, cx| {
                    theme::choose(i);
                    me.choices.theme = i;
                    system::keep(me.choices);
                    cx.notify();
                }),
            ));
        }
        let mut discord = segments();
        for (i, label) in ["Off", "Name only", "With place"].into_iter().enumerate() {
            discord = discord.child(segment(
                SharedString::from(format!("discord-{i}")),
                label,
                self.choices.discord as usize == i,
                cx.listener(move |me, _, _, cx| {
                    me.choices.discord = i as u32;
                    system::keep(me.choices);
                    me.status = None; // it starts again with the new choice
                    cx.notify();
                }),
            ));
        }
        div().flex().flex_col().child(heading("This app")).child(setting("Look", "The three waters of the mod. The game itself does not change.", seg)).child(setting(
            "Discord status",
            "Name only is free of spoilers. With place, friends also see where you are, your air and your chapter.",
            discord,
        ))
    }

    fn recording(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        if !recording::possible(&self.settings) {
            return div();
        }
        let now = recording::rate(&self.settings);
        let mut seg = segments();
        for (i, (label, fps)) in [("Off", None), ("60 FPS", Some(recording::RATES[0])), ("144 FPS", Some(recording::RATES[1]))].into_iter().enumerate() {
            let on = if fps.is_none() { !recording::on() } else { now == fps };
            seg = seg.child(segment(SharedString::from(format!("record-{i}")), label, on, cx.listener(move |me, _, _, cx| me.record(fps, cx))));
        }
        let tips = "If OBS shows a black picture: use Game Capture and choose the game's window, start OBS as administrator only if the game runs that way, and on a laptop set OBS and the game to the same graphics chip in Windows.";
        div()
            .flex()
            .flex_col()
            .child(heading("Recording"))
            .child(setting(
                "Recording mode",
                "The game in a borderless 1080p window at a steady frame rate. Discord never names a place, and this app stays closed until the game ends. Off brings your own settings back.",
                seg,
            ))
            .when(recording::on(), |d| d.child(small(tips)))
    }

    fn record(&mut self, fps: Option<u32>, cx: &mut Context<Self>) {
        self.note = Some(if self.busy.is_some() {
            Note::Bad(WAIT.into())
        } else if system::is_running(game::EXE) {
            Note::Bad("Close the game first. It would overwrite the change.".into())
        } else {
            let done = match fps {
                Some(fps) => recording::start(&mut self.settings, fps, self.pc.screen),
                None => recording::stop(&mut self.settings),
            };
            match done {
                Ok(()) if fps.is_some() => Note::Good("Recording mode is on from the game's next start.".into()),
                Ok(()) => Note::Good("Recording mode is off. Your own settings are back.".into()),
                Err(e) => {
                    self.refresh();
                    Note::Bad(format!("{e:#}"))
                }
            }
        });
        cx.notify();
    }

    pub(super) fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5();
        if !self.settings.knows(&OPTIONS[0]) {
            let old = self.game.as_ref().is_some_and(|g| g.installed.is_some());
            return page.child(title(if old { "Update the mod first" } else { "Install the mod first" })).child(body("Settings of the mod appear here from version 1.1.0 on.")).child(self.look(cx));
        }
        let tip = settings::suggest(self.pc.vram);
        let current = self.settings.preset();
        let mut presets = div().flex().gap_3();
        for (i, p) in PRESETS.iter().enumerate() {
            presets = presets.child(preset(i, p.name, p.about, current == Some(i), i == tip, cx.listener(move |me, _, _, cx| me.change(cx, |s| s.apply(i)))));
        }
        let gpu = if self.pc.gpu.is_empty() { "this PC".to_string() } else { self.pc.gpu.clone() };
        let mut page =
            page.child(title("Graphics for your PC")).child(body(format!("{} is a good start for {gpu}. That is a guess from its memory, so try what feels right.", PRESETS[tip].name))).child(presets);
        let mut group = "";
        let mut rows = div().flex().flex_col();
        for (n, o) in OPTIONS.iter().enumerate().filter(|(_, o)| self.settings.knows(o)) {
            if o.group != group {
                group = o.group;
                rows = rows.child(heading(group));
            }
            let mut seg = segments();
            let now = self.settings.choice(o);
            for (i, c) in o.choices.iter().enumerate() {
                seg = seg.child(segment(SharedString::from(format!("{n}-{i}")), c.label, now == Some(i), cx.listener(move |me, _, _, cx| me.change(cx, |s| s.choose(&OPTIONS[n], i)))));
            }
            rows = rows.child(setting(o.name, o.about, seg));
        }
        page = page.child(self.recording(cx)).child(rows.child(self.look(cx)));
        if self.settings.has_defaults() {
            page = page.child(div().flex().child(secondary("reset", "Back to the mod's defaults", cx.listener(|me, _, _, cx| me.change(cx, |s| s.reset())))));
        }
        page
    }
}
