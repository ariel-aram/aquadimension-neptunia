//! The encyclopedia. Every text waits for the story event that tells it, so nobody reads here what they have not seen in the game.
//! The texts say what docs/AQUADIMENSION_NEPTUNIA says and add nothing.
use crate::story::Events;

pub const SECTIONS: [&str; 6] = ["Characters", "Organizations", "Environments", "Locations", "Mechanics", "Archives"];

/// The story chapter a save must have reached before the Nepedia shows anything.
pub const OPENS: u32 = 5;

/// A text and the event that has to be finished first.
type Part = (usize, &'static str);

pub struct Entry {
    pub section: usize,
    name: &'static str,
    /// The entry appears with the first of its parts.
    parts: &'static [Part],
}

/// What a page may show of an entry.
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub name: &'static str,
    pub texts: Vec<&'static str>,
    /// More is still to come.
    pub more: bool,
}

impl Entry {
    /// None while nothing of it is known, not even its name.
    pub fn show(&self, seen: &Events) -> Option<Shown> {
        let texts: Vec<_> = self.parts.iter().filter(|p| seen.has(p.0)).map(|p| p.1).collect();
        if texts.is_empty() { None } else { Some(Shown { name: self.name, more: texts.len() < self.parts.len(), texts }) }
    }
}

const fn e(section: usize, name: &'static str, parts: &'static [Part]) -> Entry {
    Entry { section, name, parts }
}

const FIRST: usize = 104; // Neptune and Compa find Virtua Forest flooded
const BREACH: usize = 117;
const LASTATION: usize = 202;
const ARMY: usize = 204; // the first soldiers and their commander
const VALLEY: usize = 212;
const RAN_RAN: usize = 307; // Buku-chan is named for the first time
const ARREST: usize = 308;
const STRIKE: usize = 317;
const HISTOIRE: usize = 321;
const LOWEE: usize = 405;
const SUPERMAX: usize = 501;
const BROADCAST: usize = 699;
const TOGETHER: usize = 689;
const NIGHT: usize = 690;
const EMBRACE: usize = 693;
const WARD: usize = 691;
const HOME: usize = 801;
const CELESTIA: usize = 802;

