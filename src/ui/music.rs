//! The Music tab, and the sound while the animation plays.

use super::{App, Show, style::*};
use crate::music::{self, Song, State};
use crate::project::*;
use crate::timeline;
use eframe::egui::*;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use std::num::NonZero;
use std::sync::Arc;

pub const FILES: [&str; 7] = ["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"];

/// A song running from some moment on.
struct Tape {
    song: Arc<Song>,
    at: usize,
}

impl Iterator for Tape {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let v = self.song.sound.samples.get(self.at)?;
        self.at += 1;
        Some(*v as f32 / 32768.0)
    }
}

impl rodio::Source for Tape {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.song.sound.samples.len().saturating_sub(self.at))
    }
    fn channels(&self) -> NonZero<u16> {
        NonZero::new(self.song.sound.channels).unwrap_or(NonZero::<u16>::MIN)
    }
    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(self.song.sound.rate).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

/// The loudspeaker, opened when it is first needed.
pub struct Speaker {
    pub on: bool,
    device: Option<MixerDeviceSink>,
    player: Option<Player>,
    /// What is played now: the file, where it started, and the frame last shown.
    playing: Option<(String, f32, u32)>,
}

impl Default for Speaker {
    fn default() -> Self {
        Self { on: true, device: None, player: None, playing: None }
    }
}

impl Speaker {
    pub fn stop(&mut self) {
        self.playing = None;
        // Dropping it ends the sound.
        self.player = None;
    }

    fn start(&mut self, song: Arc<Song>, second: f32) -> Result<(), String> {
        self.player = None;
        if self.device.is_none() {
            let mut device = DeviceSinkBuilder::open_default_sink().map_err(|e| format!("The song cannot be heard: {e}"))?;
            device.log_on_drop(false);
            self.device = Some(device);
        }
        let Some(device) = &self.device else { return Ok(()) };
        let ch = song.sound.channels.max(1) as usize;
        let at = (second.max(0.0) * song.sound.rate as f32) as usize * ch;
        let player = Player::connect_new(device.mixer());
        if cfg!(debug_assertions) && std::env::var_os("IFS_UI_SCRIPT").is_some() {
            player.set_volume(0.0);
        }
        player.append(Tape { song, at });
        self.player = Some(player);
        Ok(())
    }
}

/// What a step does, in words and as a picture.
const STEPS: [(&str, &str); 9] = [
    ("Swell", "The whole object grows and shrinks"),
    ("Pulse", "Every copy swells in its place"),
    ("Rise", "Copies come out as the music gets louder, like the bars of an equaliser"),
    ("Open", "The copies move apart"),
    ("Curl", "Every copy turns further from the last, so spirals wind up"),
    ("Spin", "Keeps turning, faster when the music is louder"),
    ("Jump", "Hops up, or away from what it grows on"),
    ("Colour", "The colours change"),
    ("Burst", "Bursts into dust and gathers again. How it flies is set on the right, under Scatter and gather."),
];
const SCENE: [(&str, &str); 2] = [("Glow", "Bright parts shine out, in the whole scene"), ("Zoom", "The camera moves in")];

