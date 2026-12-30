//! Room album in the "Zuhause" tab: pictures of a pet's room, drawn from in-game art and kept as
//! PNG files in the app data folder, one subfolder per save. Nothing leaves this PC.

use super::*;
use crate::windows::house::{self, RoomView};
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

/// A full album refuses new pictures; it never throws an old one away by itself.
const MAX_PICTURES: usize = 24;

#[derive(Default)]
pub(super) struct AlbumUi {
    pose: &'static str,
    /// Not saved yet: the picture, its texture and the folder of the save it was taken in.
    preview: Option<(Pixmap, egui::TextureHandle, PathBuf)>,
    delete: Option<PathBuf>,
    /// None = unreadable; remembered, so a broken file is not decoded again every frame.
    thumbs: HashMap<PathBuf, Option<egui::TextureHandle>>,
}

fn folder(store: &MemoryStore) -> PathBuf {
    store.path.with_file_name("album").join(store.game_profile())
}

/// Our own pictures, newest first. A missing folder is an empty album.
fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Zimmer_") && n.ends_with(".png")))
        .collect();
    v.sort();
    v.reverse();
    v
}

/// Ok(None) = the album is full. Written beside its final name first, so a crash leaves no half picture.
fn save(dir: &Path, pm: &Pixmap) -> std::io::Result<Option<PathBuf>> {
    if list(dir).len() >= MAX_PICTURES {
        return Ok(None);
    }
    std::fs::create_dir_all(dir)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let path = (0..)
        .map(|n| dir.join(if n == 0 { format!("Zimmer_{stamp}.png") } else { format!("Zimmer_{stamp}_{n:02}.png") }))
        .find(|p| !p.exists())
        .expect("endless names");
    let png = pm.encode_png().map_err(std::io::Error::other)?;
    let tmp = dir.join("neu.tmp");
    let written = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, &png)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map(|_| Some(path))
}

