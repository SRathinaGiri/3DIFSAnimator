//! Hearing a song: how loud its bass, middle and treble are, and when it beats.

use crate::project::{Animation, MusicPart, Project, Step};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

/// Moments listened to in every second.
const RATE: f32 = 100.0;
/// Longer songs are cut, in seconds.
const LONGEST: usize = 30 * 60;

/// The sound itself, to be played.
pub struct Sound {
    pub samples: Vec<i16>,
    pub channels: u16,
    pub rate: u32,
}

pub struct Song {
    pub sound: Sound,
    pub seconds: f32,
    /// Loudness from 0 to 1 at every moment, in the order of [`MusicPart::ALL`].
    levels: [Vec<f32>; 5],
    /// The same added up from the start, in seconds.
    sums: [Vec<f32>; 5],
    /// When it beats, in seconds.
    pub beats: Vec<f32>,
    /// Beats in a minute, or 0 where there is no steady one.
    pub tempo: f32,
}

#[derive(Clone)]
pub enum State {
    Listening,
    Ready(Arc<Song>),
    Failed(String),
}

/// Songs an export needs, which stay until it is done.
static HELD: Mutex<Vec<String>> = Mutex::new(vec![]);

/// Keeps a song from being forgotten.
pub struct Hold(String);

impl Hold {
    pub fn new(file: &str) -> Self {
        HELD.lock().unwrap_or_else(|e| e.into_inner()).push(file.into());
        Self(file.into())
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = held.iter().position(|h| *h == self.0) {
            held.swap_remove(i);
        }
    }
}

static HEARD: RwLock<Vec<(String, State)>> = RwLock::new(vec![]);

fn put(file: &str, state: State) {
    let mut heard = HEARD.write().unwrap_or_else(|e| e.into_inner());
    heard.retain(|h| h.0 != file);
    // Sound takes room, so only the latest songs stay.
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let mut extra = heard.iter().filter(|h| !held.contains(&h.0)).count().saturating_sub(2);
    heard.retain(|h| {
        let goes = extra > 0 && !held.contains(&h.0);
        extra -= goes as usize;
        !goes
    });
    heard.push((file.to_owned(), state));
}

fn state(file: &str) -> Option<State> {
    HEARD.read().unwrap_or_else(|e| e.into_inner()).iter().find(|h| h.0 == file).map(|h| h.1.clone())
}

/// A song that has been listened to already.
pub fn of(file: &str) -> Option<Arc<Song>> {
    if file.is_empty() {
        return None;
    }
    match state(file) {
        Some(State::Ready(song)) => Some(song),
        _ => None,
    }
}

/// Listen to a song in the background, unless that was done before.
pub fn fetch(file: &str) -> State {
    state(file).unwrap_or_else(|| {
        put(file, State::Listening);
        let file = file.to_owned();
        std::thread::spawn(move || {
            let heard = std::panic::catch_unwind(|| listen(Path::new(&file))).unwrap_or_else(|_| Err("this file could not be read".into()));
            put(&file, heard.map_or_else(State::Failed, |s| State::Ready(Arc::new(s))));
        });
        State::Listening
    })
}

/// Try a file again that could not be read.
pub fn forget(file: &str) {
    HEARD.write().unwrap_or_else(|e| e.into_inner()).retain(|h| h.0 != file);
}

/// Listen now to the song a project dances to.
pub fn ready(p: &Project) -> Result<(), String> {
    let file = p.view.audio_file.as_str();
    if file.is_empty() || !p.dances() || of(file).is_some() {
        return Ok(());
    }
    put(file, State::Ready(Arc::new(listen(Path::new(file))?)));
    Ok(())
}

/// Read a file and listen to all of it.
pub fn listen(path: &Path) -> Result<Song, String> {
    if !path.is_file() {
        return Err(format!("the song {} was not found", path.display()));
    }
    let sound = decode(path).or_else(|e| with_ffmpeg(path).ok_or(e))?;
    if sound.samples.len() < sound.rate as usize / 4 {
        return Err(format!("{} holds no sound", path.display()));
    }
    Ok(hear(sound))
}

fn decode(path: &Path) -> Result<Sound, String> {
    use rodio::Source;
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| fail(&e))?;
    let source = rodio::Decoder::try_from(file).map_err(|e| fail(&e))?;
    let (channels, rate) = (source.channels().get(), source.sample_rate().get());
    let most = LONGEST * rate as usize * channels as usize;
    let samples = source.take(most).map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
    Ok(Sound { samples, channels, rate })
}

