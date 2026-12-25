use super::tray::MenuCmd::{self, *};
use crate::dialogs::bi;
use crate::season_world::SeasonWorldConfig;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Page { Home, Care, Ai, Behavior, World, Themes, Effects, Snow, Hide, Games, Tricks }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Target { Run(MenuCmd), Go(Page), Back, Close }

pub(super) struct Item {
    pub label: &'static str,
    pub symbol: char, // Segoe MDL2 Assets
    pub target: Target,
    pub check: Option<bool>,
}

impl Item {
    fn new(label: &'static str, symbol: char, target: Target) -> Self {
        Self { label, symbol, target, check: None }
    }

    fn checked(mut self, checked: bool) -> Self {
        self.check = Some(checked);
        self
    }
}

pub(super) struct State {
    pub seasons_only: bool,
    pub sleeping: bool,
    pub ghost: bool,
    pub bed: bool,
    pub world: SeasonWorldConfig,
    /// "Alles ausblenden" timer is running.
    pub hidden: bool,
    /// Pet is indoors (cfg game.indoors).
    pub indoors: bool,
    pub village: bool,
    /// Story post has news (letter, day scene, or the egg still waiting).
    pub news: bool,
    pub toy: bool,
    pub giant: bool,
    pub explore: bool,
    pub pranks: bool,
}

impl State {
    pub fn root(&self) -> Page {
        if self.seasons_only { Page::World } else { Page::Home }
    }

