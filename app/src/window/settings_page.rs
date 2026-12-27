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
        for (i, label) in ["Off", "On"].into_iter().enumerate() {
            discord = discord.child(segment(
                SharedString::from(format!("discord-{i}")),
                label,
                usize::from(self.choices.discord) == i,
                cx.listener(move |me, _, _, cx| {
                    me.choices.discord = i == 1;
                    system::keep(me.choices);
                    cx.notify();
                }),
            ));
        }
        div().flex().flex_col().child(heading("This app")).child(setting("Look", "The three waters of the mod. The game itself does not change.", seg)).child(setting(
            "Discord status",
            "Friends see the mod's name, its version and your play time, when you start the game from this app.",
            discord,
        ))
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
        page = page.child(rows.child(self.look(cx)));
        if self.settings.has_defaults() {
            page = page.child(div().flex().child(secondary("reset", "Back to the mod's defaults", cx.listener(|me, _, _, cx| me.change(cx, |s| s.reset())))));
        }
        page
    }
}