/// For the few kinds of files not known here.
fn with_ffmpeg(path: &Path) -> Option<Sound> {
    let mut cmd = std::process::Command::new(crate::export::ffmpeg()?);
    cmd.args(["-loglevel", "error", "-i"]).arg(path).args(["-t", &LONGEST.to_string(), "-f", "s16le", "-ac", "2", "-ar", "44100", "-"]);
    cmd.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok().filter(|o| o.status.success())?.stdout;
    let samples = out.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    Some(Sound { samples, channels: 2, rate: 44100 })
}

/// The strength of every pitch in a piece of sound whose length is a power of two.
fn spectrum(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (step_im, step_re) = (-TAU / len as f32).sin_cos();
        for start in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in start..start + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * wr - im[m] * wi, re[m] * wi + im[m] * wr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (wr, wi) = (wr * step_re - wi * step_im, wr * step_im + wi * step_re);
            }
        }
        len *= 2;
    }
    for k in 0..n / 2 {
        re[k] = (re[k] * re[k] + im[k] * im[k]).sqrt() / n as f32;
    }
}

/// The value that a part of all others stays below.
fn rank(values: &[f32], part: f32) -> f32 {
    let mut v = values.to_vec();
    let i = ((v.len() - 1) as f32 * part) as usize;
    *v.select_nth_unstable_by(i, f32::total_cmp).1
}

pub fn hear(sound: Sound) -> Song {
    let ch = sound.channels.max(1) as usize;
    let mono: Vec<f32> = sound.samples.chunks_exact(ch).map(|c| c.iter().map(|v| *v as f32).sum::<f32>() / (ch as f32 * 32768.0)).collect();
    let rate = sound.rate as f32;
    let seconds = mono.len() as f32 / rate;
    let moments = (seconds * RATE).ceil() as usize + 1;
    let size = ((rate / 22.0) as usize).next_power_of_two();
    let window: Vec<f32> = (0..size).map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos()).collect();
    // Bass, middle, treble, in Hz.
    let edges = [25.0, 160.0, 2500.0, 14000.0].map(|f: f32| ((f / rate * size as f32) as usize).clamp(1, size / 2));
    // Bands in which a sudden rise is a beat; the low ones count most.
    let steps: Vec<usize> = [25.0, 70.0, 120.0, 250.0, 600.0, 1500.0, 4000.0, 10000.0].map(|f: f32| ((f / rate * size as f32) as usize).clamp(1, size / 2)).to_vec();
    const WEIGHT: [f32; 7] = [3.0, 3.0, 1.5, 0.8, 0.4, 0.2, 0.08];
    let looks: Vec<([f32; 4], [f32; 7])> = (0..moments)
        .into_par_iter()
        .map(|m| {
            let from = (m as f32 / RATE * rate) as isize - size as isize / 2;
            let mut re: Vec<f32> = (0..size).map(|i| mono.get((from + i as isize) as usize).copied().unwrap_or(0.0) * window[i]).collect();
            let mut im = vec![0.0; size];
            spectrum(&mut re, &mut im);
            let sum = |a: usize, b: usize| re[a..b.max(a + 1).min(size / 2)].iter().map(|v| v * v).sum::<f32>().sqrt();
            let [a, b, c, d] = edges;
            ([sum(a, d), sum(a, b), sum(b, c), sum(c, d)], std::array::from_fn(|i| sum(steps[i], steps[i + 1])))
        })
        .collect();

    let loudest = looks.iter().map(|l| l.0[0]).fold(0.0, f32::max).max(1e-6);
    let mut levels: [Vec<f32>; 5] = std::array::from_fn(|b| {
        if b == 4 {
            return vec![0.0; moments];
        }
        let v: Vec<f32> = looks.iter().map(|l| l.0[b]).collect();
        // From what is always there to nearly the loudest.
        let (low, high) = (rank(&v, 0.15), rank(&v, 0.97));
        let span = (high - low).max(high * 0.3).max(loudest * 0.01);
        v.iter().map(|x| ((x - low) / span).clamp(0.0, 1.0)).collect()
    });

    let quiet = loudest * 0.004;
    let rise: Vec<f32> = (0..moments)
        .map(|m| {
            // The window sees a sound coming, so compare a little way back.
            let Some(before) = m.checked_sub(3) else { return 0.0 };
            (0..7).map(|b| ((looks[m].1[b] + quiet) / (looks[before].1[b] + quiet)).ln().max(0.0) * WEIGHT[b] * (looks[m].1[b] / loudest).sqrt()).sum()
        })
        .collect();
    let strong = rank(&rise, 0.985).max(1e-3);
    let mut beats: Vec<(usize, f32)> = vec![];
    for m in 1..moments.saturating_sub(1) {
        let around = &rise[m.saturating_sub(7)..(m + 8).min(moments)];
        let wide = &rise[m.saturating_sub(50)..(m + 50).min(moments)];
        let usual = wide.iter().sum::<f32>() / wide.len() as f32;
        let v = rise[m];
        if v > 0.3 * strong && v > usual * 2.0 && around.iter().all(|a| *a <= v) && beats.last().is_none_or(|b| m - b.0 >= 18) {
            beats.push((m, (v / strong).clamp(0.4, 1.0)));
        }
    }
    let tempo = tempo(&rise);
    if tempo > 0.0 {
        beats = tapped(&rise, strong, RATE * 60.0 / tempo);
    }
    beats.iter().for_each(|(m, v)| levels[4][*m] = *v);

    let sums = std::array::from_fn(|b| {
        let mut sum = 0.0;
        levels[b]
            .iter()
            .map(|v| {
                let before: f32 = sum;
                sum += v / RATE;
                before
            })
            .collect()
    });
    Song { sound, seconds, levels, sums, beats: beats.iter().map(|b| b.0 as f32 / RATE).collect(), tempo }
}