    pub fn rows(&self, page: Page) -> Vec<Item> {
        use Item as I;
        use Page::*;
        use Target::*;
        let sw = &self.world;
        match page {
            Home => {
                let mut v = Vec::new();
                if self.hidden {
                    v.push(I::new(bi("Wieder einblenden","Show again"), '\u{E7B3}', Run(HideFor(0))));
                }
                v.extend([
                I::new(bi("Kylies Welt","Kylie’s world"), '\u{E80F}', Run(OpenLife)),
                if self.news {
                    I::new(bi("Post · neu","Post · new"), '\u{E715}', Run(OpenPost))
                } else {
                    I::new(bi("Post","Post"), '\u{E715}', Run(OpenPost))
                },
                I::new(bi("Unser Tag","Our day"), '\u{E787}', Run(OpenDay)),
                I::new(bi("Notizzettel anlegen","New sticky note"), '\u{E70B}', Run(NewStickyNote)),
                I::new(bi("Unser Jahr","Our year"), '\u{E8F1}', Run(OpenReview)),
                I::new(bi("Chat öffnen","Open chat"), '\u{E8BD}', Run(OpenChat)),
                if self.indoors {
                    I::new(bi("Nach draußen gehen","Go outside"), '\u{E706}', Run(ToggleIndoors))
                } else {
                    I::new(bi("Reingehen (Drinnen)","Go inside"), '\u{E80F}', Run(ToggleIndoors))
                },
                if self.village {
                    I::new(bi("Aus dem Dorf heim","Home from the village"), '\u{E80F}', Run(ToggleVillage))
                } else {
                    I::new(bi("Ins Dorf gehen","Go to the village"), '\u{E707}', Run(ToggleVillage))
                },
                I::new(bi("Pflege & Spielen","Care & play"), '\u{E7FC}', Go(Care)),
                I::new(bi("Rätsel & Geschichten","Riddles & stories"), '\u{E82D}', Go(Ai)),
                I::new(bi("Charaktere & Accessoires","Characters & accessories"), '\u{E77B}', Run(OpenTree)),
                I::new(bi("Freundschaft & Erinnerungen","Friendship & memories"), '\u{EB51}', Run(OpenFriendship)),
                I::new(bi("Verhalten","Behavior"), '\u{E9D2}', Go(Behavior)),
                I::new(bi("Saison-Welt","Season world"), '\u{E774}', Go(World)),
                I::new(bi("Einstellungen","Settings"), '\u{E713}', Run(OpenSettings)),
                I::new(bi("Nach Updates suchen","Check for updates"), '\u{E895}', Run(CheckUpdate)),
                I::new(bi("Beenden","Quit"), '\u{E7E8}', Run(Quit)),
                I::new(bi("Alles ausblenden …","Hide everything …"), '\u{ED1A}', Go(Hide)),
                ]);
                v
            }
            Care => vec![
                I::new(bi("Füttern","Feed"), '\u{E7EE}', Run(Feed)),
                I::new(bi("Streicheln & Spielen","Pet & play"), '\u{E76E}', Run(MenuCmd::Play)),
                I::new(bi("Desktop-Spiele","Desktop games"), '\u{E7FC}', Go(Games)),
                I::new(bi("Mit Kylie strecken","Stretch with Kylie"), '\u{E805}', Run(Stretch)),
                I::new(bi("Wollknäuel werfen","Throw yarn"), '\u{E735}', Run(Yarn)),
                I::new(bi("Laserpointer","Laser pointer"), '\u{E7C9}', Run(Laser)),
                I::new(bi("Polaroid aufnehmen","Take a Polaroid"), '\u{E722}', Run(Photo)),
            ],
            Games => vec![
                I::new(bi("Seifenblasen-Spiel","Bubble pop game"), '\u{E735}', Run(StartBubbles)),
                I::new(bi("Schneeball-Spiel","Snowball catch"), '\u{E9C8}', Run(StartSnowball)),
                I::new(bi("Verstecken spielen","Hide and seek"), '\u{E721}', Run(HideAndSeek)),
                I::new(bi("Tricks üben","Practise tricks"), '\u{E734}', Go(Tricks)),
                I::new(bi("Spielzeug-Icon","Toy icon"), '\u{E8B7}', Run(ToggleToy)).checked(self.toy),
                I::new(bi("Riesen-Kylie (heute)","Giant Kylie (today)"), '\u{E740}', Run(ToggleGiant)).checked(self.giant),
            ],
            Tricks => crate::app::play::Trick::ALL.into_iter().map(|t| I::new(t.label(), '\u{E734}', Run(MenuCmd::Trick(t)))).collect(),
            Ai => vec![
                I::new(bi("👁 Schau mal! (Vision)","👁 Take a look! (Vision)"), '\u{E7B3}', Run(VisionLook)),
                I::new(bi("KI-Rätsel","AI riddle"), '\u{E897}', Run(AiRiddle)),
                I::new(bi("Kurzgeschichte","Short story"), '\u{E82D}', Run(AiStory)),
                I::new(bi("Aufmunterung","Cheer me up"), '\u{EB51}', Run(AiBoost)),
            ],
            Behavior => vec![
                I::new(bi("Schlafmodus","Sleep mode"), '\u{E708}', Run(ToggleSleep)).checked(self.sleeping),
                I::new(bi("Durchklicken","Click through pet"), '\u{E7C9}', Run(ToggleGhost)).checked(self.ghost),
                I::new(bi("Körbchen anzeigen","Show bed"), '\u{E80F}', Run(ToggleBed)).checked(self.bed),
                I::new(bi("Fenster erkunden","Explore windows"), '\u{E737}', Run(ToggleExplore)).checked(self.explore),
                I::new(bi("Streiche erlauben","Allow pranks"), '\u{E76E}', Run(TogglePranks)).checked(self.pranks),
                I::new(bi("Schlummer-Timer","Snooze timer"), '\u{E916}', Run(OpenSnooze)),
            ],
            World => {
                let mut items = vec![
                    I::new(bi("Saison-Zentrale","Season hub"), '\u{E774}', Run(OpenSeasonHub)),
                    I::new(bi("Jahreszeit & Thema","Season & theme"), '\u{E790}', Go(Themes)),
                    I::new(bi("Effekte & Desktop","Effects & desktop"), '\u{E771}', Go(Effects)),
                ];
                if !self.seasons_only {
                    for (label, mode) in [
                        (bi("Katze und Welt","Cat and world"), "cat_and_world"),
                        (bi("Nur Saison-Welt","Season world only"), "world_only"),
                        (bi("Nur Katze","Cat only"), "cat_only"),
                    ] {
                        items.push(I::new(label, '\u{E7F4}', Run(SetWorldMode(mode))).checked(sw.mode == mode));
                    }
                }
                items.extend([
                    I::new(bi("Ereignis auslösen","Trigger event"), '\u{E768}', Run(TriggerSeasonEvent)),
                    I::new(bi("Objekt platzieren","Spawn prop"), '\u{E710}', Run(SpawnSeasonProp)),
                    I::new(bi("Ablagerungen räumen","Clear deposits"), '\u{E74D}', Run(ClearSeasonLedges)),
                    I::new(bi("Desktop wiederherstellen","Restore desktop"), '\u{E7A7}', Run(RestoreDesktopTheme)),
                ]);
                if self.seasons_only {
                    if self.hidden {
                        items.insert(0, I::new(bi("Wieder einblenden","Show again"), '\u{E7B3}', Run(HideFor(0))));
                    }
                    items.push(I::new(bi("Alles ausblenden …","Hide everything …"), '\u{ED1A}', Go(Hide)));
                    items.push(I::new(bi("Nach Updates suchen","Check for updates"), '\u{E895}', Run(CheckUpdate)));
                    items.push(I::new(bi("Beenden","Quit"), '\u{E7E8}', Run(Quit)));
                }
                items
            }
            Themes => [
                (bi("Automatisch","Automatic"), "auto", '\u{E787}'),
                ("Winter", "winter", '\u{E9C8}'),
                (bi("Frühling","Spring"), "spring", '\u{E81E}'),
                (bi("Sommer","Summer"), "summer", '\u{E706}'),
                (bi("Herbst","Autumn"), "autumn", '\u{E81E}'),
                ("Halloween", "halloween", '\u{E708}'),
                (bi("Silvester","New Year’s Eve"), "new_year", '\u{E735}'),
                (bi("Sternennacht","Starry night"), "starry_night", '\u{E734}'),
            ].into_iter().map(|(label,key,glyph)| I::new(label, glyph, Run(SetTheme(key))).checked(sw.theme == key)).collect(),
            Hide => [
                (bi("15 Minuten","15 minutes"), 15),
                (bi("30 Minuten","30 minutes"), 30),
                (bi("1 Stunde","1 hour"), 60),
                (bi("2 Stunden","2 hours"), 120),
                (bi("4 Stunden","4 hours"), 240),
            ].into_iter().map(|(label,m)| I::new(label, '\u{E916}', Run(HideFor(m)))).collect(),
            Snow => {
                let current = sw.snow.preset_key();
                crate::season_world::snow::PRESETS.into_iter()
                    .map(|(key,de,en)| I::new(bi(de,en), '\u{E9C8}', Run(SnowPreset(key))).checked(current == Some(key)))
                    .collect()
            }
            Effects => vec![
                I::new(bi("Schnee & Laub","Snow & leaves"), '\u{E9C8}', Run(ToggleParticles)).checked(sw.particles),
                I::new(bi("Schnee-Stärke","Snow strength"), '\u{E9C8}', Go(Snow)),
                I::new(bi("Lichterketten","String lights"), '\u{E793}', Run(ToggleLights)).checked(sw.string_lights),
                I::new(bi("Ablagerungen","Deposits"), '\u{E8FD}', Run(TogglePileup)).checked(sw.window_ledges),
                I::new(bi("Räum-Events","Clearing events"), '\u{E804}', Run(TogglePatrol)).checked(sw.patrol_clearer),
                I::new(bi("Interaktive Objekte","Interactive props"), '\u{E7C9}', Run(ToggleProps)).checked(sw.interactive_props),
                I::new(bi("Saison-Hintergrund","Season wallpaper"), '\u{E91B}', Run(ToggleWallpaper)).checked(sw.desktop_wallpaper),
                I::new(bi("Windows-Akzentfarben","Windows accent colors"), '\u{E790}', Run(ToggleWinColors)).checked(sw.windows_colors),
            ],
        }
    }
}

