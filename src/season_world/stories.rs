use super::ActiveTheme;

pub const THEMES: [ActiveTheme; 7] = [
    ActiveTheme::Winter, ActiveTheme::Spring, ActiveTheme::Summer,
    ActiveTheme::Autumn, ActiveTheme::Halloween, ActiveTheme::NewYear, ActiveTheme::StarryNight,
];

/// One new page per catch. Both languages share the same saved progress.
pub fn story(theme: ActiveTheme, en: bool) -> [&'static str; 4] {
    use ActiveTheme::*;
    match (theme, en) {
        (Winter, false) => [
            "Schneespuren",
            "Im Schnee enden zwei Reihen winziger Spuren vor einer Walnussschale.",
            "Unter der Schale steckt ein Zettel. „Bitte anschieben!“",
            "Die Schale saust den Hang hinab. Zwei Mäuse winken aus ihrem Schlitten.",
        ],
        (Winter, true) => [
            "Tracks in the snow",
            "Two rows of tiny footprints end at a walnut shell in the snow.",
            "A note peeks out from under the shell. “A little push, please!”",
            "The shell races downhill. Two mice wave from their sled.",
        ],
        (Spring, false) => [
            "Der Bonsai",
            "Im Bonsai hängt eine Schaukel, kaum größer als ein Kirschblatt.",
            "Mit der ersten Blüte kommt eine Hummel und nimmt vorsichtig Platz.",
            "Beim dritten Schwung schneit es rosa Blüten. Die Hummel summt nach einer Zugabe.",
        ],
        (Spring, true) => [
            "The bonsai",
            "A swing no bigger than a cherry leaf hangs from the bonsai.",
            "The first blossom brings a bumblebee. She takes a careful seat.",
            "On the third swing, pink petals fall like snow. She hums for an encore.",
        ],
        (Summer, false) => [
            "Nachtlicht",
            "Am Strand blinkt ein Glühwürmchen in einem leeren Leuchtturm.",
            "Draußen auf dem Wasser blinkt ein zweites Licht zurück.",
            "Ein Papierschiff legt an. Die beiden löschen ihre Lichter und sehen den Sonnenaufgang.",
        ],
        (Summer, true) => [
            "Night light",
            "A firefly flashes inside an empty lighthouse on the beach.",
            "A second light flashes back from the water.",
            "A paper boat docks. The two switch off their lights and watch the sunrise.",
        ],
        (Autumn, false) => [
            "Blätterpost",
            "Auf einem goldenen Blatt steht in Schneckenschrift „An den Wind“.",
            "Der Wind wendet das Blatt. „Kannst du mich einmal um den Garten tragen?“",
            "Die Schnecke landet auf ihrem Salat. Auf dem Blatt steht jetzt „Danke!“",
        ],
        (Autumn, true) => [
            "Leaf mail",
            "A snail has written “To the wind” on a golden leaf.",
            "The wind turns it over. “Could you take me around the garden just once?”",
            "The snail lands on her lettuce. The leaf now reads “Thank you!”",
        ],
        (Halloween, false) => [
            "Spurensuche",
            "Vor der Tür liegt ein Kürbis. Sein Grinsen ist verschwunden.",
            "Eine Spur aus leuchtenden Kernen führt bis zum Spiegel.",
            "Ein kleiner Geist übt dort das Lächeln. Der Kürbis bekommt sein Grinsen zurück und einen Freund dazu.",
        ],
        (Halloween, true) => [
            "On the trail",
            "A pumpkin by the door has lost its grin.",
            "A trail of glowing seeds leads to the mirror.",
            "A little ghost is practising a smile. The pumpkin gets its grin back and gains a friend.",
        ],
        (NewYear, false) => [
            "Wunschfunken",
            "Kurz vor Mitternacht fällt ein letzter Funke in die leere Tasse.",
            "Im Dampf erscheinen drei Worte. „Bleib zum Frühstück.“",
            "Am Neujahrsmorgen steht eine zweite Tasse da. Es klingelt.",
        ],
        (NewYear, true) => [
            "Wish sparks",
            "Just before midnight a last spark lands in an empty cup.",
            "Three words appear in the steam. “Stay for breakfast.”",
            "On New Year’s morning there is a second cup. The doorbell rings.",
        ],
        (StarryNight, false) => [
            "Sternbilder",
            "Eine Sternschnuppe bleibt zwischen zwei Sternen hängen.",
            "Ein silberner Faden verbindet die drei zu einer Nadel.",
            "Die Nadel näht den ersten Sonnenstrahl an den Rand der Nacht.",
        ],
        (StarryNight, true) => [
            "Constellations",
            "A shooting star gets caught between two stars.",
            "A silver thread joins the three into a needle.",
            "The needle stitches the first ray of sunlight to the edge of night.",
        ],
    }
}

#[test]
fn seven_distinct_collections_with_three_bilingual_pages() {
    let mut ids = std::collections::HashSet::new();
    for theme in THEMES {
        assert!(ids.insert(crate::windows::collectible::item_for(theme).0));
        for (de, en) in story(theme, false).iter().zip(story(theme, true)) {
            assert_ne!(*de, en);
            assert!(!de.is_empty() && !en.is_empty());
        }
    }
}