/// Beats as someone tapping along would find them: on strong rises, and always
/// about as far apart as the tempo says.
fn tapped(rise: &[f32], strong: f32, period: f32) -> Vec<(usize, f32)> {
    let v: Vec<f32> = rise.iter().map(|r| (r / strong).min(1.5)).collect();
    let (near, far) = ((period * 0.6) as usize, (period * 1.6) as usize);
    // The best way to have tapped up to every moment, and the tap before it.
    let mut best: Vec<(f32, usize)> = Vec::with_capacity(v.len());
    for m in 0..v.len() {
        let from = (near..=far.min(m)).map(|gap| (best[m - gap].0 - 4.0 * (gap as f32 / period).ln().powi(2), m - gap)).max_by(|a, b| a.0.total_cmp(&b.0));
        let (score, before) = from.filter(|f| f.0 > 0.0).unwrap_or((0.0, usize::MAX));
        best.push((v[m] + score, before));
    }
    let last = v.len().saturating_sub(far + 1)..v.len();
    let mut at = last.max_by(|a, b| best[*a].0.total_cmp(&best[*b].0)).unwrap_or(0);
    let mut beats = vec![];
    while at < v.len() {
        let hit = v[at.saturating_sub(3)..(at + 4).min(v.len())].iter().copied().fold(0.0, f32::max);
        // Where the drums are silent nobody dances.
        if hit > 0.12 {
            beats.push((at, hit.sqrt().clamp(0.4, 1.0)));
        }
        at = best[at].1;
    }
    beats.reverse();
    beats
}

/// How often the rises repeat, if they do.
fn tempo(rise: &[f32]) -> f32 {
    let mean = rise.iter().sum::<f32>() / rise.len() as f32;
    let v: Vec<f32> = rise.iter().map(|r| (r - mean).min(mean * 12.0)).collect();
    let alike = |lag: usize| -> f32 { v.iter().zip(v.get(lag..).unwrap_or(&[])).map(|(a, b)| a * b).sum() };
    let whole = alike(0).max(1e-9);
    // Beats come 70 to 170 times a minute; about 115 is most usual.
    let score = |lag: usize| {
        let bpm = RATE * 60.0 / lag as f32;
        (alike(lag) + 0.5 * alike(lag * 2)) / whole * (-0.5 * ((bpm / 115.0).log2() / 0.7).powi(2)).exp()
    };
    let lags = (RATE * 60.0 / 175.0) as usize..=(RATE * 60.0 / 68.0) as usize;
    let Some((lag, best)) = lags.into_par_iter().map(|l| (l, score(l))).max_by(|a, b| a.1.total_cmp(&b.1)) else { return 0.0 };
    if best < 0.12 {
        return 0.0;
    }
    // Several beats on, the same lag is known more exactly.
    let many = 8;
    let near = (lag * many - many / 2)..=(lag * many + many / 2);
    let exact = near.max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap_or(lag * many);
    let exact = if alike(exact) > 0.3 * alike(lag) { exact as f32 / many as f32 } else { lag as f32 };
    RATE * 60.0 / exact
}