fn picture(p: &Painter, r: Rect, i: usize, color: Color32) {
    let (c, u) = (r.center(), r.height() * 0.5);
    let s = Stroke::new(1.6, color);
    let faint = Stroke::new(1.2, color.gamma_multiply(0.5));
    let at = |x: f32, y: f32| c + vec2(x, y) * u;
    match i {
        0 => {
            p.circle_stroke(c, u * 0.35, s);
            p.circle_stroke(c, u * 0.75, faint);
        }
        1 => [(-0.9, 0.18), (-0.35, 0.3), (0.35, 0.42), (1.05, 0.24)].iter().for_each(|(x, r)| {
            p.circle_filled(at(*x, 0.0), u * r, color);
        }),
        2 => [0.5, 1.1, 1.5, 0.8, 0.35].iter().enumerate().for_each(|(k, h)| {
            p.rect_filled(Rect::from_min_max(at(k as f32 * 0.4 - 0.95, 0.75 - h), at(k as f32 * 0.4 - 0.65, 0.75)), 1.0, color);
        }),
        3 => [-1.0f32, -0.45, 0.0, 0.45, 1.0].iter().for_each(|x| {
            p.line_segment([at(*x, -0.6), at(*x, 0.6)], s);
        }),
        4 => {
            let line = (0..40).map(|k| k as f32 / 39.0).map(|t| c + Vec2::angled(t * 13.0) * u * 0.85 * t).collect();
            p.add(eframe::egui::Shape::line(line, s));
        }
        5 => {
            let line: Vec<Pos2> = (0..30).map(|k| c + Vec2::angled(k as f32 * 0.17) * u * 0.7).collect();
            let (end, way) = (line[29], Vec2::angled(29.0 * 0.17 + 1.57));
            p.add(eframe::egui::Shape::line(line, s));
            for side in [2.5, -2.5] {
                p.line_segment([end, end + Vec2::angled(way.angle() + side) * u * 0.4], s);
            }
        }
        6 => {
            p.circle_filled(at(0.0, -0.35), u * 0.28, color);
            p.line_segment([at(-0.7, 0.75), at(0.7, 0.75)], s);
            p.line_segment([at(0.0, 0.1), at(0.0, 0.5)], faint);
        }
        7 => [[235, 90, 90], [240, 190, 70], [80, 190, 230]].iter().enumerate().for_each(|(k, [r, g, b])| {
            p.circle_filled(at(k as f32 * 0.6 - 0.6, 0.0), u * 0.42, Color32::from_rgb(*r, *g, *b));
        }),
        8 => (0..22).for_each(|k| {
            let far = 0.3 + 0.6 * ((k * 37 % 22) as f32 / 22.0);
            p.circle_filled(c + Vec2::angled(k as f32 * 2.4) * u * far * vec2(1.4, 1.0), 1.4, color);
        }),
        9 => {
            p.circle_filled(c, u * 0.25, color);
            (0..8).for_each(|k| {
                let d = Vec2::angled(k as f32 * 0.785) * u;
                p.line_segment([c + d * 0.45, c + d * 0.85], s);
            });
        }
        _ => {
            p.rect_stroke(Rect::from_center_size(c, vec2(u * 2.0, u * 1.3)), 2.0, faint, StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c, vec2(u * 1.0, u * 0.65)), 2.0, s, StrokeKind::Middle);
        }
    }
}

/// Ready-made dances: name, what it is like, and the steps of object and scene.
type Style = (&'static str, &'static str, fn(&mut Dance, &mut Music));
const STYLES: [Style; 6] = [
    ("Heartbeat", "Swells with every beat", |d, m| {
        (d.size.amount, d.size.to, d.size.fade) = (0.25, MusicPart::Beat, 0.25);
        (m.glow.amount, m.zoom.amount, m.zoom.to) = (0.5, 0.15, MusicPart::Beat);
    }),
    ("Ripple", "Every beat runs through the copies", |d, m| {
        (d.pulse.amount, d.pulse.fade, d.ripple) = (0.9, 0.2, 1.2);
        m.glow.amount = 0.3;
    }),
    ("Equaliser", "Copies rise with the volume", |d, _| {
        (d.grow.amount, d.grow.fade, d.hue.amount) = (0.85, 0.2, 0.15);
    }),
    ("Dancer", "Hops, winds and turns", |d, _| {
        (d.jump.amount, d.jump.fade, d.curl.amount, d.spin.amount, d.ripple) = (0.5, 0.18, 0.4, 0.12, 0.3);
    }),
    ("Breathe", "Slow and dreamy, for quiet songs", |d, m| {
        (d.open.amount, d.open.to, d.open.fade) = (0.35, MusicPart::Volume, 1.2);
        (d.curl.amount, d.curl.fade) = (0.2, 1.2);
        (m.glow.amount, m.glow.to, m.glow.fade) = (0.5, MusicPart::Volume, 1.0);
    }),
    ("Fireworks", "Bursts on every beat", |d, m| {
        (d.scatter.amount, d.scatter.fade) = (0.45, 0.3);
        (m.glow.amount, m.glow.fade) = (0.8, 0.3);
    }),
];

