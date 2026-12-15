// Noodle — Jam: play a tune on your real instrument with a band behind you. One click mutes
// the melody (it's yours now), puts a backing under it (the tune's own chords, or chords
// worked out from the melody when it has none — most session tunes), turns the mic on, and
// counts you in. Noodle listens: it scores the notes you hit, and with "Wait for me" it waits
// for your instrument, not your keyboard.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

#[derive(Default)]
pub(super) struct JamState {
    pub on: bool,
    /// the melody note sounding now (index into the song's notes), and whether you've hit it
    cur: Option<usize>,
    cur_hit: bool,
    pub hits: u32,
    pub notes: u32,
    /// last key sent to the engine as heard (so it's sent once per note)
    sent: Option<u8>,
}

impl App {
    /// Start or stop jamming on the loaded tune.
    pub(super) fn jam_toggle(&mut self) {
        if self.jam.on {
            self.jam.on = false;
            // the tune as it was (without the worked-out backing), the melody back to Noodle
            if let Some(t) = self.last_abc.clone() {
                self.load_abc(&t);
            }
            self.song_user = 0;
            self.p.song_user.store(0, Relaxed);
            return;
        }
        // the backing: rebuild the tune with it (an ABC tune), chords worked out if it has none
        self.jam.on = true;
        if let Some(t) = self.last_abc.clone() {
            self.load_abc(&t);
        }
        // the melody is yours
        self.song_user = 1;
        self.p.song_user.store(1, Relaxed);
        if self.mic.is_none() {
            self.set_listening(true);
        }
        self.jam = JamState { on: true, ..Default::default() };
        // from the top
        let _ = self.tx.send(Cmd::SongSeek(0.0));
        let _ = self.tx.send(Cmd::SongPlay(true));
    }

    /// Each frame while jamming: what you're playing against the melody note due now.
    pub(super) fn jam_tick(&mut self) {
        if !self.jam.on {
            return;
        }
        let Some(song) = self.song.clone() else {
            self.jam.on = false;
            return;
        };
        if self.song_user & 1 == 0 {
            // another tune loaded, or the melody handed back: the jam's over
            self.jam.on = false;
            return;
        }
        let pos = self.p.song_pos.get();
        // the melody note due now (channel 0)
        let cur = song.notes.iter().position(|n| n.ch == 0 && n.start <= pos + 0.02 && n.end > pos);
        if cur != self.jam.cur {
            if self.jam.cur.is_some() {
                self.jam.notes += 1;
                if self.jam.cur_hit {
                    self.jam.hits += 1;
                }
            }
            self.jam.cur = cur;
            self.jam.cur_hit = false;
            self.jam.sent = None;
        }
        // what the mic hears, matched by note name (a whistle an octave up still counts)
        let want = cur.map(|i| song.notes[i].key).or_else(|| {
            // waiting: the note it's waiting for
            if self.p.song_waiting.load(Relaxed) {
                song.notes.iter().find(|n| n.ch == 0 && n.start >= pos - 0.01).map(|n| n.key)
            } else {
                None
            }
        });
        if let (Some(w), Some(r)) = (want, self.reading(0)) {
            let k = r.written.round() as i32;
            let off = (r.written - k as f32).abs();
            if off < 0.4 && (k - w as i32).rem_euclid(12) == 0 {
                self.jam.cur_hit = true;
                if self.jam.sent != Some(w) {
                    let _ = self.tx.send(Cmd::Heard(w));
                    self.jam.sent = Some(w);
                }
            }
        }
        if self.p.song_playing.load(Relaxed) {
            self.egui_ctx.request_repaint();
        }
    }

    /// The Jam button and its score, in the tune bar.
    pub(super) fn jam_controls(&mut self, ui: &mut egui::Ui) {
        let on = self.jam.on;
        if big_toggle(ui, on, if on { "🎻 JAMMING" } else { "🎻 Jam" }, YOURS, Vec2::new(96.0, 22.0))
            .on_hover_text("Play this tune on your own instrument with a band behind you: the melody goes quiet (it's yours), a backing comes in — the tune's chords, or chords worked out from the melody — and Noodle listens through the mic and counts the notes you hit. Turn on \"Wait for me\" and it waits for you.")
            .clicked()
        {
            self.jam_toggle();
        }
        let mut d = self.s.jam_drums;
        if ui.toggle_value(&mut d, "🥁").on_hover_text("A hand drum under the jam (bodhrán-style), in the tune's rhythm: jig, reel, polka, waltz, slip jig, bulgar/freylekhs 3+3+2").changed() {
            self.s.jam_drums = d;
            if on {
                if let Some(t) = self.last_abc.clone() {
                    self.load_abc(&t);
                    self.song_user = 1;
                    self.p.song_user.store(1, Relaxed);
                }
            }
        }
        if on {
            let pct = if self.jam.notes > 0 { 100 * self.jam.hits / self.jam.notes } else { 0 };
            let now = match self.reading(0) {
                Some(r) => theory::note_name_oct(r.written.round().clamp(0.0, 127.0) as u8),
                None => "—".into(),
            };
            ui.label(RichText::new(format!("{} of {} notes ({pct}%) · hearing {now}", self.jam.hits, self.jam.notes)).color(if pct >= 80 { GOOD } else { YOURS }));
            if self.tune_info.as_ref().map(|i| i.chords_guessed).unwrap_or(false) {
                ui.label(RichText::new("chords worked out from the melody").size(11.0).color(text_dim())).on_hover_text("This tune has no chords written in it, so Noodle picked them, bar by bar, from the notes of the tune.");
            }
        }
    }
}