impl Song {
    /// How loud a part is at a moment. A sound dies away in about `fade` seconds.
    pub fn level(&self, part: MusicPart, second: f32, fade: f32) -> f32 {
        let v = &self.levels[part as usize];
        let at = second * RATE;
        if at < 0.0 {
            return 0.0;
        }
        let (fade, last) = (fade.max(0.01) * RATE, at as usize);
        let here = v.get(last).copied().unwrap_or(0.0);
        // A beat strikes at once; everything else glides.
        let now = if part == MusicPart::Beat { here } else { here + (v.get(last + 1).copied().unwrap_or(0.0) - here) * at.fract() };
        let from = last.saturating_sub((fade * 5.0) as usize);
        let past = v.get(from..(last + 1).min(v.len())).unwrap_or(&[]);
        past.iter().enumerate().map(|(i, x)| x * (-(at - (from + i) as f32) / fade).exp()).fold(now, f32::max)
    }

    /// All of a part up to a moment, as seconds at full strength.
    pub fn sum(&self, part: MusicPart, second: f32) -> f32 {
        let (v, at) = (&self.sums[part as usize], (second * RATE).clamp(0.0, (self.levels[0].len() - 1) as f32));
        let i = at as usize;
        let (a, b) = (v[i], v.get(i + 1).copied().unwrap_or(v[i]));
        // Every beat counts for as long as it can be seen.
        (a + (b - a) * at.fract()) * if part == MusicPart::Beat { 25.0 } else { 1.0 }
    }

    /// Loudness over the song in so many pieces, for drawing.
    pub fn outline(&self, part: MusicPart, from: f32, to: f32, pieces: usize) -> Vec<f32> {
        let v = &self.levels[part as usize];
        let at = |i: usize| ((from + (to - from) * i as f32 / pieces as f32) * RATE).max(0.0) as usize;
        (0..pieces).map(|i| v.get(at(i)..at(i + 1).max(at(i) + 1).min(v.len())).unwrap_or(&[]).iter().copied().fold(0.0, f32::max)).collect()
    }
}

/// What the music does at one moment.
pub struct Moment<'a> {
    pub song: &'a Song,
    pub second: f32,
}

impl Moment<'_> {
    pub fn of(&self, step: &Step) -> f32 {
        if step.amount == 0.0 { 0.0 } else { step.amount * self.song.level(step.to, self.second, step.fade) }
    }
}

/// The second of the song that a frame falls on.
pub fn second(a: &Animation, start: f32, frame: f32) -> f32 {
    start + frame / a.fps
}

/// A drum, a bass line and some hats, for tests and trials.
pub fn sample(seconds: f32, tempo: f32) -> Sound {
    let rate = 22050;
    let beat = 60.0 / tempo;
    let mut noise = 1u32;
    let samples = (0..(seconds * rate as f32) as usize)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let (n, s) = ((t / beat) as u32, t % beat);
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let hiss = (noise >> 16) as f32 / 32768.0 - 1.0;
            let kick = (TAU * (50.0 * s + 6.0 * (1.0 - (-s * 30.0).exp()))).sin() * (-s * 9.0).exp();
            let hat = hiss * (-((t + beat * 0.5) % beat) * 40.0).exp() * 0.25;
            let chord = [220.0, 277.0, 330.0].iter().map(|f| (TAU * f * t).sin()).sum::<f32>() * 0.06 * (0.6 + 0.4 * (t * PI / (beat * 8.0)).sin());
            let bass = (TAU * [55.0, 55.0, 65.4, 49.0][(n / 4 % 4) as usize] * t).sin() * 0.15;
            ((kick * 0.6 + hat + chord + bass).clamp(-1.0, 1.0) * 30000.0) as i16
        })
        .collect();
    Sound { samples, channels: 1, rate }
}