fn time(seconds: f32) -> String {
    format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60)
}

/// The settings of one step that is on.
fn step(ui: &mut Ui, name: &str, s: &mut Step) {
    heading(ui, name);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let about = ["All of the music", "Drums and bass, the low sounds", "Voices and most instruments", "Cymbals and other high sounds", "Only when a beat strikes"];
        for (part, about) in MusicPart::ALL.iter().zip(about) {
            ui.selectable_value(&mut s.to, *part, part.label()).on_hover_text(about);
        }
    });
    slider(ui, "How much", &mut s.amount, 0.0..=2.0, 0.4, "", "0 turns it off");
    if name != "Spin" {
        slider(ui, "Fade", &mut s.fade, 0.03..=2.0, 0.25, " s", "How long it takes to die away. Short is snappy, long is smooth.");
    }
}

fn choice(ui: &mut Ui, size: Vec2, i: usize, (name, about): (&str, &str), s: &mut Step, usual: f32) {
    let on = s.amount != 0.0;
    let paint = |p: &Painter, r: Rect, hover: bool| picture(p, r.shrink(4.0), i, if on || hover { look().accent } else { look().dim });
    if tile(ui, size, name, on, paint).on_hover_text(about).clicked() {
        s.amount = if on { 0.0 } else { usual };
    }
}

impl App {
    /// Keep the sound with the picture.
    pub(super) fn follow_sound(&mut self) {
        let file = self.project.view.audio_file.clone();
        if !file.is_empty() {
            // Heard once, it is known from then on.
            music::fetch(&file);
        }
        let song = music::of(&file).filter(|_| self.playing && self.speaker.on);
        let Some(song) = song else {
            if self.speaker.playing.is_some() {
                self.speaker.stop();
            }
            return;
        };
        let start = self.project.music.start;
        let goes_on = self.speaker.playing.as_ref().is_some_and(|(f, s, last)| *f == file && *s == start && self.frame >= *last);
        if !goes_on {
            let second = music::second(&self.project.animation, start, self.frame as f32);
            if let Err(e) = self.speaker.start(song, second) {
                self.speaker.on = false;
                self.say(e, true);
                return;
            }
            // Opening the loudspeaker may have taken a moment.
            self.play_from = (std::time::Instant::now(), self.frame);
        }
        self.speaker.playing = Some((file, start, self.frame));
    }

