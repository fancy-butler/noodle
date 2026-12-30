// Noodle — the tune library: collections, sets, your files, sound packs, search results.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// A .zip of charts dropped on the window: its tunes go into a folder of their own in the
    /// songs folder (e.g. songs/TKS Bb Charts/), and My files opens.
    pub(super) fn import_zip(&mut self, zip_path: &std::path::Path) {
        use std::io::Read;
        let name = zip_path.file_stem().map(|n| n.to_string_lossy().replace('_', " ")).unwrap_or_else(|| "Imported".into());
        let dest = sounds::user_dir().join("songs").join(&name);
        let res = (|| -> Result<usize, String> {
            let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
            let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Not a readable zip: {e}"))?;
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            let mut n = 0;
            for i in 0..z.len() {
                let mut e = z.by_index(i).map_err(|e| e.to_string())?;
                if e.is_dir() {
                    continue;
                }
                let Some(inner) = e.enclosed_name() else { continue };
                let Some(fname) = inner.file_name() else { continue };
                let ext = inner.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                if !["mid", "midi", "kar", "abc", "mscz", "mscx", "musicxml", "mxl", "xml", "pdf"].contains(&ext.as_str()) || fname.to_string_lossy().starts_with("._") {
                    continue;
                }
                let mut buf = Vec::new();
                e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                std::fs::write(dest.join(fname), buf).map_err(|e| e.to_string())?;
                n += 1;
            }
            Ok(n)
        })();
        match res {
            Ok(n) => {
                self.song_files = sounds::find_songs();
                self.song_note = Some(format!("✓ Added {n} tunes to My files › {name}"));
                self.tune_tab = 4;
                self.tunes_open = true;
            }
            Err(e) => self.song_err = Some(e),
        }
    }

    /// Files worth listing: a PDF whose MusicXML reading sits next to it shows once, as the reading.
    pub(super) fn visible_songs(&self) -> Vec<PathBuf> {
        self.song_files
            .iter()
            .filter(|p| {
                let pdf = p.extension().map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
                !(pdf && (p.with_extension("mxl").exists() || p.with_extension("musicxml").exists()))
            })
            .cloned()
            .collect()
    }

    /// Where a set's tune could come from: your files, the klezmer collection, The Session.
    /// Best first: (score, label, source).
    pub(super) fn set_candidates(&self, title: &str, limit: usize) -> Vec<(f32, String, crate::sets::Source)> {
        use crate::sets::{score, Source};
        let mut out: Vec<(f32, String, Source)> = Vec::new();
        for f in self.visible_songs() {
            let stem = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            // "Galitzaner Tenzil - Bb" → match on the name, not the part
            let name = stem.rsplit_once(" - ").map(|(a, _)| a.to_string()).unwrap_or(stem.clone());
            let sc = score(title, &name.replace('_', "'"));
            if sc > 0.3 {
                let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                out.push((sc + 0.05, format!("📁 {stem} ·{ext}"), Source::File(f.clone())));
            }
        }
        if let Some(book) = self.coll[0].book() {
            for t in &book.tunes {
                let sc = score(title, &t.name);
                if sc > 0.3 {
                    if let Some(v) = t.versions.first() {
                        out.push((sc, format!("🎻 {} ({}, klezmer collection)", t.name, v.key), Source::Abc("Klezmer collection".into(), v.text.clone())));
                    }
                }
            }
        }
        if let Some(book) = self.tunes.book() {
            for t in &book.tunes {
                let mut sc = score(title, &t.name);
                for a in &t.aliases {
                    sc = sc.max(score(title, a));
                }
                if sc > 0.5 {
                    out.push((sc - 0.05, format!("☘ {} ({}, The Session)", crate::session::display_name(&t.name), t.kind), Source::Abc("The Session".into(), t.abc(0))));
                }
            }
        }
        out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        out.truncate(limit);
        out
    }

    /// Look up every tune in a set that hasn't got a source yet.
    pub(super) fn set_match_all(&mut self, si: usize) {
        let titles: Vec<(usize, String)> = self.sets[si].items.iter().enumerate().filter(|(_, it)| !it.heading && it.source.is_none()).map(|(i, it)| (i, it.title.clone())).collect();
        for (i, t) in titles {
            // (the name without the key in brackets, the type after it or the other choice)
            let t = crate::sets::bare_name(&t);
            if let Some((sc, _, src)) = self.set_candidates(&t, 1).into_iter().next() {
                if sc >= 0.75 {
                    self.sets[si].items[i].source = Some(src);
                }
            }
        }
        crate::sets::save(&self.sets);
    }

    /// Load a set's tune and remember where we are in the set.
    pub(super) fn set_open_item(&mut self, si: usize, ii: usize) -> Option<crate::sets::Source> {
        let src = self.sets.get(si)?.items.get(ii)?.source.clone()?;
        self.set_play = Some((si, ii));
        Some(src)
    }

    /// The next tune in the set being practised (skips headings and tunes not found).
    pub(super) fn set_next(&mut self) {
        let Some((si, ii)) = self.set_play else { return };
        let n = self.sets.get(si).map(|s| s.items.len()).unwrap_or(0);
        for j in ii + 1..n {
            if self.sets[si].items[j].source.is_some() && !self.sets[si].items[j].heading {
                match self.set_open_item(si, j) {
                    Some(crate::sets::Source::File(f)) => self.load_song_path(&f),
                    Some(crate::sets::Source::Abc(_, t)) => self.load_abc(&t),
                    None => {}
                }
                return;
            }
        }
        self.set_play = None;
    }

    /// Tunes & songs › Sets: paste the setlist from the e-mail, Noodle finds the tunes, practise in order.
    pub(super) fn sets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<crate::sets::Source> {
        use crate::sets;
        let mut open = None;
        // the collections have to be loaded to be searched
        if matches!(self.coll[0].status(), crate::collections::Status::Idle) && crate::collections::downloaded(&crate::collections::SOURCES[0]) {
            self.coll[0].start(&crate::collections::SOURCES[0], false, ctx.clone());
        }
        if matches!(self.tunes.status(), crate::session::Status::Idle) && crate::session::downloaded() {
            self.tunes.start(false, ctx.clone());
        }
        ui.horizontal(|ui| {
            if !self.sets.is_empty() {
                self.set_cur = self.set_cur.min(self.sets.len() - 1);
                egui::ComboBox::from_id_salt("set_pick").selected_text(RichText::new(&self.sets[self.set_cur].name).strong()).width(260.0).show_ui(ui, |ui| {
                    for (i, st) in self.sets.iter().enumerate() {
                        ui.selectable_value(&mut self.set_cur, i, format!("{}  ({} tunes)", st.name, st.items.iter().filter(|x| !x.heading).count()));
                    }
                });
            }
            if ui.add(egui::Button::new(RichText::new("📋 Paste a setlist").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("Paste the list from the e-mail: one tune per line, \"First Set:\" lines become headings").clicked() {
                self.set_pasting = !self.set_pasting;
            }
            if ui.button("📥 Import a session's tune list").on_hover_text("Your session's tune spreadsheet, saved as text (File › Download › .tsv or .csv): every tune, its sets, its recordings and its ABC").clicked() {
                crate::pick::request(crate::pick::Kind::TuneList, "A session's tune list", "Tune list", &["tsv", "csv", "txt"], false);
            }
            if !self.sets.is_empty() {
                if ui.button("🔎 Find missing tunes").on_hover_text("Look up every tune that hasn't got a chart yet (after you add files)").clicked() {
                    let c = self.set_cur;
                    self.set_match_all(c);
                }
                if ui.small_button("🗑 Delete set").on_hover_text("Delete this set (the tunes stay in your library)").clicked() {
                    self.sets.remove(self.set_cur);
                    self.set_cur = 0;
                    self.set_play = None;
                    sets::save(&self.sets);
                }
            }
        });
        // a session's tune list, picked: every tune by type, and its sets
        if let Some(f) = crate::pick::take(crate::pick::Kind::TuneList).and_then(|v| v.into_iter().next()) {
            match std::fs::read(&f).map(|b| String::from_utf8_lossy(&b).to_string()) {
                Ok(text) => {
                    let tunes = sets::parse_tune_list(&text);
                    if tunes.is_empty() {
                        self.song_err = Some("No tunes in that file: it wants a heading row with a Tune column (and Type, Sets, YouTube, ABC if it has them)".into());
                    } else {
                        let name = if self.set_list_name.trim().is_empty() { f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "My session".into()) } else { self.set_list_name.trim().to_string() };
                        let first = self.sets.len();
                        self.sets.extend(sets::sets_from_list(&name, &tunes));
                        for c in first..self.sets.len() {
                            self.set_match_all(c);
                        }
                        self.set_cur = first;
                        self.song_err = None;
                        let abc = tunes.iter().filter(|t| t.abc.is_some()).count();
                        self.song_note = Some(format!("✓ {name}: {} tunes ({abc} with their notes on the list; the rest looked up)", tunes.len()));
                    }
                }
                Err(e) => self.song_err = Some(format!("Couldn't read that file: {e}")),
            }
        }
        if self.sets.is_empty() || self.set_pasting {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Session name for an imported tune list:").size(12.0).color(text_dim()));
                ui.add(egui::TextEdit::singleline(&mut self.set_list_name).hint_text("e.g. Tranzac Irish Sessions").desired_width(240.0));
            });
        }
        if self.set_pasting || self.sets.is_empty() {
            ui.label(RichText::new("Paste the setlist (the tune names, one per line). Noodle looks each one up in your files (charts, MuseScore, MIDI), the klezmer collection and The Session.").size(12.0).color(text_dim()));
            ui.add(egui::TextEdit::multiline(&mut self.set_paste).desired_rows(8).desired_width(f32::INFINITY).hint_text("Setlist for Nov. 18th!\nFirst Set:\nGoldenshteyn Freylekhs No. 17\nAi Raci Ku Ne Draci\n…"));
            ui.horizontal(|ui| {
                let make = ui.add(egui::Button::new(RichText::new("Make the set").strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Make the set from these tunes").clicked();
                if make && self.set_paste.trim().is_empty() {
                    self.song_err = Some("The setlist box is empty: click in it and paste (Ctrl+V), then Make the set".into());
                }
                if make && !self.set_paste.trim().is_empty() {
                    let (mut name, items) = sets::parse_setlist(&self.set_paste);
                    if name.is_empty() {
                        name = format!("Set {}", self.sets.len() + 1);
                    }
                    self.sets.push(sets::Set { name, items });
                    self.set_cur = self.sets.len() - 1;
                    let c = self.set_cur;
                    self.set_match_all(c);
                    self.set_paste.clear();
                    self.set_pasting = false;
                    self.song_err = None;
                    self.song_note = Some(format!("✓ Set made: {}", self.sets[c].name));
                }
                if ui.button("Cancel").on_hover_text("Don't make the set").clicked() {
                    self.set_pasting = false;
                }
                if let Some(e) = &self.song_err {
                    ui.label(RichText::new(e).color(BAD));
                }
            });
            if self.sets.is_empty() {
                return None;
            }
            ui.separator();
        }
        let si = self.set_cur.min(self.sets.len() - 1);
        let total = self.sets[si].items.iter().filter(|x| !x.heading).count();
        let found = self.sets[si].items.iter().filter(|x| !x.heading && x.source.is_some()).count();
        let learned = self.sets[si].items.iter().filter(|x| !x.heading && x.learned).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{found} of {total} tunes found · {learned} learned")).size(12.5));
            if found > 0 && ui.add(egui::Button::new(RichText::new("▶ Practise the set").strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Loads the first tune you haven't ticked as learned; ⏭ in the song bar goes to the next").clicked() {
                if let Some(i) = self.sets[si].items.iter().position(|x| !x.heading && x.source.is_some() && !x.learned).or_else(|| self.sets[si].items.iter().position(|x| x.source.is_some())) {
                    open = self.set_open_item(si, i);
                }
            }
        });
        if found < total {
            ui.label(RichText::new("Not found yet? My files › ➕ Add files… (the chart: PDF, MuseScore, MIDI), then 🔍 next to the tune.").size(11.5).color(text_dim()));
        }
        let mut changed = false;
        let mut remove = None;
        let mut swap = None;
        let mut find_pick: Option<(usize, sets::Source)> = None;
        let n_items = self.sets[si].items.len();
        egui::ScrollArea::vertical().max_height(380.0).id_salt("set_items").show(ui, |ui| {
            let mut num = 0;
            for i in 0..n_items {
                let it = self.sets[si].items[i].clone();
                if it.heading {
                    ui.add_space(6.0);
                    ui.label(RichText::new(it.title.to_uppercase()).size(12.5).strong().color(text_dim()));
                    continue;
                }
                num += 1;
                let playing = self.set_play == Some((si, i));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{num:>2}.")).monospace().color(text_dim()));
                    let mut l = it.learned;
                    if ui.checkbox(&mut l, "").on_hover_text("Learned").changed() {
                        self.sets[si].items[i].learned = l;
                        changed = true;
                    }
                    let title = RichText::new(&it.title).size(14.0).strong().color(if playing { YOURS } else { fg() });
                    match &it.source {
                        Some(src) => {
                            if ui.add(egui::Button::new(title).frame(false)).on_hover_text("Play this one").clicked() {
                                open = self.set_open_item(si, i);
                            }
                            let what = match src {
                                sets::Source::File(f) => format!("📁 {}", f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                                sets::Source::Abc(from, _) => format!("🎻 {from}"),
                            };
                            ui.label(RichText::new(what).size(11.0).color(text_dim()));
                        }
                        None => {
                            ui.label(title);
                            ui.label(RichText::new("not found").size(11.0).color(BAD));
                        }
                    }
                    for (k, l) in it.links.iter().enumerate() {
                        let label = if l.contains("youtu") { "▶ YouTube" } else { "▶ Listen" };
                        ui.hyperlink_to(RichText::new(if k == 0 { label.to_string() } else { format!("▶ {}", k + 1) }).size(11.5), l).on_hover_text(l);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Take it out of the set").clicked() {
                            remove = Some(i);
                        }
                        if ui.small_button("▼").on_hover_text("Move it down the set").clicked() && i + 1 < n_items {
                            swap = Some((i, i + 1));
                        }
                        if ui.small_button("▲").on_hover_text("Move it up the set").clicked() && i > 0 {
                            swap = Some((i - 1, i));
                        }
                        if ui.small_button("🔍").on_hover_text("Choose the chart for this tune").clicked() {
                            if self.set_find == Some(i) {
                                self.set_find = None;
                            } else {
                                self.set_find = Some(i);
                                self.set_find_q = it.title.clone();
                            }
                        }
                    });
                });
                if self.set_find == Some(i) {
                    egui::Frame::new().fill(card_bg()).corner_radius(6.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.set_find_q).hint_text("search by name").desired_width(280.0));
                        let cands = self.set_candidates(&self.set_find_q.clone(), 10);
                        if cands.is_empty() {
                            ui.label(RichText::new("Nothing by that name in your files or the collections.").size(11.5).color(text_dim()));
                        }
                        for (_, label, src) in cands {
                            if ui.selectable_label(it.source.as_ref() == Some(&src), label).on_hover_text("Play this version").clicked() {
                                find_pick = Some((i, src));
                            }
                        }
                    });
                }
            }
        });
        if let Some((i, src)) = find_pick {
            self.sets[si].items[i].source = Some(src);
            self.set_find = None;
            changed = true;
        }
        if let Some((a, b)) = swap {
            self.sets[si].items.swap(a, b);
            changed = true;
        }
        if let Some(i) = remove {
            self.sets[si].items.remove(i);
            changed = true;
        }
        if changed {
            sets::save(&self.sets);
        }
        open
    }

    /// Tunes & songs › My files: everything in the songs folders, by kind, with a search box.
    pub(super) fn my_files_tab(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut pick = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.file_search).hint_text("🔍 Search your files").desired_width(220.0));
            if ui.add(egui::Button::new(RichText::new("➕ Add files…").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("Charts (PDF), MuseScore, MusicXML, MIDI or ABC files, or a .zip of them").clicked() {
                crate::pick::request(crate::pick::Kind::Tunes, "Add tunes to Noodle", "Tunes and charts", &["pdf", "mscz", "mscx", "musicxml", "mxl", "xml", "mid", "midi", "kar", "abc", "zip"], true);
            }
            if ui.button("📂 Open the songs folder").on_hover_text("Put .mid, .mscz, .musicxml or .abc files in here").clicked() {
                let dir = sounds::user_dir().join("songs");
                let _ = std::fs::create_dir_all(&dir);
                let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(&dir).spawn();
            }
            if ui.button("↻ Rescan").on_hover_text("Look through your folders for new tunes again").clicked() {
                self.song_files = sounds::find_songs();
            }
        });
        let has_ms = crate::score::musescore().is_some();
        let has_omr = crate::score::audiveris().is_some();
        ui.label(
            RichText::new(if has_ms {
                "MIDI · MuseScore (.mscz) · MusicXML · ABC. Drag files onto the window to add them. MuseScore is installed, so its files open exactly as written."
            } else {
                "MIDI · MusicXML · ABC. Drag files onto the window to add them. MuseScore files (.mscz) open once MuseScore is installed (musescore.org)."
            })
            .size(11.5)
            .color(text_dim()),
        );
        if has_omr {
            ui.label(
                RichText::new("Sheet music PDFs: Audiveris reads them into notes (half a minute or so; check the result against the page — triplets and repeat endings are where it slips).")
                    .size(11.5)
                    .color(text_dim()),
            );
        }
        match self.omr.state() {
            crate::omr::State::Downloading(got, total) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let mb = |b: u64| b as f32 / 1_048_576.0;
                    let t = if total > 0 { format!("Getting the sheet-music reader… {:.0} of {:.0} MB", mb(got), mb(total)) } else { format!("Getting the sheet-music reader… {:.0} MB", mb(got)) };
                    ui.label(RichText::new(t).color(YOURS));
                });
                if total > 0 {
                    ui.add(egui::ProgressBar::new(got as f32 / total as f32).desired_width(320.0));
                }
            }
            crate::omr::State::Unpacking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Unpacking the sheet-music reader…").color(YOURS));
                });
            }
            st => {
                if let crate::omr::State::Failed(e) = &st {
                    ui.label(RichText::new(e).color(BAD).size(11.5));
                }
                if st == crate::omr::State::Done {
                    ui.label(RichText::new("✔ Sheet-music reader ready. Click any PDF to read it.").color(GOOD).size(11.5));
                }
                if !has_omr {
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("⬇ Get the sheet-music reader").color(Color32::BLACK).strong()).fill(YOURS))
                            .on_hover_text(format!("Downloads Audiveris {} (free, AGPL) into Noodle's own folder — about 70 MB, no install or admin rights needed.\n{}", crate::omr::VERSION, crate::omr::url()))
                            .clicked()
                        {
                            self.omr.start(Some(ui.ctx().clone()));
                        }
                        ui.label(RichText::new("Needed to turn sheet-music PDFs into notes · about 70 MB, one time").size(11.5).color(text_dim()));
                    });
                }
            }
        }
        ui.add_space(4.0);
        let q = self.file_search.to_lowercase();
        let kind = |p: &PathBuf| -> u8 {
            match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
                "mid" | "midi" | "kar" => 0,
                "abc" => 2,
                "pdf" => 3,
                _ => 1,
            }
        };
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            if self.song_files.is_empty() {
                ui.label(RichText::new(format!("No files yet. Drop some in {}", sounds::user_dir().join("songs").display())).color(text_dim()));
            }
            for (k, head) in [(0u8, "🎹  MIDI"), (1, "🎼  MuseScore & MusicXML"), (3, "📄  Sheet music (PDF): read by Audiveris"), (2, "📜  ABC")] {
                let visible = self.visible_songs();
                let files: Vec<&PathBuf> = visible.iter().filter(|p| kind(p) == k).filter(|p| q.is_empty() || p.file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)).collect();
                if files.is_empty() {
                    continue;
                }
                ui.label(RichText::new(head).size(12.5).strong().color(text_dim()));
                for f in files {
                    let n = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let cur = self.song.as_ref().map(|s| s.name == n).unwrap_or(false);
                    let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if ui.selectable_label(cur, RichText::new(format!("   {n}   ·{ext}")).size(13.5)).on_hover_text(f.display().to_string()).clicked() {
                        pick = Some(f.clone());
                    }
                }
                ui.add_space(4.0);
            }
        });
        pick
    }

    pub(super) fn tunes_window(&mut self, ctx: &egui::Context) {
        use crate::session::{self, Status};
        if !self.docked(1) {
            return;
        }
        if matches!(self.tunes.status(), Status::Idle) && session::downloaded() {
            self.tunes.start(false, ctx.clone());
        }
        let mut open = true;
        let mut load: Option<String> = None;
        self.dockable(egui::Window::new("🎵 Tunes & songs").open(&mut open).collapsible(false).resizable(true).default_size([860.0, 560.0]), 1).show(ctx, |ui| {
            // how ABC tunes play back (not for your MIDI/MuseScore files)
            if self.tune_tab != 4 && self.tune_tab != 5 { ui.horizontal(|ui| {
                let mut changed = false;
                changed |= ui.toggle_value(&mut self.s.abc_feel, "♩ Feel").on_hover_text("Accents and swing that fit the tune type: jig lilt, reel drive, hornpipe swing, waltz one, mazurka two").changed();
                changed |= ui.toggle_value(&mut self.s.abc_backing, "🎸 Backing").on_hover_text("Play the tune's chord symbols as an accompaniment, in the style of its time signature").changed();
                if self.s.abc_backing {
                    const BACK: [(&str, i32); 7] = crate::abc::BACKING_SOUNDS;
                    let cur = BACK.iter().find(|b| b.1 == self.s.abc_backing_prog).map(|b| b.0).unwrap_or("Guitar");
                    egui::ComboBox::from_id_salt("backing_prog").selected_text(cur).width(110.0).show_ui(ui, |ui| {
                        for (n, p) in BACK {
                            if ui.selectable_value(&mut self.s.abc_backing_prog, p, n).changed() {
                                changed = true;
                            }
                        }
                    });
                }
                if let Some(i) = &self.tune_info {
                    if !i.chords.is_empty() {
                        ui.label(RichText::new(format!("{} chord changes", i.chords.len())).size(11.0).color(text_dim()));
                    } else {
                        ui.label(RichText::new("this tune has no chord symbols").size(11.0).color(text_dim()));
                    }
                }
                if changed {
                    if let Some(t) = self.last_abc.clone() {
                        load = Some(t);
                    }
                }
            }); }
            ui.horizontal(|ui| {
                for (t, n) in [(5u8, "🗂 Sets".to_string()), (4u8, "📁 My files".to_string()), (0, "☘ The Session".to_string()), (3, format!("🎻 {}", crate::collections::SOURCES[0].tab)), (6, format!("♫ {}", crate::collections::SOURCES[1].tab)), (1, "✎ Paste ABC or jianpu".to_string())] {
                    if ui.selectable_label(self.tune_tab == t, RichText::new(n).size(14.0)).on_hover_text("Show this part of the library").clicked() {
                        self.tune_tab = t;
                    }
                }
                if !self.abc_file.is_empty() {
                    ui.selectable_value(&mut self.tune_tab, 2, RichText::new(format!("ABC file ({})", self.abc_file.len())).size(14.0));
                }
            });
            ui.label(RichText::new("Pick a tune → it loads in the song bar → press ▶, turn on Walk it, or play it in Game mode.").size(11.5).color(text_dim()));
            ui.separator();
            match self.tune_tab {
                5 => {
                    if let Some(src) = self.sets_tab(ui, ctx) {
                        match src {
                            crate::sets::Source::File(f) => self.load_song_path(&f),
                            crate::sets::Source::Abc(_, t) => load = Some(t),
                        }
                    }
                }
                4 => {
                    if let Some(f) = self.my_files_tab(ui) {
                        self.load_song_path(&f);
                    }
                }
                1 => {
                    ui.label(RichText::new("Paste a tune in ABC notation — from abcnotation.com, Norbeck's, FolkWiki, John Chambers' klezmer collection, a tune book, anywhere. Several tunes at once is fine.").size(12.0).color(text_dim()));
                    ui.label(RichText::new("Or type jianpu (numbered notation): 1=D 2/4 then the numbers — q5 a quaver, s5 a semiquaver, 5. dotted, 5 - held, 1' up an octave, 1, down, #4 b7, 0 a rest, | bars.").size(12.0).color(text_dim()));
                    self.jp_reader(ui);
                    let side = !self.jpr.pages.is_empty();
                    ui.horizontal_top(|ui| {
                        let w = if side { ui.available_width() * 0.45 } else { ui.available_width() };
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            egui::ScrollArea::vertical().id_salt("paste_box").max_height(if side { 620.0 } else { 360.0 }).show(ui, |ui| {
                                ui.add(egui::TextEdit::multiline(&mut self.abc_paste).font(egui::TextStyle::Monospace).desired_rows(if side { 26 } else { 16 }).desired_width(f32::INFINITY).hint_text("X:1\nT:Name\nM:6/8\nK:D\n|:FAA dAA|…\n\n— or jianpu —\n1=F 2/4\n3 q3 q5 | q6 q1' q1' q6 | 5 q5 q6 | 5 - |"));
                            });
                        });
                        if side {
                            self.jp_page_view(ui, 620.0);
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("▶ Load").on_hover_text("Load it to play along").clicked() {
                            let tunes = if crate::jianpu::looks_like(&self.abc_paste) {
                                match crate::jianpu::to_abc(&self.abc_paste) {
                                    Ok(a) => {
                                        // read it back in numbers, the way it was written
                                        self.s.jianpu = true;
                                        crate::abc::split_tunes(&a)
                                    }
                                    Err(e) => {
                                        self.load_err = Some(e);
                                        Vec::new()
                                    }
                                }
                            } else {
                                crate::abc::split_tunes(&self.abc_paste)
                            };
                            if tunes.len() > 1 {
                                self.abc_file = tunes;
                                self.tune_tab = 2;
                            } else if let Some(t) = tunes.first() {
                                load = Some(t.text.clone());
                            }
                        }
                        if ui.button("Clear").on_hover_text("Clear the search").clicked() {
                            self.abc_paste.clear();
                        }
                    });
                }
                3 => {
                    if let Some(t) = self.collection_tab(ui, ctx, 0) {
                        load = Some(t);
                    }
                }
                6 => {
                    if let Some(t) = self.collection_tab(ui, ctx, 1) {
                        load = Some(t);
                    }
                }
                2 => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for t in &self.abc_file {
                            if ui.selectable_label(false, &t.title).on_hover_text("Load this tune").clicked() {
                                load = Some(t.text.clone());
                            }
                        }
                    });
                }
                _ => match self.tunes.status() {
                    Status::Idle | Status::Failed(_) if !session::downloaded() || matches!(self.tunes.status(), Status::Failed(_)) => {
                        if let Status::Failed(e) = self.tunes.status() {
                            ui.label(RichText::new(e).color(BAD));
                        }
                        // the first visit: where tunes come from, side by side
                        ui.add_space(6.0);
                        ui.label(RichText::new("Where do you want tunes from?").size(18.0).strong());
                        ui.add_space(6.0);
                        ui.horizontal_top(|ui| {
                            let card = |ui: &mut egui::Ui, title: &str, body: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                                egui::Frame::new().fill(card_bg()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(300.0);
                                        ui.label(RichText::new(title).size(16.0).strong());
                                        ui.add(egui::Label::new(RichText::new(body).size(12.5).color(text_dim())).wrap());
                                        ui.add_space(6.0);
                                        add(ui);
                                    });
                                });
                            };
                            let mut go_session = false;
                            let mut go_klez = false;
                            let mut go_files = false;
                            card(ui, "☘ The Session", "Irish, Scottish and English trad: 11,000+ tunes from thesession.org, searchable by every name they go by. One 27 MB download, then it works offline.", &mut |ui| {
                                if ui.add(egui::Button::new(RichText::new("⬇ Get The Session's tunes").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text(format!("Saved in {}", session::dir().display())).clicked() {
                                    go_session = true;
                                }
                            });
                            card(ui, &format!("🎻 {}", crate::collections::SOURCES[0].tab), "A klezmer tune collection, ready to play along with.", &mut |ui| {
                                if ui.button("Open it").on_hover_text("Open it").clicked() {
                                    go_klez = true;
                                }
                            });
                            card(ui, "📁 Your own", "MIDI, ABC, MusicXML, MuseScore and PDF charts — your jam's setlist, your teacher's tunes. Drop them on the window, or add a folder.", &mut |ui| {
                                if ui.button("Open My files").on_hover_text("Open the folder with your own files").clicked() {
                                    go_files = true;
                                }
                            });
                            let mut go_rec = false;
                            card(ui, "🎧 A recording or YouTube link", "Learn it by ear: slow it down, loop the hard bit, and have Noodle write the melody down with chords.", &mut |ui| {
                                if ui.button("Open a recording").on_hover_text("Open a recording to slow down and loop").clicked() {
                                    go_rec = true;
                                }
                            });
                            if go_rec {
                                self.tunes_prac = true;
                            }
                            if go_session {
                                self.tunes.start(true, ctx.clone());
                            }
                            if go_klez {
                                self.tune_tab = 3;
                            }
                            if go_files {
                                self.tune_tab = 4;
                            }
                        });
                    }
                    Status::Working(msg) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(msg);
                        });
                    }
                    _ => {
                        let Some(book) = self.tunes.book() else {
                            ui.spinner();
                            return;
                        };
                        ui.horizontal(|ui| {
                            let te = ui.add(egui::TextEdit::singleline(&mut self.tune_q).hint_text(format!("🔍 search {} tunes and their other names…", book.tunes.len())).desired_width(300.0));
                            if te.changed() {
                                self.tune_sel = None;
                            }
                            let kind_label = if self.tune_kind.is_empty() { "All types".to_string() } else { self.tune_kind.clone() };
                            egui::ComboBox::from_id_salt("tune_kind").selected_text(kind_label).show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.tune_kind, String::new(), "All types");
                                for k in session::KINDS {
                                    ui.selectable_value(&mut self.tune_kind, k.to_string(), k);
                                }
                            });
                        });
                        let hits = session::search(&book, &self.tune_q, &self.tune_kind, 400);
                        if self.tune_sel.is_none() {
                            self.tune_sel = hits.first().copied();
                            self.tune_setting = 0;
                        }
                        let avail = (ui.available_height() - 40.0).max(300.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(380.0);
                                egui::ScrollArea::vertical().id_salt("tune_list").max_height(avail).show(ui, |ui| {
                                    if hits.is_empty() {
                                        ui.label(RichText::new("No tunes match.").color(text_dim()));
                                    }
                                    for &i in &hits {
                                        let t = &book.tunes[i];
                                        let key = t.settings.first().map(|s| session::pretty_mode(&s.mode)).unwrap_or_default();
                                        let sel = self.tune_sel == Some(i);
                                        let r = ui.selectable_label(sel, RichText::new(format!("{}   ·  {} · {}", session::display_name(&t.name), t.kind, key))).on_hover_text("Pick this tune (its versions show alongside)");
                                        if r.clicked() {
                                            self.tune_sel = Some(i);
                                            self.tune_setting = 0;
                                        }
                                        if r.double_clicked() {
                                            load = Some(t.abc(0));
                                        }
                                    }
                                });
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                let Some(t) = self.tune_sel.and_then(|i| book.tunes.get(i)) else { return };
                                ui.label(RichText::new(session::display_name(&t.name)).size(20.0).strong());
                                if !t.aliases.is_empty() {
                                    let a: Vec<&str> = t.aliases.iter().take(6).map(|s| s.as_str()).collect();
                                    ui.label(RichText::new(format!("Also: {}{}", a.join(" · "), if t.aliases.len() > 6 { " …" } else { "" })).size(12.0).color(text_dim()));
                                }
                                ui.label(format!("{} · {} · in {} tunebooks", t.kind, t.meter, t.pop));
                                let si = self.tune_setting.min(t.settings.len() - 1);
                                let s = &t.settings[si];
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("tune_setting").selected_text(format!("Setting {} of {} · {}", si + 1, t.settings.len(), session::pretty_mode(&s.mode))).width(260.0).show_ui(ui, |ui| {
                                        for (k, st) in t.settings.iter().enumerate() {
                                            ui.selectable_value(&mut self.tune_setting, k, format!("Setting {} · {} · {}", k + 1, session::pretty_mode(&st.mode), st.by));
                                        }
                                    });
                                    if ui.button(RichText::new("▶ Load").size(15.0)).on_hover_text("Load it to play along").clicked() {
                                        load = Some(t.abc(si));
                                    }
                                });
                                ui.hyperlink_to("Open on thesession.org", format!("https://thesession.org/tunes/{}#setting{}", t.id, s.id));
                                egui::ScrollArea::vertical().id_salt("tune_abc").max_height(avail - 110.0).show(ui, |ui| {
                                    ui.label(RichText::new(t.abc(si)).monospace().size(11.5));
                                });
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Tunes from The Session, shared by its community · data to {}", book.updated)).size(11.0).color(text_dim()));
                            if ui.small_button("↻ Update").on_hover_text("Get the newest copy of this collection").clicked() {
                                self.tunes.start(true, ctx.clone());
                            }
                            ui.hyperlink_to(RichText::new("♥ Support The Session").size(11.0), "https://thesession.org/donate");
                        });
                    }
                },
            }
        });
        if let Some(text) = load {
            self.load_abc(&text);
        }
        if !open {
            self.tunes_open = false;
        }
    }

    /// A downloaded ABC collection (John Chambers' klezmer tunes): returns ABC to load.
    pub(super) fn collection_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, si: usize) -> Option<String> {
        use crate::collections::{self as coll, Status, SOURCES};
        let src = &SOURCES[si];
        let mut load = None;
        // the search and selection are per collection
        if self.coll_src != si {
            self.coll_src = si;
            self.coll_q.clear();
            self.coll_kind.clear();
            self.coll_sel = None;
        }
        let lo = self.coll[si].clone();
        if matches!(lo.status(), Status::Idle) && coll::downloaded(src) {
            lo.start(src, false, ctx.clone());
        }
        match lo.status() {
            Status::Idle | Status::Failed(_) if !coll::downloaded(src) || matches!(lo.status(), Status::Failed(_)) => {
                if let Status::Failed(e) = lo.status() {
                    ui.label(RichText::new(e).color(BAD));
                }
                ui.label(src.blurb);
                ui.label(RichText::new(format!("Noodle downloads the tune files ({}) into\n{}", src.size, coll::dir(src).display())).size(12.0).color(text_dim()));
                if ui.button(RichText::new(src.button).size(15.0)).on_hover_text("Get this collection").clicked() {
                    lo.start(src, true, ctx.clone());
                }
            }
            Status::Working(msg) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(msg);
                });
            }
            _ => {
                let Some(book) = lo.book() else {
                    ui.spinner();
                    return None;
                };
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut self.coll_q).hint_text(format!("🔍 search {} {}…", book.tunes.len(), src.noun)).desired_width(300.0)).on_hover_text("Search by name, key or type").changed() {
                        self.coll_sel = None;
                    }
                    let kl = if self.coll_kind.is_empty() { "All types".to_string() } else if self.coll_kind == "★" { "★ Well known".to_string() } else { cap(&self.coll_kind) };
                    egui::ComboBox::from_id_salt("coll_kind").selected_text(kl).show_ui(ui, |ui| {
                        if ui.selectable_value(&mut self.coll_kind, String::new(), "All types").changed() {
                            self.coll_sel = None;
                        }
                        if !src.famous.is_empty() && ui.selectable_value(&mut self.coll_kind, "★".to_string(), "★ Well known").on_hover_text("The songs most people know by name: Jasmine Flower, Kangding Love Song, Zou Xikou…").changed() {
                            self.coll_sel = None;
                        }
                        for k in &book.kinds {
                            if ui.selectable_value(&mut self.coll_kind, k.clone(), cap(k)).changed() {
                                self.coll_sel = None;
                            }
                        }
                    });
                });
                let hits = coll::search_in(&book, Some(src), &self.coll_q, &self.coll_kind, 600);
                if self.coll_sel.is_none() {
                    self.coll_sel = hits.first().copied();
                    self.coll_ver = 0;
                }
                let avail = 430.0;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(380.0);
                        egui::ScrollArea::vertical().id_salt("coll_list").max_height(avail).show(ui, |ui| {
                            if hits.is_empty() {
                                ui.label(RichText::new("No tunes match.").color(text_dim()));
                            }
                            for &i in &hits {
                                let t = &book.tunes[i];
                                let key = t.versions.first().map(|v| v.key.as_str()).unwrap_or("");
                                let kind = if t.kind.is_empty() { String::new() } else { format!("  ·  {}", cap(&t.kind)) };
                                let label = match coll::famous(src, &t.name) {
                                    Some(en) if en.to_lowercase().replace(' ', "") != t.name.to_lowercase().replace(' ', "") => format!("★ {} ({en}){} · {}", t.name, kind, key),
                                    Some(_) => format!("★ {}{} · {}", t.name, kind, key),
                                    None => format!("{}{} · {}", t.name, kind, key),
                                };
                                let r = ui.selectable_label(self.coll_sel == Some(i), label).on_hover_text("Pick this tune");
                                if r.clicked() {
                                    self.coll_sel = Some(i);
                                    self.coll_ver = 0;
                                }
                                if r.double_clicked() {
                                    load = Some(t.versions[0].text.clone());
                                }
                            }
                        });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        let Some(t) = self.coll_sel.and_then(|i| book.tunes.get(i)) else { return };
                        ui.label(RichText::new(&t.name).size(20.0).strong());
                        let mut line = vec![];
                        if !t.kind.is_empty() {
                            line.push(cap(&t.kind));
                        }
                        if !t.meter.is_empty() {
                            line.push(t.meter.clone());
                        }
                        ui.label(line.join(" · "));
                        if !t.source.is_empty() {
                            ui.label(RichText::new(&t.source).size(12.0).color(text_dim()));
                        }
                        let vi = self.coll_ver.min(t.versions.len() - 1);
                        let v = &t.versions[vi];
                        ui.horizontal(|ui| {
                            if t.versions.len() > 1 {
                                egui::ComboBox::from_id_salt("coll_ver").selected_text(format!("Version {} of {} · K: {}", vi + 1, t.versions.len(), v.key)).width(260.0).show_ui(ui, |ui| {
                                    for (k, x) in t.versions.iter().enumerate() {
                                        ui.selectable_value(&mut self.coll_ver, k, format!("Version {} · K: {} · {}", k + 1, x.key, x.file));
                                    }
                                });
                            }
                            if ui.button(RichText::new("▶ Load").size(15.0)).on_hover_text("Load it to play along").clicked() {
                                load = Some(v.text.clone());
                            }
                            // jianpu or ABC under it (the Chinese songs default to jianpu)
                            let mut jp = self.s.jianpu || si == 1;
                            if ui.toggle_value(&mut jp, "123 Jianpu").on_hover_text("Show the tune in jianpu (numbered notation) instead of ABC").changed() {
                                self.s.jianpu = jp;
                            }
                        });
                        let jp = self.s.jianpu || si == 1;
                        let key = (si, self.coll_sel.unwrap_or(0), vi);
                        if jp && self.coll_jp.as_ref().map(|c| c.0 != key).unwrap_or(true) {
                            self.coll_jp = Some((key, crate::jianpu::from_abc(&v.text).unwrap_or_default()));
                        }
                        let shown = if jp { self.coll_jp.as_ref().map(|c| c.1.clone()).unwrap_or_default() } else { v.text.clone() };
                        if jp && ui.small_button("📋 Copy jianpu").on_hover_text("Copy the tune as jianpu (numbered notation)").clicked() {
                            ui.ctx().copy_text(shown.clone());
                        }
                        egui::ScrollArea::vertical().id_salt("coll_abc").max_height(avail - 110.0).show(ui, |ui| {
                            ui.label(RichText::new(&shown).monospace().size(if jp { 14.0 } else { 11.5 }));
                        });
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} · {} files", src.credit, book.files)).size(11.0).color(text_dim()));
                    if ui.small_button("↻ Update").on_hover_text("Get the newest copy of this collection").clicked() {
                        lo.start(src, true, ctx.clone());
                    }
                    ui.hyperlink_to(RichText::new("Collection home").size(11.0), src.home);
                });
            }
        }
        load
    }

    pub(super) fn packs_window(&mut self, ctx: &egui::Context) {
        use crate::packs::{self, Status, PACKS};
        // finished downloads: list them and switch to the new sound
        // Download all: keep two going until the queue is empty
        let busy = PACKS.iter().filter(|p| matches!(self.dl.status(p.name), Some(Status::Working(..)))).count();
        for _ in busy..2 {
            match self.dl_queue.pop_front() {
                Some(p) if !packs::installed(p) => self.dl.start(*p, ctx.clone()),
                Some(_) => {}
                None => break,
            }
        }
        for p in PACKS {
            if let Some(Status::Done(path)) = self.dl.status(p.name) {
                if !self.dl_seen.insert(p.name) {
                    continue;
                }
                if self.dl_bulk.contains(p.name) {
                    // part of Download all: just make it available
                    if matches!(p.src, packs::Src::Sf2(..)) {
                        self.sf_paths = sounds::find_soundfonts();
                    } else {
                        self.add_native_presets();
                    }
                } else if matches!(p.src, packs::Src::Sf2(..)) {
                    self.s.soundfont = Some(path.clone());
                    self.load_sf(path);
                } else {
                    self.add_native_presets();
                    self.category = Some(16);
                    self.set_preset(false, (sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                }
            }
        }
        // a recording turned into an instrument: list it, switch to it
        let done = self.rec_job.as_ref().and_then(|j| j.lock().unwrap().take());
        if let Some(r) = done {
            self.rec_job = None;
            match r {
                Ok((path, report)) => {
                    self.add_native_presets();
                    self.set_preset(false, (sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                    let mut rep = vec![format!("✓ Made {}", path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())];
                    rep.extend(report);
                    self.rec_report = Some(rep);
                }
                Err(e) => self.rec_report = Some(vec![format!("✕ {e}")]),
            }
        }
        if !self.packs_open && !self.docked(4) {
            return;
        }
        let mut open = true;
        let mut play: Option<(i32, i32)> = None;
        let mut sf: Option<PathBuf> = None;
        self.dockable(egui::Window::new("🎷 Get sounds").open(&mut open).collapsible(false).resizable(true).default_size([620.0, 600.0]).max_height(if self.docked(4) { 4000.0 } else { 700.0 }), 4).show(ctx, |ui| {
            ui.label(RichText::new("Real recorded instruments, free to download and use. Each one downloads on its own (5–150 MB each; pianos and basses are the big ones), straight from its makers. They appear under Samples in the sound list.").size(12.5).color(text_dim()));
            ui.label(RichText::new(format!("Saved in {}", packs::root().display())).size(11.0).color(text_dim()));
            ui.horizontal(|ui| {
                let missing: Vec<&'static packs::Pack> = PACKS.iter().filter(|p| !packs::installed(p)).collect();
                let queued = self.dl_queue.len();
                let busy = PACKS.iter().filter(|p| matches!(self.dl.status(p.name), Some(Status::Working(..)))).count();
                if queued + busy > 0 {
                    ui.add(egui::Spinner::new());
                    ui.label(RichText::new(format!("Downloading: {busy} now, {queued} waiting")).size(12.5));
                    if ui.button("Stop the rest").on_hover_text("Lets the current ones finish, cancels the waiting ones").clicked() {
                        self.dl_queue.clear();
                    }
                } else if missing.is_empty() {
                    ui.label(RichText::new("✓ You have every sound").color(GOOD));
                } else if ui
                    .add(egui::Button::new(RichText::new(format!("⬇ Download all ({} sounds)", missing.len())).strong().color(Color32::BLACK)).fill(YOURS))
                    .on_hover_text("Fetches every sound you don't have yet, two at a time. Several GB in total: on a fast connection, plan on a while.")
                    .clicked()
                {
                    for p in missing {
                        self.dl_bulk.insert(p.name);
                        self.dl_queue.push_back(p);
                    }
                }
            });
            // your own instrument from one recording of a scale
            ui.horizontal_wrapped(|ui| {
                let busy = self.rec_job.as_ref().map(|j| j.lock().unwrap().is_none()).unwrap_or(false);
                if busy {
                    ui.add(egui::Spinner::new());
                    ui.label("Listening through the recording…");
                } else if ui
                    .button(RichText::new("🎤 Make an instrument from a recording…").strong())
                    .on_hover_text("Recordings of an instrument playing its scale, one steady note at a time (half a second or more each); pick several to combine sessions. Noodle finds the notes, keeps the best take of each, loops them and adds the instrument under Samples. It stays on this computer.")
                    .clicked()
                {
                    crate::pick::request(crate::pick::Kind::Recordings, "One or more recordings of the same instrument", "Audio", &["wav", "flac", "mp3", "ogg", "m4a", "mp4", "aac"], true);
                }
                if let Some(files) = crate::pick::take(crate::pick::Kind::Recordings).filter(|f| !f.is_empty()) {
                    {
                        let f = files[0].clone();
                        let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "My instrument".into());
                        let job = std::sync::Arc::new(std::sync::Mutex::new(None));
                        self.rec_job = Some(job.clone());
                        let c = ctx.clone();
                        std::thread::spawn(move || {
                            let refs: Vec<&std::path::Path> = files.iter().map(|p| p.as_path()).collect();
                            let r = crate::rec_build::build_many(&refs, &name, &sounds::user_dir().join("instruments"), 70.0, 1600.0);
                            *job.lock().unwrap() = Some(r);
                            c.request_repaint();
                        });
                    }
                }
                ui.label(RichText::new("WAV, FLAC, MP3, OGG or M4A").size(11.0).color(text_dim()));
            });
            if let Some(rep) = &self.rec_report {
                for (i, l) in rep.iter().enumerate() {
                    ui.label(RichText::new(l).size(11.5).color(if i == 0 { GOOD } else { text_dim() }));
                }
            }
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut group = "";
                for p in PACKS {
                    if p.group != group {
                        group = p.group;
                        ui.add_space(6.0);
                        ui.label(RichText::new(group.to_uppercase()).size(12.0).strong().color(text_dim()));
                    }
                    ui.horizontal(|ui| {
                        let installed = packs::installed(p);
                        let st = self.dl.status(p.name);
                        ui.vertical(|ui| {
                            ui.set_width(390.0);
                            ui.label(RichText::new(p.name).size(14.5).strong());
                            ui.label(RichText::new(p.credit).size(11.0).color(text_dim()));
                        });
                        match st {
                            Some(Status::Working(n, t)) => {
                                ui.add(egui::ProgressBar::new(n as f32 / t.max(1) as f32).desired_width(150.0).text(format!("{n} / {t}")));
                            }
                            Some(Status::Failed(e)) if !installed => {
                                if ui.button("↻ Retry").on_hover_text(e.clone()).clicked() {
                                    self.dl.start(*p, ctx.clone());
                                }
                                ui.label(RichText::new("failed").color(BAD)).on_hover_text(e);
                            }
                            _ if installed => {
                                let path = packs::installed_path(p);
                                if ui.add(egui::Button::new(RichText::new("▶ Play").color(Color32::BLACK)).fill(GOOD)).on_hover_text("Play it").clicked() {
                                    if matches!(p.src, packs::Src::Sf2(..)) {
                                        sf = Some(path.clone());
                                    } else {
                                        play = Some((sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                                    }
                                }
                                ui.label(RichText::new("✓").color(GOOD));
                                if ui.small_button("🗑").on_hover_text("Remove").clicked() {
                                    packs::remove(p);
                                    self.dl_seen.remove(p.name);
                                    self.add_native_presets();
                                }
                            }
                            _ => {
                                if ui.button("⬇ Get").on_hover_text("Download it").clicked() {
                                    self.dl.start(*p, ctx.clone());
                                }
                            }
                        }
                    });
                }
                ui.add_space(10.0);
                ui.label(RichText::new("Got other instruments? Drop any .sfz or Decent Sampler .dspreset onto Noodle, or put them in the folder above. Pianobook's free Decent Sampler instruments (Irish Tin Whistle and friends) work too — download them from pianobook.co.uk.").size(12.0).color(text_dim()));
            });
        });
        if let Some(bp) = play {
            if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                self.add_native_presets();
            }
            self.category = Some(16);
            self.set_preset(false, bp);
        }
        if let Some(p) = sf {
            self.s.soundfont = Some(p.clone());
            self.load_sf(p);
        }
        if !open {
            self.packs_open = false;
        }
    }

    #[allow(dead_code)]
    pub(super) fn results(&mut self, ctx: &egui::Context) {
        if !self.show_results {
            return;
        }
        let Some(g) = self.game.as_ref() else { return };
        let (grade, acc, score, maxc, counts, wrong, total, name) = (g.grade(), g.accuracy(), g.score, g.max_combo, g.counts, g.wrong, g.total, g.name.clone());
        let best = self.s.g_best.get(&name).cloned();
        let mut again = false;
        let mut faster = false;
        let mut close = false;
        egui::Window::new("Results").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.vertical_centered(|ui| {
                let gc = match grade {
                    "S+" | "S" => YOURS,
                    "A" => GOOD,
                    "B" => ARP,
                    _ => BAD,
                };
                ui.label(RichText::new(grade).size(72.0).strong().color(gc));
                ui.label(RichText::new(format!("{:.1}%", acc * 100.0)).size(24.0));
                ui.label(RichText::new(&name).size(12.0).color(text_dim()));
            });
            ui.add_space(8.0);
            egui::Grid::new("res").num_columns(2).spacing([30.0, 4.0]).show(ui, |ui| {
                for (lbl, v, c) in [
                    ("Perfect", counts[1], YOURS),
                    ("Great", counts[2], GOOD),
                    ("Good", counts[3], ARP),
                    ("Miss", counts[4], BAD),
                    ("Wrong notes", wrong, BAD),
                ] {
                    ui.label(RichText::new(lbl).color(c));
                    ui.label(RichText::new(v.to_string()).monospace());
                    ui.end_row();
                }
                ui.label("Max combo");
                ui.label(RichText::new(format!("{maxc} / {total}")).monospace());
                ui.end_row();
                ui.label("Score");
                ui.label(RichText::new(score.to_string()).monospace());
                ui.end_row();
            });
            if let Some((b, bg)) = best {
                ui.label(RichText::new(format!("Personal best: {bg} · {:.1}%", b * 100.0)).color(YOURS));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                again = ui.button("↻ Again").on_hover_text("Play it again").clicked();
                faster = ui.button("⏩ Again, +5 bpm").on_hover_text("Again, 5 bpm faster").clicked();
                close = ui.button("Done").on_hover_text("Finished practising this one").clicked();
            });
        });
        let from_song = name.ends_with("· song");
        if again || faster {
            if faster {
                if from_song {
                    let sp = (self.p.song_speed.get() + 0.05).min(2.0);
                    self.p.song_speed.set(sp);
                } else {
                    self.s.g_bpm = (self.s.g_bpm + 5.0).min(240.0);
                }
            }
            self.start_game(from_song);
        } else if close {
            self.show_results = false;
        }
    }
}

/// "shanxi" → "Shanxi", for kinds and places shown in lists.
fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
