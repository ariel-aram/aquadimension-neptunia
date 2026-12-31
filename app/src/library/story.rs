//! What the story has reached and where the player is: read from a save, or from the note the mod writes while the game runs.
use std::path::Path;
use std::time::Duration;

/// Where the table of finished events starts in a save. Event N is bit N.
const TABLE: usize = 0x918;
/// The New Game+ cycle: 0 in a first playthrough.
const CYCLE: usize = 0xE38;
/// The Museum's scene list: a count, then 8 bytes for each scene, the first two its id.
const HISTORY: usize = 0xC0E14;
/// Scene ids only the mod has (tools_2d/museum_table.py).
const OWN_SCENES: std::ops::RangeInclusive<u32> = 201..=210;
/// The mod's scene list: id and story event.
#[rustfmt::skip]
const SCENES: [(u32, usize); 66] = [
    (1, 1), (2, 2), (3, 3), (4, 101), (5, 102), (6, 103), (7, 104), (8, 105), (9, 106), (10, 107), (11, 108), (12, 109), (13, 110), (14, 111), (15, 112), (16, 113), (17, 114), (18, 115), (19, 116), (21, 118), (23, 120), (22, 119), (24, 201), (25, 202), (27, 204), (32, 209), (33, 210), (34, 211), (35, 212), (56, 233), (57, 301), (58, 302), (59, 303), (60, 304), (61, 305), (62, 306), (63, 307), (64, 308), (65, 309), (66, 310), (67, 311), (68, 312), (69, 313), (70, 314), (71, 315), (72, 316), (73, 317), (76, 320), (77, 321), (87, 410), (80, 403), (81, 404), (82, 405), (102, 501), (201, 699), (202, 690), (203, 689), (204, 698), (205, 696), (206, 695), (207, 694), (208, 693), (209, 692), (210, 691), (160, 801), (161, 802),
];
/// Marks the mod's Shares part sets once per milestone. The original game never sets them.
const MARKS: std::ops::Range<usize> = 8000..8064;
/// Events only the mod has: the joke opening of New Game+, and Chapter 6 and 7.
const OWN: [usize; 9] = [121, 122, 123, 125, 689, 690, 691, 692, 699];

#[derive(Clone, PartialEq, Debug)]
pub struct Events(Vec<u8>);

impl Default for Events {
    fn default() -> Self {
        Events(vec![0; MARKS.end / 8])
    }
}

impl Events {
    pub fn of_save(sav: &[u8]) -> Option<Self> {
        let mut events = Events(sav.get(TABLE..TABLE + MARKS.end / 8)?.to_vec());
        events.add_cleared(sav);
        Some(events)
    }
    /// Clear Data resets the story events but keeps the Museum's list of scenes. When that list shows the mod's story
    /// was finished, its scenes count as seen.
    fn add_cleared(&mut self, sav: &[u8]) {
        let word = |at: usize| sav.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if !(1..100).contains(&word(CYCLE)) {
            return;
        }
        let ids: Vec<u32> = (0..word(HISTORY).min(512) as usize).map(|i| word(HISTORY + 4 + 8 * i) & 0xffff).collect();
        if !ids.iter().any(|id| OWN_SCENES.contains(id)) {
            return;
        }
        for (_, event) in SCENES.iter().filter(|(id, _)| ids.contains(id)) {
            self.set(*event);
        }
        // the missile strike that breaks Monster Cave open (117) is no Museum scene; whoever saw 118 has been through it
        if self.has(118) {
            self.set(117);
        }
    }
    pub fn has(&self, n: usize) -> bool {
        self.0.get(n / 8).is_some_and(|b| b >> (n % 8) & 1 == 1)
    }
    pub fn add(&mut self, other: &Events) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a |= b;
        }
    }
    pub fn set(&mut self, n: usize) {
        if let Some(b) = self.0.get_mut(n / 8) {
            *b |= 1 << (n % 8);
        }
    }
    /// The finished story events, without the marks.
    pub fn list(&self) -> Vec<usize> {
        (0..1000).filter(|n| self.has(*n)).collect()
    }
    /// The mod was in the game when this was saved. False only means that no trace of it was found.
    pub fn of_the_mod(&self) -> bool {
        MARKS.chain(OWN).any(|n| self.has(n))
    }
    /// The chapter of the mod's story. The game's own label stays at "Chapter 5" late in the story.
    pub fn chapter(&self) -> u32 {
        [(801, 8), (693, 7), (501, 6), (405, 5), (321, 4), (301, 3), (201, 2)].into_iter().find(|(e, _)| self.has(*e)).map_or(1, |(_, c)| c)
    }
}