pub static ENTRIES: &[Entry] = &[
    e(
        0,
        "Commander Bukot",
        &[
            (
                ARMY,
                "The military authority of BUKOT. He leads its army, arrests, security and surveillance. He understands English but speaks only Spanish. He wears aviator sunglasses and a black leather jacket.",
            ),
            (RAN_RAN, "He warned Yvoire over a broadcast: whoever poisons Neptune goes to BUKOT at once."),
            (SUPERMAX, "An ordinary citizen by origin. He used to sabotage Goddesses, villains and the Console War alike, and met Buku-chan during one of those operations. She is his only friend."),
        ],
    ),
    e(
        0,
        "Buku-chan",
        &[
            (RAN_RAN, "A name IF knows from her work for the Guild. IF does not want to cross her."),
            (HISTOIRE, "She spoke to the party over a remote link, tested Vert's HDD from afar and reported that Arfoire is held somewhere dry."),
            (
                SUPERMAX,
                "Founder and strategist of BUKOT, and an ordinary citizen by origin. She studied Goddesses and villains and concluded that their system keeps producing instability. She regards nobody as a hero, herself included. She did not cause the flood. She prepared for a breach like it.",
            ),
            (CELESTIA, "Her grudge has softened into an agreement. It is not a friendship."),
        ],
    ),
    e(
        0,
        "Gabie",
        &[
            (SUPERMAX, "The scientific authority of BUKOT. She is gentle, honest and sometimes dizzy. At tech college she saw Buku-chan alone, talked to her, and they became friends."),
            (WARD, "She found Neptune's own crying inside Aqua Purple Heart and played it back."),
        ],
    ),
    e(
        0,
        "Aqua Purple Heart",
        &[
            (VALLEY, "In West Wind Valley Neptune changed without meaning to. She wanted to survive and to protect her friends. For a short time a pressure hull around her let Compa and IF breathe."),
            (BROADCAST, "She came back when Planeptune went under, and this time she stayed. Her hull covers the whole nation and her power drains the water."),
            (WARD, "The form protected others while it damaged Neptune. Buku-chan reverted her from afar over Lastation's seafloor."),
        ],
    ),
    e(
        0,
        "Nepgear and Uni",
        &[
            (
                SUPERMAX,
                "They waited for decades in a white void to be born, rivals for fun, dreaming of an end to the Console War. When the water reached it, Uni drowned holding Nepgear's hand. Nepgear forced her own birth, revived Uni, and they confessed to each other.",
            ),
            (TOGETHER, "They have chosen a quiet life together and stay out of government."),
        ],
    ),
    e(0, "Rom and Ram", &[(LOWEE, "They appeared peacefully in Lowee as its Shares rose.")]),
    e(
        1,
        "BUKOT",
        &[
            (ARMY, "An army that holds Lastation. It evacuates people from the sludge, closes off whole sectors and obeys no Goddess."),
            (ARREST, "It entered Leanbox with tanks to arrest Yvoire, and pushed Vert aside. She calls it a breach of Leanbox's sovereignty."),
            (
                SUPERMAX,
                "Founded by ordinary citizens who opposed the Console War, while Neptune was recovering from her fall. It is a prison, a headquarters, an administration and a laboratory in one. It kept Lastation toxic on purpose, to hold it.",
            ),
            (CELESTIA, "It stood with the four Goddesses in Celestia when they ended the Console War. Nobody drew a weapon."),
        ],
    ),
    e(
        1,
        "Avenir",
        &[
            (LASTATION, "Lastation's great industrial company. Its pollution has drowned in the sludge, and it cannot operate freely any more."),
            (SUPERMAX, "BUKOT has full control of it. Its people, Ganache and Singe among them, were forced to build the supermax and keep it running."),
        ],
    ),
    e(
        1,
        "The Basilicoms",
        &[
            (ARMY, "Each nation's Basilicom serves its Goddess. Lastation's Goddess no longer rules hers."),
            (ARREST, "Leanbox's Basilicom was invaded when BUKOT came for Yvoire."),
            (LOWEE, "Lowee's is safe again, and its Goddess is the real Blanc."),
        ],
    ),
    e(2, "Clean water", &[(FIRST, "The water of Virtua Forest. It is clear and fairly mild. Monsters struggle in it as well."), (LOWEE, "Lowee showed that the flood can be reversed.")]),
    e(
        2,
        "Toxic sludge",
        &[
            (LASTATION, "Industrial waste mixed into the flood. It covers Lastation. Air runs out faster in it."),
            (VALLEY, "It has reached West Wind Valley too, and the monsters there suffer from it."),
            (SUPERMAX, "Uni's revival purified Lastation. The water stayed, but it is clean."),
        ],
    ),
    e(2, "Liquid ice", &[(LOWEE, "Lowee's flood was exceptionally cold. Everyone but Blanc huddled in it, and it weakened and froze the monsters.")]),
    e(3, "Virtua Forest", &[(FIRST, "Dry when Neptune fell into it, flooded when she came back."), (BROADCAST, "Aqua Purple Heart has drained it.")]),
    e(3, "Monster Cave", &[(BREACH, "It was dry until a missile broke it open and the water came in."), (BROADCAST, "Aqua Purple Heart has drained it.")]),
    e(3, "Lastation", &[(LASTATION, "The first nation to flood, and the worst."), (ARMY, "It is under BUKOT's authority."), (SUPERMAX, "Clean again since Uni's revival, but still under water.")]),
    e(
        3,
        "West Wind Valley",
        &[
            (VALLEY, "Toxic, flooded and hard on everyone. Noire fled here from Lastation. The music of the valley is called Entoxistation."),
            (EMBRACE, "Of the further places Aqua Purple Heart judged and drained, it was the first."),
        ],
    ),
    e(
        3,
        "Leanbox",
        &[
            (ARREST, "Mostly dry, and watched by BUKOT. Below the mountains the water rises."),
            (STRIKE, "A missile hit Halo Mountain. Arfoire was captured there."),
            (NIGHT, "At night Vert drained the lower mountains herself, as Green Heart."),
        ],
    ),
    e(3, "Lowee", &[(LOWEE, "The white nation was cold and flooded. Blanc's Climate Zero brought it back in stages.")]),
    e(
        3,
        "BUKOT Supermax",
        &[
            (SUPERMAX, "A dry fortress in Lastation. Arfoire and Yvoire are held in its cells. Modern and tightly controlled, it is unlike any other place in Gamindustri."),
            (WARD, "Neptune was treated in its medical ward."),
        ],
    ),
    e(3, "Planeptune", &[(BROADCAST, "Planeptune went under as well, Compa's house included. It drained during the emergency broadcast."), (HOME, "Restored. Neptune is home.")]),
    e(3, "Celestia", &[(CELESTIA, "The four Goddesses ended the Console War here by their own choice. They keep their identities and their powers.")]),
    e(
        4,
        "Oxygen",
        &[(
            FIRST,
            "Everyone in the party has an air gauge. Swimming uses more air than standing still, and higher levels hold more. Bubble vents and a won battle fill it up. Low air brings panic and slower swimming, then drowning. Monsters run out of air too.",
        )],
    ),
    e(
        4,
        "Floating",
        &[(
            FIRST,
            "In the open field Page Up or RT floats up and Page Down or LT floats down. Going up takes air like swimming does. Walls, cliffs and roofs stop you. There is no floating in battle.",
        )],
    ),
    e(
        4,
        "Sharing air",
        &[(
            FIRST,
            "When somebody is about to run out of air in the field, friends swim over by themselves and give her some of their own. Push the stick and one of them pulls the group along. Jump breaks free.",
        )],
    ),
    e(
        5,
        "Unknown broadcast",
        &[
            (1, "\u{201c}The water will not distinguish between a Goddess, a monster or an ordinary citizen. Their titles will not protect them. Neither will their confidence.\u{201d}"),
            (1, "\u{201c}Remember that this was your decision. I will do what is necessary to ensure this world survives it.\u{201d}"),
            (HISTOIRE, "The voice was Buku-chan's."),
        ],
    ),
    e(
        5,
        "The Commander's warning",
        &[(
            RAN_RAN,
            "\u{201c}Yvoire, habla el Comandante Bukot. Envenena a Neptune y ir\u{e1}s a BUKOT. Inmediatamente. Esta es tu \u{fa}nica advertencia.\u{201d}\n\nYvoire, this is Commander Bukot. Poison Neptune and you will go to BUKOT. Immediately. This is your only warning.",
        )],
    ),
    e(
        5,
        "Planeptune Emergency Alert",
        &[
            (BROADCAST, "\u{201c}This is Aqua Purple Heart. This is not a bluff. Planeptune is underwater. Citizens of Planeptune and surrounding areas: stay where there is air.\u{201d}"),
            (
                BROADCAST,
                "\u{201c}There will be no jokes in this broadcast. No nap. No pudding. No work left for tomorrow. You have heard your Goddess promise to take things seriously before. You laughed. I laughed with you. I am not laughing.\u{201d}",
            ),
            (BROADCAST, "\u{201c}Nobody will skip this scene. Nobody will reload it. Restoration has begun. This water will leave my nation. I will never allow it to return.\u{201d}"),
        ],
    ),
];