/// Sound as a file every program can play.
pub fn write_wav(path: &Path, sound: &Sound) -> std::io::Result<()> {
    let bytes = sound.samples.len() as u32 * 2;
    let align = sound.channels * 2;
    let mut out = Vec::with_capacity(bytes as usize + 44);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    out.extend(sound.channels.to_le_bytes());
    out.extend(sound.rate.to_le_bytes());
    out.extend((sound.rate * align as u32).to_le_bytes());
    out.extend(align.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    sound.samples.iter().for_each(|s| out.extend(s.to_le_bytes()));
    std::fs::write(path, out)
}

#[cfg(test)]
pub(crate) fn pretend(file: &str, seconds: f32, tempo: f32) -> Arc<Song> {
    let song = Arc::new(hear(sample(seconds, tempo)));
    put(file, State::Ready(song.clone()));
    song
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_are_found() {
        for tempo in [90.0, 120.0, 140.0] {
            let song = hear(sample(20.0, tempo));
            let beat = 60.0 / tempo;
            assert!((song.tempo - tempo).abs() < 1.5, "{} for {tempo}", song.tempo);
            // Every kick, at its time, and little else.
            let kicks = (20.0 / beat) as usize;
            let near = |t: f32| song.beats.iter().any(|b| (b - t).abs() < 0.04);
            let found = (1..kicks).filter(|k| near(*k as f32 * beat)).count();
            assert!(found as f32 > kicks as f32 * 0.9, "{found} of {kicks}");
            assert!(song.beats.len() < kicks * 5 / 4, "{} beats for {kicks} kicks", song.beats.len());
        }
    }

    #[test]
    fn parts_are_told_apart() {
        let tone = |hz: f32| Sound { rate: 44100, channels: 2, samples: (0..44100 * 4).flat_map(|i| { let v = if (i / 22050) % 2 == 1 { ((TAU * hz * i as f32 / 44100.0).sin() * 20000.0) as i16 } else { 0 }; [v, v] }).collect() };
        for (hz, part) in [(80.0, MusicPart::Bass), (700.0, MusicPart::Middle), (6000.0, MusicPart::Treble)] {
            let song = hear(tone(hz));
            assert!((song.seconds - 4.0).abs() < 0.01);
            for p in [MusicPart::Bass, MusicPart::Middle, MusicPart::Treble] {
                let (on, off) = (song.level(p, 0.75, 0.05), song.level(p, 1.25, 0.05));
                assert!(off < 0.1 && if p == part { on > 0.9 } else { on < 0.3 }, "{hz} {p:?}: {on} {off}");
            }
        }
        // It dies away as slowly as asked for, and the sum only grows.
        let song = hear(sample(8.0, 60.0));
        let b = song.beats[2];
        assert!(song.level(MusicPart::Beat, b + 0.3, 1.0) > 2.0 * song.level(MusicPart::Beat, b + 0.3, 0.1));
        assert!((1..80).all(|i| song.sum(MusicPart::Volume, i as f32 * 0.1) >= song.sum(MusicPart::Volume, i as f32 * 0.1 - 0.1)));
        assert_eq!(song.level(MusicPart::Bass, 99.0, 0.2) + song.level(MusicPart::Bass, -1.0, 0.2), 0.0);
    }

    #[test]
    fn a_song_stays_while_an_export_needs_it() {
        let hold = Hold::new("held");
        put("held", State::Failed("this one".into()));
        let others = |from: usize| (from..from + 6).for_each(|i| put(&format!("other {i}"), State::Listening));
        others(0);
        assert!(matches!(state("held"), Some(State::Failed(e)) if e == "this one"));
        assert!(state("other 0").is_none() && state("other 5").is_some());
        drop(hold);
        others(6);
        assert!(state("held").is_none());
    }

    /// Listens to the files named in IFS_SONGS, when asked to.
    #[test]
    fn songs_from_outside() {
        for f in std::env::var("IFS_SONGS").unwrap_or_default().split(';').filter(|f| !f.is_empty()) {
            let began = std::time::Instant::now();
            match listen(Path::new(f)) {
                Ok(s) => println!("{f}: {:.2} s, tempo {:.1}, {} beats {:.2?}, in {:.2?}", s.seconds, s.tempo, s.beats.len(), &s.beats[..s.beats.len().min(12)], began.elapsed()),
                Err(e) => panic!("{f}: {e}"),
            }
        }
    }

    #[test]
    fn files_are_read() {
        let path = std::env::temp_dir().join(format!("ifs-song-{}.wav", std::process::id()));
        write_wav(&path, &sample(3.0, 120.0)).unwrap();
        let song = listen(&path);
        let _ = std::fs::remove_file(&path);
        let song = song.unwrap();
        assert!((song.seconds - 3.0).abs() < 0.05 && song.sound.rate == 22050);
        assert!(listen(&path).is_err_and(|e| e.contains("not found")));
    }
}