const PLACES: [(u32, &str); 47] = [
    (1, "Virtua Forest"),
    (2, "Monster Cave"),
    (3, "West Wind Valley"),
    (4, "Below Halo Mountain"),
    (5, "Thelad Sanctuary"),
    (6, "BUKOT Supermax"),
    (8, "MS Mountain"),
    (9, "Marubaco Forest"),
    (10, "Halo Mountain"),
    (11, "Halo Mountain Peak"),
    (12, "Lowee Snowfield"),
    (13, "BUKOT Warehouse"),
    (14, "Hyrarule Snowfield"),
    (15, "Stella Plains"),
    (16, "Soulsac Cave"),
    (17, "Fantasy Zone"),
    (18, "Neo-Geofront"),
    (19, "Neo-Geofront Depths"),
    (20, "BUKOT Offices"),
    (21, "BUKOT Pool Depths"),
    (22, "M-Frontier Cave"),
    (23, "Virtua River"),
    (25, "Road to Celestia"),
    (26, "MS Mountain Peak"),
    (101, "Zeca Ruins No.1"),
    (102, "BUKOT Pool Deck"),
    (103, "Ortan Fields"),
    (104, "Toh-Kiden Cave"),
    (106, "Gravidaze Ruins"),
    (107, "Gunbreak Underground Cavern"),
    (109, "Duty Space"),
    (110, "Donkong Ruins"),
    (112, "Naasne Volcano"),
    (113, "Millenium Labryinth"),
    (114, "Kinest Range"),
    (116, "Yukawa Ruins"),
    (117, "Adjiten Forest Pass"),
    (118, "Uwii Ruins"),
    (120, "Zeca Ruins No.2"),
    (121, "Dees Snow Forest"),
    (123, "Graphic Pass"),
    (124, "Graphic Pass Peak"),
    (125, "Haneda Forest"),
    (126, "Nights' Dimension"),
    (127, "Noma Cave"),
    (128, "Naasne Volcano Depths"),
    (201, "Colosseum"),
];

pub fn place(dungeon: u32) -> Option<&'static str> {
    PLACES.iter().find(|p| p.0 == dungeon).map(|p| p.1)
}

/// The mod's note about the running game, in Underwater/Logs. One "key=value" per line.
pub const NOTE: &str = "Underwater/Logs/now.txt";

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Now {
    /// title, world, town, scene, field or battle
    pub doing: String,
    pub dungeon: u32,
    /// dry, clean, toxic or cold
    pub water: String,
    /// The leader's air in percent, while there is a gauge.
    pub air: Option<u32>,
    pub chapter: u32,
}

pub fn parse(text: &str) -> Option<Now> {
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim);
    Some(Now {
        doing: get("doing")?.to_string(),
        dungeon: get("dungeon").and_then(|v| v.parse().ok()).unwrap_or(0),
        water: get("water").unwrap_or("dry").to_string(),
        air: get("air").and_then(|v| v.parse().ok()).filter(|a| *a <= 100),
        chapter: get("chapter").and_then(|v| v.parse().ok()).unwrap_or(0),
    })
}

/// The note of the game that runs now. The mod renews it every few seconds, so an old one is from an earlier game.
pub fn now(root: &Path) -> Option<Now> {
    let file = root.join(NOTE);
    let age = std::fs::metadata(&file).ok()?.modified().ok()?.elapsed().unwrap_or_default();
    (age < Duration::from_secs(30)).then(|| std::fs::read_to_string(file).ok()).flatten().and_then(|s| parse(&s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_events_and_the_chapter() {
        let mut sav = vec![0u8; 0x2000];
        let mut set = |n: usize| sav[TABLE + n / 8] |= 1 << (n % 8);
        set(1);
        set(201);
        let e = Events::of_save(&sav).unwrap();
        assert!(e.has(201) && !e.has(202) && !e.of_the_mod());
        assert_eq!((e.chapter(), e.list()), (2, vec![1, 201]));
        let mut mine = Events::default();
        mine.set(8005);
        assert!(mine.of_the_mod());
        mine.set(501);
        mine.add(&e);
        assert_eq!(mine.chapter(), 6);
        assert!(Events::of_save(&[0; 100]).is_none());
    }
    #[test]
    fn clear_data_keeps_what_was_seen() {
        let mut sav = vec![0u8; HISTORY + 64];
        sav[CYCLE] = 1;
        sav[HISTORY] = 2;
        sav[HISTORY + 4] = 201; // event 699, only the mod has it
        sav[HISTORY + 12] = 160; // event 801
        let e = Events::of_save(&sav).unwrap();
        assert!(e.of_the_mod() && e.has(699));
        assert_eq!(e.chapter(), 8);
        sav[HISTORY + 12] = 21; // event 118
        assert!(Events::of_save(&sav).unwrap().has(117));
        sav[HISTORY + 4] = 24; // without a scene of the mod nothing counts
        assert!(!Events::of_save(&sav).unwrap().has(801));
    }
    #[test]
    fn reads_the_note() {
        let n = parse("doing=field\r\ndungeon=3\r\nwater=toxic\r\nair=87\r\nchapter=2\r\n").unwrap();
        assert_eq!((n.doing.as_str(), place(n.dungeon), n.air, n.chapter), ("field", Some("West Wind Valley"), Some(87), 2));
        assert_eq!(parse("doing=town\nair=-1").unwrap().air, None);
        assert!(parse("").is_none());
    }
}