    pub(super) fn choose_song(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Music", &FILES).pick_file() {
            self.project.view.audio_file = p.to_string_lossy().into_owned();
            self.project.music.start = 0.0;
        }
    }

    pub(super) fn music_tab(&mut self, ui: &mut Ui) {
        let file = self.project.view.audio_file.clone();
        if file.is_empty() {
            let choose = Button::new(RichText::new("Choose a song...").strong().color(look().on_accent)).fill(look().accent);
            if ui.add_sized([ui.available_width(), 32.0], choose).clicked() {
                self.choose_song();
            }
            note(ui, "MP3, WAV, M4A, FLAC or OGG. Dropping a file on the window works too. The song is also put into exported videos.");
            return;
        }
        let name = std::path::Path::new(&file).file_name().unwrap_or_default().to_string_lossy().into_owned();
        ui.add(Label::new(RichText::new(name).strong()).truncate());
        ui.horizontal(|ui| {
            if ui.button("Other song...").clicked() {
                self.choose_song();
            }
            if ui.button("Remove").clicked() {
                self.project.view.audio_file.clear();
            }
            ui.checkbox(&mut self.speaker.on, "Sound").on_hover_text("Hear it while playing here. Exported videos always have it.");
        });
        let song = match music::fetch(&file) {
            State::Listening => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Listening to the song...");
                });
                ui.ctx().request_repaint();
                None
            }
            State::Failed(e) => {
                ui.label(RichText::new(e).color(Color32::from_rgb(230, 110, 90)));
                if ui.button("Try again").clicked() {
                    music::forget(&file);
                }
                None
            }
            State::Ready(song) => Some(song),
        };
        if let Some(song) = &song {
            self.song_picture(ui, song);
        }

        heading(ui, "Ready-made dances");
        self.object_chips(ui);
        let n = self.object;
        grid(ui, 3, 0.0, STYLES.len(), |ui, size, i| {
            let (name, about, set) = STYLES[i];
            if ui.add_sized([size.x, 28.0], Button::new(name)).on_hover_text(about).clicked() {
                let mut dance = Dance::default();
                let mut scene = Music { start: self.project.music.start, ..Music::default() };
                set(&mut dance, &mut scene);
                self.project.shape_mut(n).dance = dance;
                self.project.music = scene;
                if !self.playing {
                    self.play();
                }
            }
        });

        heading(ui, &format!("How {} dances", self.object_name(n)));
        let before = self.project.dances();
        let dance = &mut self.project.shape_mut(n).dance;
        grid(ui, 3, 0.5, STEPS.len(), |ui, size, i| {
            let usual = [0.3, 0.6, 0.8, 0.4, 0.4, 0.2, 0.5, 0.3, 0.4][i];
            choice(ui, size, i, STEPS[i], dance.steps_mut()[i], usual);
        });
        for (s, (name, _)) in dance.steps_mut().into_iter().zip(STEPS) {
            if s.amount != 0.0 {
                step(ui, name, s);
            }
        }
        if dance.is_on() {
            heading(ui, "Ripple");
            slider(ui, "Takes", &mut dance.ripple, 0.0..=4.0, 0.0, " s", "The music reaches the first copy first and then runs on to the last. Colour changes all at once.");
            if dance.ripple > 0.0 && !crate::ifs::has_order(&self.project, n) {
                note(ui, "There is only one copy, so nothing can run through it. Raise Copies under Start.");
            }
        }

        heading(ui, "The whole scene");
        let m = &mut self.project.music;
        grid(ui, 3, 0.5, SCENE.len(), |ui, size, i| choice(ui, size, i + 9, SCENE[i], if i == 0 { &mut m.glow } else { &mut m.zoom }, 0.5));
        for (s, (name, _)) in [&mut m.glow, &mut m.zoom].into_iter().zip(SCENE) {
            if s.amount != 0.0 {
                step(ui, name, s);
            }
        }
        if !before && self.project.dances() && !self.playing {
            // It only shows while playing.
            self.play();
        }

        let Some(song) = song else { return };
        heading(ui, "Timing");
        slider(ui, "Begin at", &mut self.project.music.start, 0.0..=(song.seconds - 1.0).max(1.0), 0.0, " s", "Second of the song with which the animation starts");
        let start = self.project.music.start;
        ui.horizontal(|ui| {
            let left = song.seconds - start;
            if ui.button("Fill the song").on_hover_text(format!("Stretch all moves so that the animation lasts {}, to the end of the song", time(left))).clicked() && left > 1.0 {
                let whole: f32 = self.project.keyframes.items.iter().map(|k| k.duration).sum();
                self.project.keyframes.items.iter_mut().for_each(|k| k.duration = (k.duration * left / whole).clamp(0.1, 600.0));
            }
            let many = !song.beats.is_empty();
            if ui.add_enabled(many, Button::new("End moves on beats")).on_hover_text("Shift the end of every move to the nearest beat").clicked() {
                on_beats(&mut self.project, &song.beats);
            }
        });
        if !self.playing && self.show == Show::Selection {
            note(ui, "Poses are shown without the music. Press Play to see it dance.");
        }
    }

    /// The song from left to right, with its parts as they sound now.
    fn song_picture(&mut self, ui: &mut Ui, song: &Song) {
        let beat = if song.tempo > 0.0 { format!(", about {:.0} beats a minute", song.tempo) } else { String::new() };
        note(ui, &format!("{}{beat}", time(song.seconds)));
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 5.0, look().card);
        let a = &self.project.animation;
        let (from, long) = (self.project.music.start, timeline::total_frames(&self.project) as f32 / a.fps);
        let x = |s: f32| r.left() + r.width() * s / song.seconds;
        let used = Rect::from_min_max(pos2(x(from), r.top()), pos2(x(from + long).min(r.right()), r.bottom()));
        p.rect_filled(used, 0.0, look().accent.gamma_multiply(0.18));
        let count = (r.width() / 3.0) as usize;
        for (i, v) in song.outline(MusicPart::Volume, 0.0, song.seconds, count).iter().enumerate() {
            let at = pos2(r.left() + (i as f32 + 0.5) * r.width() / count as f32, r.center().y);
            let h = vec2(0.0, 1.0 + v * r.height() * 0.42);
            p.line_segment([at - h, at + h], Stroke::new(1.6, if used.contains(at) { look().accent } else { look().dim.gamma_multiply(0.6) }));
        }
        let now = music::second(a, from, self.frame as f32);
        p.line_segment([pos2(x(now), r.top()), pos2(x(now), r.bottom())], Stroke::new(1.5, look().strong));
        if response.on_hover_text("The coloured part is used. Click to begin somewhere else.").clicked()
            && let Some(q) = ui.input(|i| i.pointer.interact_pos())
        {
            self.project.music.start = ((q.x - r.left()) / r.width() * song.seconds).clamp(0.0, song.seconds - 1.0).max(0.0);
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        let w = r.width() / 5.0;
        for (i, part) in MusicPart::ALL.iter().enumerate() {
            let cell = Rect::from_min_size(r.min + vec2(w * i as f32, 0.0), vec2(w - 5.0, 9.0));
            let v = if self.show == Show::Selection && !self.playing { 0.0 } else { song.level(*part, now, 0.2) };
            let p = ui.painter();
            p.rect_filled(cell, 3.0, look().card);
            p.rect_filled(Rect::from_min_size(cell.min, vec2(cell.width() * v, cell.height())), 3.0, look().accent);
            p.text(cell.center_bottom() + vec2(0.0, 9.0), Align2::CENTER_CENTER, part.label(), FontId::proportional(10.5), look().dim);
        }
    }
}