/// Entries of a section that are known, and how many there are.
pub fn found(section: usize, seen: &Events) -> (usize, usize) {
    let all = ENTRIES.iter().filter(|x| x.section == section);
    (all.clone().filter(|x| x.show(seen).is_some()).count(), all.count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up_to(events: &[usize]) -> String {
        let mut seen = Events::default();
        events.iter().for_each(|n| seen.set(*n));
        ENTRIES.iter().filter_map(|x| x.show(&seen)).map(|s| format!("{} {}\n", s.name, s.texts.join(" "))).collect()
    }

    #[test]
    fn nothing_is_told_too_early() {
        assert_eq!(up_to(&[]), "");
        let first = up_to(&[1, 104, 117]);
        for name in ["Buku", "Bukot", "BUKOT", "Gabie", "Aqua", "Nepgear", "Uni", "Lowee"] {
            assert!(!first.contains(name), "{name}");
        }
        let second = up_to(&[1, 104, 117, 202]);
        for name in ["Buku-chan", "Gabie", "Aqua Purple", "Nepgear", "Uni "] {
            assert!(!second.contains(name), "{name}");
        }
        let fourth = up_to(&[1, 104, 117, 202, 212, 307, 308, 317, 321, 405]);
        for name in ["Gabie", "Nepgear", "Uni ", "Uni'", "supermax"] {
            assert!(!fourth.contains(name), "{name}");
        }
    }

    #[test]
    fn everything_opens_in_the_end_but_one_thing() {
        let mut seen = Events::default();
        (0..1000).for_each(|n| seen.set(n));
        assert!(ENTRIES.iter().all(|x| x.show(&seen).is_some_and(|s| !s.more)));
        assert!((0..SECTIONS.len()).all(|s| found(s, &seen).1 > 0));
        // Neptune must never learn of it, and neither does the player here
        assert!(!ENTRIES.iter().any(|x| x.parts.iter().any(|p| p.1.contains("2018"))));
    }
}
