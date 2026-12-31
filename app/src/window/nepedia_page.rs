//! The Nepedia page. What the player has not seen yet is only counted, never named.
use super::*;

impl AppView {
    pub(super) fn nepedia_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5().child(title("Nepedia"));
        if !self.choices.nepedia {
            return page.child(body("An encyclopedia of the mod's world. It reads your saves and shows only what your story has reached.")).child(div().flex().child(primary(
                "nepedia-on",
                "Open the Nepedia",
                cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| {
                    me.choices.nepedia = true;
                    system::keep(me.choices);
                    cx.notify();
                }),
            )));
        }
        let Some(disk) = &self.on_disk else { return page.child(body("Reading your saves...")) };
        if disk.seen.chapter() < nepedia::OPENS {
            return page.child(body("The Nepedia opens in Chapter 5. Play on, then save."));
        }
        let mut sections = segments();
        for (i, name) in nepedia::SECTIONS.into_iter().enumerate() {
            sections = sections.child(segment(
                SharedString::from(format!("section-{i}")),
                name,
                self.section == i,
                cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
                    me.section = i;
                    cx.notify();
                }),
            ));
        }
        let (known, all) = nepedia::found(self.section, &disk.seen);
        let mut entries = div().flex().flex_col();
        for shown in nepedia::ENTRIES.iter().filter(|e| e.section == self.section).filter_map(|e| e.show(&disk.seen)) {
            let mut entry = div().flex().flex_col().gap_2().py_4().border_t_1().border_color(gpui::rgb(theme::t().line)).child(div().text_size(px(19.)).child(shown.name));
            for text in shown.texts {
                entry = entry.child(body(text));
            }
            entries = entries.child(entry.when(shown.more, |d| d.child(small("More later in the story."))));
        }
        let left = match all - known {
            0 => None,
            1 => Some("1 entry is still unknown.".to_string()),
            n => Some(format!("{n} entries are still unknown.")),
        };
        page.child(body("It shows what your saves have reached. Play on to learn more.")).child(div().flex().child(sections)).child(entries).children(left.map(small)).child(div().flex().child(link(
            "nepedia-off",
            "Hide the Nepedia",
            cx.listener(|me: &mut Self, _: &ClickEvent, _, cx| {
                me.choices.nepedia = false;
                system::keep(me.choices);
                cx.notify();
            }),
        )))
    }
}