/// Shift the ends of all moves to beats, in order and never two to one beat.
fn on_beats(p: &mut Project, beats: &[f32]) {
    let start = p.music.start;
    let mut wanted = start;
    let mut from = start;
    for k in &mut p.keyframes.items {
        wanted += k.duration;
        let near = beats.iter().copied().filter(|b| *b > from + 0.1).min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()));
        // Past the last beat there is nothing to hold on to.
        let end = near.filter(|b| (b - wanted).abs() < 2.0).unwrap_or(wanted.max(from + 0.1));
        k.duration = end - from;
        from = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays without a sound, when there are songs to try. Needs a loudspeaker.
    #[test]
    fn the_speaker_runs() {
        if std::env::var_os("IFS_SONGS").is_none() {
            return;
        }
        let song = Arc::new(music::hear(music::sample(5.0, 120.0)));
        let mut s = Speaker::default();
        s.start(song, 1.0).unwrap();
        let player = s.player.as_ref().unwrap();
        player.set_volume(0.0);
        std::thread::sleep(std::time::Duration::from_millis(800));
        let at = player.get_pos().as_secs_f32();
        assert!((0.5..1.2).contains(&at) && !player.empty(), "{at}");
    }

    #[test]
    fn moves_end_on_beats() {
        let mut p = Project::default();
        p.keyframes.items = [1.1, 0.2, 2.3, 9.0].map(|duration| Keyframe { duration, ..Keyframe::default() }).to_vec();
        p.music.start = 1.0;
        let beats: Vec<f32> = (0..12).map(|i| i as f32 * 0.5).collect();
        on_beats(&mut p, &beats);
        let ends: Vec<f32> = p.keyframes.items.iter().scan(1.0, |t, k| { *t += k.duration; Some(*t) }).collect();
        assert_eq!(ends[..3], [2.0, 2.5, 4.5]);
        assert!((ends[3] - 13.6).abs() < 1e-3, "{ends:?}");
    }
}