/// A file that is already gone counts as deleted.
fn delete(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// None for anything that is not a picture of a sane size.
fn thumbnail(path: &Path) -> Option<egui::ColorImage> {
    let mut r = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
    r.limits(limits);
    let img = r.decode().ok()?.thumbnail(480, 130).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

fn date_label(path: &Path) -> String {
    let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches("Zimmer_");
    let stamp = stem.get(..19).and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d_%H-%M-%S").ok());
    stamp.map_or_else(|| stem.to_string(), |d| d.format(bi("%d.%m.%Y %H:%M", "%Y-%m-%d %H:%M")).to_string())
}

/// The room with its pet, as it looks right now.
pub(super) fn room_picture(cfg: &Config, p: &Pet, view: &RoomView) -> Option<Pixmap> {
    portrait(cfg, p, view, "")
}

fn portrait(cfg: &Config, p: &Pet, view: &RoomView, pose: &str) -> Option<Pixmap> {
    let worn = if p.id == 1 { cfg.get_str("fun.worn", "") } else { String::new() };
    let (stage, pct) = p.stage(Speed::from_cfg(cfg));
    let theme = crate::season_world::SeasonTheme::from_str(&cfg.get_str("season_world.theme", "auto")).resolve_now();
    house::picture(view, &p.species, &worn, stage.scale(), (stage == Stage::Egg).then_some(pct as f32), theme, pose)
}

impl LifeUi {
    pub(super) fn album_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, p: &Pet, view: &RoomView) {
        let dir = folder(store);
        // ponytail: reads the folder per frame (≤ 24 entries), so files removed by hand vanish at once.
        let pictures = list(&dir);
        self.album.thumbs.retain(|k, _| pictures.contains(k));
        section_card(ui, |ui| {
            ui.label(RichText::new(format!("{} ({}/{MAX_PICTURES})", bi("📷 Zimmeralbum", "📷 Room album"), pictures.len())).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bi(
                "Bilder aus dem Spiel, nur auf diesem PC gespeichert. Dein Desktop ist nie darauf.",
                "Pictures from the game, stored on this PC only. Your desktop is never in them.",
            )).color(COL_MUTED()).size(12.5));
            if self.album.preview.is_none() && pictures.len() < MAX_PICTURES && p.stage(Speed::from_cfg(cfg)).0 != Stage::Egg {
                ui.horizontal_wrapped(|ui| {
                    for (pose, label) in [("", bi("Porträt", "Portrait")), ("dance", bi("Tanz", "Dance")), ("groom", bi("Fellpflege", "Grooming")), ("sleep", bi("Träumen", "Dreaming"))] {
                        ui.selectable_value(&mut self.album.pose, pose, label);
                    }
                });
            }
            if self.album.preview.is_some() {
                self.album_preview(ui);
            } else if pictures.len() >= MAX_PICTURES {
                ui.label(RichText::new(bi("Das Album ist voll. Lösche ein Bild, dann ist wieder Platz.", "The album is full. Delete a picture to make room.")).color(COL_WARN()));
            } else if accent_button(ui, bi("📷 Zimmer fotografieren", "📷 Take a room picture")).clicked() {
                if let Some(pm) = portrait(cfg, p, view, self.album.pose) {
                    let tex = ui.ctx().load_texture("album_preview", pixmap_to_color_image(&pm), egui::TextureOptions::LINEAR);
                    self.album.preview = Some((pm, tex, dir.clone()));
                }
            }
            for path in &pictures {
                let tex = self.album.thumbs.entry(path.clone()).or_insert_with(|| {
                    thumbnail(path).map(|img| ui.ctx().load_texture(path.to_string_lossy(), img, egui::TextureOptions::LINEAR))
                });
                ui.push_id(path, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        match tex {
                            Some(tex) => {
                                ui.add(egui::Image::new(&*tex).max_width(ui.available_width().min(480.0)));
                            }
                            None => {
                                ui.label(RichText::new(bi("🖼 Dieses Bild ist nicht lesbar.", "🖼 This picture can’t be read.")).color(COL_WARN()));
                            }
                        }
                        ui.label(RichText::new(date_label(path)).color(COL_MUTED()).size(12.5));
                        if ui.button(bi("🗑 Löschen", "🗑 Delete")).clicked() {
                            self.album.delete = Some(path.clone());
                        }
                    });
                });
            }
        });
        self.album_delete(ui.ctx());
    }

    fn album_preview(&mut self, ui: &mut egui::Ui) {
        let Some((pm, tex, dir)) = &self.album.preview else { return };
        ui.label(RichText::new(bi("Vorschau – noch nicht gespeichert", "Preview – not saved yet")).color(COL_TEXT()));
        ui.add(egui::Image::new(tex).max_width(ui.available_width().min(960.0)));
        let (mut keep, mut drop) = (false, false);
        ui.horizontal_wrapped(|ui| {
            keep = accent_button(ui, bi("💾 Ins Album", "💾 Save to album")).clicked();
            drop = ui.button(bi("Verwerfen", "Discard")).clicked();
        });
        if keep {
            match save(dir, pm) {
                Ok(Some(_)) => {
                    drop = true;
                    self.say(bi("📷 Das Bild liegt im Album.", "📷 The picture is in the album."), true);
                }
                Ok(None) => self.say(bi("Das Album ist voll.", "The album is full."), false),
                Err(e) => self.say(format!("{} {e}", bi("Bild nicht gespeichert:", "Picture not saved:")), false),
            }
        }
        if drop {
            self.album.preview = None;
        }
    }

    #[cfg(test)]
    pub(super) fn album_probe(&mut self, cfg: &Config, store: &MemoryStore, saved: bool) {
        let view = house::view(cfg, store, 1).unwrap();
        let pm = house::picture(&view, "cat_mochi", "", 1.0, None, crate::season_world::ActiveTheme::Spring, "").unwrap();
        if saved {
            self.album.preview = None;
            self.album.delete = save(&folder(store), &pm).unwrap();
        } else {
            let tex = egui::Context::default().load_texture("probe", pixmap_to_color_image(&pm), Default::default());
            self.album.preview = Some((pm, tex, folder(store)));
        }
    }

    fn album_delete(&mut self, ctx: &egui::Context) {
        let Some(path) = self.album.delete.clone() else { return };
        let (mut ok, mut cancel) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("album_delete")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 48.0).clamp(200.0, 340.0));
            ui.heading(RichText::new(bi("Bild löschen?", "Delete picture?")).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(format!("{}\n{}", date_label(&path), bi("Das lässt sich nicht rückgängig machen.", "This can’t be undone."))).color(COL_TEXT()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ok = ui.button(bi("🗑 Endgültig löschen", "🗑 Delete for good")).clicked();
                cancel = accent_button(ui, bi("Behalten", "Keep")).clicked();
            });
        });
        if ok {
            match delete(&path) {
                Ok(()) => self.say(bi("Bild gelöscht.", "Picture deleted."), true),
                Err(e) => self.say(format!("{} {e}", bi("Nicht gelöscht:", "Not deleted:")), false),
            }
        }
        if ok || cancel || resp.should_close() {
            self.album.delete = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_is_bounded_per_profile_and_survives_broken_and_missing_files() {
        let store = game::test_store("album");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &store);
        let main = folder(&store);
        assert!(list(&main).is_empty(), "no folder yet");
        for piece in ["home:plant", "home:tree", "home:rug"] {
            store.with_db(|db| db.execute("INSERT INTO inventory VALUES('1', ?1, 1)", [piece])).unwrap();
            assert!(house::set_placed(&cfg, &store, 1, piece, true));
        }
        let view = house::view(&cfg, &store, 1).unwrap();
        let pm = house::picture(&view, "cat_mochi", "", 1.0, None, crate::season_world::ActiveTheme::Spring, "").unwrap();
        assert_ne!(pm.data(), house::picture(&view, "cat_mochi", "", 1.0, Some(0.5), crate::season_world::ActiveTheme::Spring, "").unwrap().data(), "an egg is drawn as an egg");
        let first = save(&main, &pm).unwrap().unwrap();
        assert!(thumbnail(&first).is_some());
        // Same second: a new name, never an overwritten picture. No temp file stays behind.
        assert_ne!(save(&main, &pm).unwrap().unwrap(), first);
        assert_eq!(std::fs::read_dir(&main).unwrap().count(), 2);
        // Broken files are listed (and count), so they can be deleted; foreign files are left alone.
        let broken = main.join("Zimmer_2020-01-01_00-00-00.png");
        std::fs::write(&broken, b"no png").unwrap();
        std::fs::write(main.join("notes.txt"), b"mine").unwrap();
        assert_eq!(list(&main).last(), Some(&broken));
        assert!(thumbnail(&broken).is_none());
        for n in list(&main).len()..MAX_PICTURES {
            assert!(save(&main, &pm).unwrap().is_some(), "{n}");
        }
        assert!(save(&main, &pm).unwrap().is_none(), "full: refused, nothing deleted");
        assert_eq!(list(&main).len(), MAX_PICTURES);
        assert!(delete(&broken).is_ok() && delete(&broken).is_ok(), "already gone is fine");
        assert!(save(&main, &pm).unwrap().is_some());
        // The other save has its own album.
        assert!(game::goals::set_mode(&cfg, &store, "sandbox"));
        assert_ne!(folder(&store), main);
        assert!(list(&folder(&store)).is_empty());
    }

    /// Clicks through the real card: nothing is written before "Ins Album", nothing deleted before the yes.
    #[test]
    fn preview_and_delete_wait_for_the_player() {
        let store = game::test_store("album_ui");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &store);
        let mut life = LifeUi::new();
        life.tab = 7;
        let ctx = egui::Context::default();
        let click = |life: &mut LifeUi, text| super::super::tests::click(&ctx, life, &cfg, &store, text);
        let dir = folder(&store);
        let shoot = ("📷 Zimmer fotografieren", "📷 Take a room picture");
        click(&mut life, shoot);
        assert!(life.album.preview.is_some() && list(&dir).is_empty(), "preview only");
        click(&mut life, ("Verwerfen", "Discard"));
        assert!(life.album.preview.is_none() && list(&dir).is_empty());
        click(&mut life, shoot);
        click(&mut life, ("💾 Ins Album", "💾 Save to album"));
        assert_eq!(list(&dir).len(), 1);
        click(&mut life, ("🗑 Löschen", "🗑 Delete"));
        click(&mut life, ("Behalten", "Keep"));
        assert!(life.album.delete.is_none() && list(&dir).len() == 1);
        click(&mut life, ("🗑 Löschen", "🗑 Delete"));
        click(&mut life, ("🗑 Endgültig löschen", "🗑 Delete for good"));
        assert!(list(&dir).is_empty());
    }
}
