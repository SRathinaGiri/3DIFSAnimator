//! Words as solid letters.
//!
//! Letters come from the fonts of the computer. Lengths here are measured in
//! heights of a capital letter, with X along the line and Z up; the front of a
//! letter faces -Y.

use crate::mesh::RawMesh;
use crate::project::{LetterCut, Lettering, LineUp};
use glam::{DVec2, IVec2, Vec2, Vec3, dvec2, vec2, vec3};
use harfrust::font::Blob;
use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use skrifa::MetadataProvider;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// The most characters one text has.
pub const LONGEST: usize = 200;

// ---- Text that is as light as a number ----

/// A text kept once for the whole program, so that it can be copied freely.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Words(&'static str);

impl Words {
    pub const NONE: Self = Self("");

    pub fn new(text: &str) -> Self {
        static ALL: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
        // These are kept for good, so nothing long may get in.
        let text = text.char_indices().nth(LONGEST).map_or(text, |(end, _)| &text[..end]);
        if text.is_empty() {
            return Self::NONE;
        }
        let mut all = ALL.get_or_init(Default::default).lock().unwrap();
        if let Some(known) = all.get(text) {
            return Self(known);
        }
        let kept: &'static str = Box::leak(text.into());
        all.insert(kept);
        Self(kept)
    }

    pub fn text(self) -> &'static str {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Words {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(|s| Self::new(&s))
    }
}

/// Remembers the results used last.
struct Recent<K, V>(Mutex<VecDeque<(K, Arc<V>)>>, usize);

impl<K: PartialEq, V> Recent<K, V> {
    const fn new(most: usize) -> Self {
        Self(Mutex::new(VecDeque::new()), most)
    }

    fn get(&self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        if let Some(found) = self.0.lock().unwrap().iter().find(|e| e.0 == key) {
            return found.1.clone();
        }
        let made = Arc::new(make());
        let mut all = self.0.lock().unwrap();
        while all.len() >= self.1 {
            all.pop_front();
        }
        all.push_back((key, made.clone()));
        made
    }
}

// ---- Fonts ----

#[derive(Clone, Debug)]
struct Font {
    family: String,
    bold: bool,
    italic: bool,
    path: PathBuf,
    index: u32,
}

/// What is needed of a font file to list it, without reading all of it.
fn describe(path: &Path) -> Option<Vec<Font>> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut read = |at: u64, count: usize| -> Option<Vec<u8>> {
        let mut data = vec![0; count];
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut data).ok()?;
        Some(data)
    };
    let two = |d: &[u8], at: usize| d.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let four = |d: &[u8], at: usize| d.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let head = read(0, 12)?;
    let starts: Vec<u32> = if &head[..4] == b"ttcf" {
        let count = four(&head, 8)?.min(64) as usize;
        let list = read(12, count * 4)?;
        (0..count).filter_map(|i| four(&list, i * 4)).collect()
    } else {
        vec![0]
    };
    let mut fonts = vec![];
    for (index, start) in starts.into_iter().enumerate() {
        let count = two(&read(start as u64, 12)?, 4)?.min(256) as usize;
        let tables = read(start as u64 + 12, count * 16)?;
        let find = |tag: &[u8]| (0..count).find(|i| &tables[i * 16..i * 16 + 4] == tag).and_then(|i| Some((four(&tables, i * 16 + 8)? as u64, four(&tables, i * 16 + 12)? as usize)));
        // Pictures instead of outlines cannot become solid.
        if find(b"glyf").or(find(b"CFF ")).or(find(b"CFF2")).is_none() {
            continue;
        }
        let Some((at, long)) = find(b"name") else { continue };
        let names = read(at, long.min(1 << 20))?;
        let texts = two(&names, 4)? as usize;
        let mut family: Option<(u32, String)> = None;
        for i in 0..two(&names, 2)? as usize {
            let r = 6 + i * 12;
            let (Some(system), Some(language), Some(id), Some(long), Some(at)) = (two(&names, r), two(&names, r + 4), two(&names, r + 6), two(&names, r + 8), two(&names, r + 10)) else { break };
            let Some(raw) = names.get(texts + at as usize..texts + at as usize + long as usize) else { continue };
            if id != 1 || system == 2 {
                continue;
            }
            let name: String = if system == 1 { raw.iter().map(|b| *b as char).collect() } else { String::from_utf16_lossy(&raw.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes([b[0], b[1]])).collect::<Vec<_>>()) };
            let rank = match (system, language) {
                (3, 0x409) => 0,
                (0, _) => 1,
                (3, _) => 2,
                _ => 3,
            };
            if family.as_ref().is_none_or(|f| rank < f.0) {
                family = Some((rank, name.trim().to_owned()));
            }
        }
        let style = find(b"OS/2").and_then(|(at, _)| two(&read(at + 62, 2)?, 0)).unwrap_or(0);
        if let Some((_, family)) = family.filter(|f| !f.1.is_empty() && !f.1.starts_with(['.', '@'])) {
            fonts.push(Font { family, bold: style & 32 != 0, italic: style & 513 != 0, path: path.to_owned(), index: index as u32 });
        }
    }
    Some(fonts)
}

fn font_files() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut folders: Vec<PathBuf> = if cfg!(windows) {
        [var("WINDIR").map(|d| d.join("Fonts")), var("LOCALAPPDATA").map(|d| d.join("Microsoft/Windows/Fonts"))].into_iter().flatten().collect()
    } else {
        let home = |at: &str| var("HOME").map(|d| d.join(at));
        ["/usr/share/fonts", "/usr/local/share/fonts", "/System/Library/Fonts", "/Library/Fonts"].map(|d| Some(PathBuf::from(d))).into_iter().chain([home(".fonts"), home(".local/share/fonts"), home("Library/Fonts")]).flatten().collect()
    };
    let mut files = vec![];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let ending = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if matches!(ending.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                files.push(path);
            } else if !cfg!(windows) && entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            }
        }
    }
    files.sort();
    files
}

fn installed() -> &'static [Font] {
    static ALL: OnceLock<Vec<Font>> = OnceLock::new();
    ALL.get_or_init(|| font_files().par_iter().filter_map(|f| describe(f)).flatten().collect())
}

/// A font for the scripts of India, so that they can be typed as well.
pub fn more_signs() -> Option<Vec<u8>> {
    std::fs::read(PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts/Nirmala.ttc")).ok()
}

/// Every font of this computer, by name.
pub fn families() -> &'static [String] {
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    ALL.get_or_init(|| installed().iter().map(|f| f.family.clone()).collect::<BTreeSet<_>>().into_iter().collect())
}

/// The fonts a project asks for that this computer does not have, so that its
/// words will look different.
pub fn missing(p: &crate::project::Project) -> Vec<String> {
    let asked: BTreeSet<&str> = (0..=p.objects.len()).filter(|n| p.writes(*n)).map(|n| p.shape_of(n).text.font.as_str()).map(|f| if f.is_empty() { "Arial" } else { f }).collect();
    asked.into_iter().filter(|a| !families().iter().any(|f| f.eq_ignore_ascii_case(a))).map(str::to_owned).collect()
}

/// Some fonts that look good as solids, as far as they are there.
pub fn favourites() -> Vec<&'static str> {
    const GOOD: [&str; 22] = [
        "Arial", "Arial Black", "Georgia", "Impact", "Segoe UI", "Rockwell Extra Bold", "Cooper Black", "Comic Sans MS", "Segoe Script", "Brush Script MT", "Broadway", "Stencil",
        "Showcard Gothic", "Jokerman", "Bahnschrift", "Times New Roman", "Nirmala UI", "Verdana", "Trebuchet MS", "Helvetica", "DejaVu Sans", "Liberation Sans",
    ];
    GOOD.into_iter().filter(|g| families().binary_search_by(|f| f.as_str().cmp(g)).is_ok()).take(12).collect()
}

/// A font in use.
struct Face {
    data: Arc<Vec<u8>>,
    index: u32,
    shaper: harfrust::Font,
    /// Weight, for fonts with all weights in one file.
    weight: Option<f32>,
    /// Font units in the height of a capital.
    cap: f32,
}

impl Face {
    fn new(data: Vec<u8>, index: u32, bold: bool) -> Option<Self> {
        let data = Arc::new(data);
        let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
        let base = harfrust::Font::new(Blob::from(blob), index)?;
        let font = skrifa::FontRef::from_index(&data, index).ok()?;
        let weight = font.axes().iter().find(|a| a.tag() == skrifa::Tag::new(b"wght")).filter(|_| bold).map(|a| 700f32.clamp(a.min_value(), a.max_value()));
        let shaper = weight.map_or_else(|| base.clone(), |w| base.instance_builder().variations([("wght", w)]).build());
        let metrics = font.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
        let cap = metrics.cap_height.filter(|c| *c > 1.0).unwrap_or(metrics.units_per_em as f32 * 0.7);
        Some(Self { index, shaper, weight, cap, data })
    }

    fn has(&self, c: char) -> bool {
        self.shaper.charmap().map_unicode(c).is_some_and(|g| g.to_u32() != 0)
    }

    /// The outline of a glyph in font units, curves cut into straight pieces
    /// that stay within `near`.
    fn draw(&self, glyph: u32, near: f32) -> Vec<Vec<Vec2>> {
        let mut pen = Pen { near, rings: vec![], ring: vec![] };
        if let Ok(font) = skrifa::FontRef::from_index(&self.data, self.index)
            && let Some(outline) = font.outline_glyphs().get(skrifa::GlyphId::new(glyph))
        {
            let place = self.weight.map(|w| font.axes().location([("wght", w)])).unwrap_or_default();
            let settings = skrifa::outline::DrawSettings::unhinted(skrifa::instance::Size::unscaled(), &place);
            let _ = outline.draw(settings, &mut pen);
        }
        pen.done();
        pen.rings
    }
}

struct Pen {
    near: f32,
    rings: Vec<Vec<Vec2>>,
    ring: Vec<Vec2>,
}

impl Pen {
    fn done(&mut self) {
        let ring = std::mem::take(&mut self.ring);
        if ring.len() > 2 {
            self.rings.push(ring);
        }
    }

    fn last(&self) -> Vec2 {
        self.ring.last().copied().unwrap_or_default()
    }

    fn curve(&mut self, bend: f32, at: impl Fn(f32) -> Vec2) {
        let parts = (bend / self.near).sqrt().ceil().clamp(1.0, 40.0) as usize;
        self.ring.extend((1..=parts).map(|i| at(i as f32 / parts as f32)));
    }
}

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.done();
        self.ring.push(vec2(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.ring.push(vec2(x, y));
    }
    fn quad_to(&mut self, ax: f32, ay: f32, x: f32, y: f32) {
        let (a, b, c) = (self.last(), vec2(ax, ay), vec2(x, y));
        self.curve((a - 2.0 * b + c).length() / 4.0, |t| a.lerp(b, t).lerp(b.lerp(c, t), t));
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.last(), vec2(ax, ay), vec2(bx, by), vec2(x, y));
        let bend = (a - 2.0 * b + c).length().max((b - 2.0 * c + d).length()) * 0.75;
        self.curve(bend, |t| {
            let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            p.lerp(q, t).lerp(q.lerp(r, t), t)
        });
    }
    fn close(&mut self) {
        self.done();
    }
}

/// A font by name, or nothing. Fonts stay in memory once used.
fn face(family: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
    type Known = Mutex<HashMap<(String, bool, bool), Option<Arc<Face>>>>;
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let known = KNOWN.get_or_init(Default::default);
    let key = (family.to_lowercase(), bold, italic);
    if let Some(found) = known.lock().unwrap().get(&key) {
        return found.clone();
    }
    let best = installed().iter().filter(|f| f.family.eq_ignore_ascii_case(family)).min_by_key(|f| (f.italic != italic) as u32 * 2 + (f.bold != bold) as u32);
    let made = best.and_then(|f| Face::new(std::fs::read(&f.path).ok()?, f.index, bold && !f.bold)).map(Arc::new);
    known.lock().unwrap().insert(key, made.clone());
    made
}

/// The font a text asks for, or the nearest there is.
fn main_face(l: &Lettering) -> Arc<Face> {
    static LAST: OnceLock<Arc<Face>> = OnceLock::new();
    std::iter::once(l.font.as_str())
        .filter(|f| !f.is_empty())
        .chain(["Arial", "Segoe UI", "Helvetica", "Liberation Sans", "DejaVu Sans"])
        .find_map(|f| face(f, l.bold, l.italic))
        .unwrap_or_else(|| LAST.get_or_init(|| Arc::new(Face::new(epaint_default_fonts::UBUNTU_LIGHT.to_vec(), 0, false).expect("it comes with the program"))).clone())
}

/// Another font for a letter the chosen one does not have.
fn stand_in(c: char, l: &Lettering) -> Option<Arc<Face>> {
    ["Nirmala UI", "Segoe UI", "Latha", "Segoe UI Symbol", "Segoe UI Emoji", "Arial", "Microsoft YaHei", "Yu Gothic", "Malgun Gothic", "Leelawadee UI", "Ebrima", "Noto Sans", "DejaVu Sans"]
        .into_iter()
        .filter_map(|f| face(f, l.bold, l.italic))
        .find(|f| f.has(c))
}

// ---- Setting lines ----

/// Letters are told apart as they are read: signs that belong to one another,
/// such as a vowel and its consonant in Tamil, are one letter.
#[derive(Clone, Debug, PartialEq)]
pub struct Letter {
    pub text: Words,
    /// Where its middle is: half way along it, and half the height of a capital.
    pub at: Vec2,
    /// A blank between words.
    pub gap: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub letters: Vec<Letter>,
    /// The middle of all that is drawn, and its size.
    pub middle: Vec2,
    pub size: Vec2,
}

impl Layout {
    /// What makes the longest side 1.
    pub fn scale(&self, thick: f32) -> f32 {
        1.0 / self.size.max_element().max(thick).max(1e-3)
    }

    /// The text as a box whose longest side is 1.
    pub fn proportions(&self, thick: f32) -> Vec3 {
        vec3(self.size.x, thick, self.size.y).max(Vec3::splat(1e-3)) * self.scale(thick)
    }
}

struct Placed {
    face: Arc<Face>,
    glyph: u32,
    /// The letter of the line it belongs to.
    letter: usize,
    at: Vec2,
}

/// Letters of different writing systems, which are set one after the other.
fn system(c: char) -> Option<u32> {
    if c.is_ascii_alphabetic() || ('\u{c0}'..'\u{250}').contains(&c) {
        Some(0)
    } else {
        (c as u32 >= 0x250 && !('\u{2000}'..'\u{2c00}').contains(&c) && c as u32 != 0x964).then_some(c as u32 >> 7)
    }
}

/// Glyphs of one line, the byte ranges of its letters, and how long it is.
fn set_line(l: &Lettering, line: &str) -> (Vec<Placed>, Vec<std::ops::Range<usize>>, f32) {
    let main = main_face(l);
    let mut runs: Vec<(Arc<Face>, usize, Option<u32>)> = vec![];
    for (i, c) in line.char_indices() {
        let kind = system(c);
        // Marks, joiners and blanks stay with what they follow.
        let joins = c.is_whitespace() || matches!(c, '\u{300}'..='\u{36f}' | '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}');
        if let Some(last) = runs.last_mut()
            && (joins || (last.0.has(c) && (Arc::ptr_eq(&last.0, &main) || !main.has(c)) && (kind.is_none() || last.2.is_none() || kind == last.2)))
        {
            last.2 = last.2.or(kind);
            continue;
        }
        let face = if main.has(c) { main.clone() } else { stand_in(c, l).unwrap_or_else(|| main.clone()) };
        runs.push((face, i, kind));
    }
    let (mut raw, mut starts) = (vec![], BTreeSet::new());
    let mut along = 0.0;
    for (k, (face, from, _)) in runs.iter().enumerate() {
        let to = runs.get(k + 1).map_or(line.len(), |r| r.1);
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(&line[*from..to]);
        buffer.guess_segment_properties();
        if harfrust::shape(&harfrust::ShaperFont::new(&face.shaper), &mut buffer, harfrust::ShapeOptions::new()).is_err() {
            continue;
        }
        let mut last = None;
        for (info, p) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            let start = from + info.cluster as usize;
            starts.insert(start);
            if last.is_some_and(|l| l != start) {
                along += l.gap;
            }
            last = Some(start);
            raw.push((face.clone(), info.glyph_id, start, vec2(along + p.x_offset as f32 / face.cap, p.y_offset as f32 / face.cap)));
            along += p.x_advance as f32 / face.cap;
        }
        along += l.gap;
    }
    let starts: Vec<usize> = starts.into_iter().collect();
    let letters = starts.iter().enumerate().map(|(i, s)| *s..starts.get(i + 1).copied().unwrap_or(line.len())).collect();
    let placed = raw.into_iter().map(|(face, glyph, start, at)| Placed { face, glyph, letter: starts.binary_search(&start).unwrap_or(0), at }).collect();
    (placed, letters, along - l.gap)
}

type Ring = Vec<Vec2>;

/// The outlines of each letter of a line, where they stand.
fn drawn(placed: &[Placed], count: usize, near: f32) -> Vec<Vec<Ring>> {
    let mut out = vec![vec![]; count];
    for p in placed {
        for ring in p.face.draw(p.glyph, near * p.face.cap) {
            out[p.letter].push(ring.into_iter().map(|v| v / p.face.cap + p.at).collect());
        }
    }
    out
}

fn bounds<'a>(points: impl Iterator<Item = &'a Vec2>) -> Option<(Vec2, Vec2)> {
    let (lo, hi) = points.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    lo.is_finite().then_some((lo, hi))
}

/// Fonts and everything else that changes where letters are.
type Key = (Words, Words, [bool; 2], u8, [u32; 2]);

fn key(l: &Lettering, says: Words) -> Key {
    (says, Words::new(&l.font), [l.bold, l.italic], l.align as u8, [l.gap.to_bits(), l.lines.to_bits()])
}

/// Where the letters of a text are.
pub fn layout(l: &Lettering, says: Words) -> Arc<Layout> {
    static RECENT: Recent<Key, Layout> = Recent::new(64);
    RECENT.get(key(l, says), || {
        let lines: Vec<_> = says.text().split('\n').map(|t| (t, set_line(l, t))).collect();
        let widest = lines.iter().map(|x| x.1.2).fold(0.0, f32::max);
        let mut out = Layout::default();
        let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for (row, (text, (placed, letters, long))) in lines.iter().enumerate() {
            let shift = match l.align {
                LineUp::Centre => (widest - long) * 0.5,
                LineUp::Left => 0.0,
                LineUp::Right => widest - long,
            };
            let base = vec2(shift, -1.55 * l.lines * row as f32);
            for (i, (range, rings)) in letters.iter().zip(drawn(placed, letters.len(), 0.02)).enumerate() {
                let start = placed.iter().filter(|p| p.letter == i).map(|p| p.at.x).fold(f32::INFINITY, f32::min);
                let text = Words::new(&text[range.clone()]);
                match bounds(rings.iter().flatten()) {
                    Some((a, b)) => {
                        (lo, hi) = (lo.min(a + base), hi.max(b + base));
                        out.letters.push(Letter { text, at: base + vec2((a.x + b.x) * 0.5, 0.5), gap: false });
                    }
                    None => out.letters.push(Letter { text, at: base + vec2(start + 0.2, 0.5), gap: true }),
                }
            }
        }
        if lo.is_finite() {
            (out.middle, out.size) = ((lo + hi) * 0.5, hi - lo);
        }
        out
    })
}

/// The outlines of one letter around its middle.
fn outline(l: &Lettering, letter: Words, near: f32) -> Vec<Ring> {
    let (placed, letters, _) = set_line(l, letter.text());
    let mut rings: Vec<Ring> = drawn(&placed, letters.len(), near).into_iter().flatten().collect();
    if let Some((a, b)) = bounds(rings.iter().flatten()) {
        let middle = vec2((a.x + b.x) * 0.5, 0.5);
        rings.iter_mut().flatten().for_each(|p| *p -= middle);
    }
    rings
}

// ---- Solid letters ----

fn area(ring: &[Vec2]) -> f32 {
    let turn = |i: usize| ring[i].as_dvec2().perp_dot(ring[(i + 1) % ring.len()].as_dvec2());
    (0..ring.len()).map(turn).sum::<f64>() as f32 * 0.5
}

fn inside(ring: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

/// Outlines sorted into separate pieces: an outer ring, turning left, and the
/// holes in it, turning right.
fn pieces(rings: Vec<Ring>) -> Vec<Vec<Ring>> {
    let mut rings: Vec<(Ring, f32)> = rings
        .into_iter()
        .map(|mut r| {
            r.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
            while r.len() > 2 && r[0].distance_squared(r[r.len() - 1]) < 1e-6 {
                r.pop();
            }
            let a = area(&r);
            (r, a)
        })
        .filter(|(r, a)| r.len() > 2 && a.abs() > 1e-4)
        .collect();
    // The largest one is surely an outer ring, and shows which way they turn.
    rings.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let Some(way) = rings.first().map(|r| r.1.signum()) else { return vec![] };
    let mut out: Vec<Vec<Ring>> = vec![];
    for (mut ring, a) in rings {
        let hole = a.signum() != way;
        let within = out.iter().rposition(|p| inside(&p[0], ring[0]) && !p[1..].iter().any(|h| inside(h, ring[0])));
        if (a > 0.0) == hole {
            ring.reverse();
        }
        match within {
            Some(p) if hole => out[p].push(ring),
            // Already filled by what is around it.
            Some(_) => {}
            None => {
                if hole {
                    ring.reverse();
                }
                out.push(vec![ring]);
            }
        }
    }
    out
}

fn crossing(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// The same rings moved into the letter, or nothing if they would collide.
fn shrunk(rings: &[Ring], by: f32) -> Option<Vec<Ring>> {
    let moved: Vec<Ring> = rings
        .iter()
        .map(|r| {
            let n = r.len();
            (0..n)
                .map(|i| {
                    let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
                    let (u, v) = ((b - a).normalize_or_zero().perp(), (c - b).normalize_or_zero().perp());
                    let half = (u + v).normalize_or(u);
                    b + half * by / half.dot(u).max(0.45)
                })
                .collect()
        })
        .collect();
    let good = rings.iter().zip(&moved).all(|(a, b)| {
        let (before, after) = (area(a), area(b));
        before.signum() == after.signum()
    });
    // Holes that grew past the edge or over one another do not cross it either.
    let held = moved.iter().skip(1).all(|h| h.iter().all(|p| inside(&moved[0], *p)) && moved.iter().skip(1).all(|o| std::ptr::eq(o, h) || !inside(o, h[0])));
    let sides: Vec<(Vec2, Vec2, Vec2, Vec2)> = moved.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()]))).map(|(a, b)| (a, b, a.min(b), a.max(b))).collect();
    let apart = (0..sides.len()).all(|i| {
        let (a, b, lo, hi) = sides[i];
        sides[i + 1..].iter().all(|(c, d, l, h)| hi.cmplt(*l).any() || lo.cmpgt(*h).any() || !crossing(a, b, *c, *d))
    });
    (good && held && apart).then_some(moved)
}

/// Triangles that fill an outer ring, turning left, except for its holes. The
/// corners are numbered through all rings.
fn filled(rings: &[Ring]) -> Vec<[u32; 3]> {
    let points: Vec<DVec2> = rings.iter().flatten().map(|p| p.as_dvec2()).collect();
    let mut start = 0;
    let mut lists: Vec<Vec<u32>> = rings
        .iter()
        .map(|r| {
            start += r.len() as u32;
            (start - r.len() as u32..start).collect()
        })
        .collect();
    let at = |i: u32| points[i as usize];
    let turn = |a: DVec2, b: DVec2, c: DVec2| (b - a).perp_dot(c - a);
    let within = |a: DVec2, b: DVec2, c: DVec2, p: DVec2| turn(a, b, p) >= 0.0 && turn(b, c, p) >= 0.0 && turn(c, a, p) >= 0.0;
    let mut holes = lists.split_off(1);
    let mut line = lists.pop().unwrap_or_default();
    // Cut a way in to each hole, from the right.
    let right = |h: &Vec<u32>| h.iter().map(|i| at(*i).x).fold(f64::MIN, f64::max);
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for hole in holes {
        let k = (0..hole.len()).max_by(|a, b| at(hole[*a]).x.total_cmp(&at(hole[*b]).x)).unwrap_or(0);
        let m = at(hole[k]);
        let n = line.len();
        let mut hit: Option<(f64, usize)> = None;
        for i in 0..n {
            let (a, b) = (at(line[i]), at(line[(i + 1) % n]));
            // The inside is to the left, so the way out crosses a rising side.
            if a.y <= m.y && b.y > m.y {
                let x = a.x + (b.x - a.x) * (m.y - a.y) / (b.y - a.y);
                if x >= m.x - 1e-9 && hit.is_none_or(|h| x < h.0) {
                    hit = Some((x, if a.x > b.x { i } else { (i + 1) % n }));
                }
            }
        }
        let Some((x, mut best)) = hit else { continue };
        let (q, p) = (dvec2(x, m.y), at(line[best]));
        let (b, c) = if p.y > m.y { (q, p) } else { (p, q) };
        // Whatever stands in the way is a better place to go to.
        let mut slope = f64::MAX;
        for i in 0..n {
            let v = at(line[i]);
            let bent = turn(at(line[(i + n - 1) % n]), v, at(line[(i + 1) % n])) <= 0.0;
            if (bent || v == p) && v.x >= m.x && within(m, b, c, v) {
                let s = (v.y - m.y).abs() / (v.x - m.x).max(1e-12);
                if s < slope {
                    (slope, best) = (s, i);
                }
            }
        }
        let way: Vec<u32> = (0..=hole.len()).map(|j| hole[(k + j) % hole.len()]).chain([line[best]]).collect();
        line.splice(best + 1..best + 1, way);
    }
    // Then cut off one corner after another.
    let mut out = vec![];
    while line.len() > 3 {
        let n = line.len();
        let corner = |i: usize| (at(line[(i + n - 1) % n]), at(line[i]), at(line[(i + 1) % n]));
        let bent: Vec<DVec2> = (0..n).map(corner).filter(|(a, b, c)| turn(*a, *b, *c) <= 0.0).map(|c| c.1).collect();
        // The fullest corner leaves the fewest thin splinters.
        let full = |i: usize| {
            let (a, b, c) = corner(i);
            turn(a, b, c) / (a.distance_squared(b) + b.distance_squared(c) + c.distance_squared(a)).max(1e-18)
        };
        let clear = |i: &usize| {
            let (a, b, c) = corner(*i);
            turn(a, b, c) > 0.0 && !bent.iter().any(|p| *p != a && *p != b && *p != c && within(a, b, c, *p))
        };
        let next = (0..n).filter(clear).max_by(|a, b| full(*a).total_cmp(&full(*b)));
        let i = next.unwrap_or_else(|| {
            let flat = |i: usize| {
                let (a, b, c) = corner(i);
                turn(a, b, c).abs()
            };
            (0..n).min_by(|a, b| flat(*a).total_cmp(&flat(*b))).unwrap_or(0)
        });
        out.push([line[(i + n - 1) % n], line[i], line[(i + 1) % n]]);
        line.remove(i);
    }
    out.extend(<[u32; 3]>::try_from(line).ok());
    out
}

fn solid_letter(l: &Lettering, letter: Words, faces: f32) -> RawMesh {
    let mut mesh = RawMesh::default();
    let half = l.thick * 0.5;
    let steps = if l.round <= 0.0 { 0 } else { (faces / 40.0).ceil().clamp(1.0, 6.0) as usize };
    for piece in pieces(outline(l, letter, 0.5 / faces.clamp(12.0, 1000.0))) {
        // As round as the narrowest part of it allows.
        let mut edge = l.round * half.min(0.13);
        let fits = |edge: f32| {
            shrunk(&piece, edge).is_some_and(|r| {
                let points: Vec<Vec2> = r.iter().flatten().copied().collect();
                let caps = filled(&r);
                let covered: f32 = caps.iter().map(|t| area(&t.map(|i| points[i as usize]))).sum();
                let all: f32 = r.iter().map(|r| area(r)).sum();
                caps.len() + 4 == points.len() + 2 * r.len() && (covered - all).abs() < 1e-3 * all
            })
        };
        while steps > 0 && edge > 1e-3 && !fits(edge) {
            edge *= 0.75;
        }
        // Layers from the front to the back: how far in and where.
        let mut layers: Vec<(f32, f32)> = if steps == 0 || edge <= 1e-3 {
            vec![(0.0, -half)]
        } else {
            (0..=steps).map(|i| (i as f32 / steps as f32 * std::f32::consts::FRAC_PI_2).sin_cos()).map(|(s, c)| (edge * (1.0 - s), edge * (1.0 - c) - half)).collect()
        };
        layers.extend(layers.clone().into_iter().rev().map(|(i, y)| (i, -y)));
        let base = mesh.points.len() as u32;
        let count = piece.iter().map(|r| r.len() as u32).sum::<u32>();
        let mut front = piece.clone();
        for (k, (by, y)) in layers.iter().enumerate() {
            // A step that would fold over stays where the letter ends.
            let rings = if *by > 0.0 { shrunk(&piece, *by).unwrap_or_else(|| piece.clone()) } else { piece.clone() };
            mesh.points.extend(rings.iter().flatten().map(|p| vec3(p.x, *y, p.y)));
            if k == 0 {
                front = rings;
            }
        }
        // The way in to a hole can leave a triangle that is only a line.
        let caps: Vec<[u32; 3]> = filled(&front).into_iter().filter(|[a, b, c]| a != b && b != c && c != a).collect();
        let back = base + (layers.len() as u32 - 1) * count;
        mesh.tris.extend(caps.iter().map(|t| t.map(|i| base + i)));
        mesh.tris.extend(caps.iter().map(|[a, b, c]| [back + a, back + c, back + b]));
        for k in 0..layers.len() as u32 - 1 {
            let (a, b) = (base + k * count, base + (k + 1) * count);
            let mut first = 0;
            for r in &piece {
                let n = r.len() as u32;
                for i in 0..n {
                    let (i, j) = (first + i, first + (i + 1) % n);
                    mesh.quad(a + i, b + i, b + j, a + j);
                }
                first += n;
            }
        }
    }
    mesh
}

/// The mesh of a text. A single letter, unless it is cut as a whole, is as large
/// as in its line; anything else fits into a box of size 1.
pub fn solid(l: &Lettering, faces: f32) -> RawMesh {
    let says = Words::new(&l.says);
    let set = layout(l, says);
    if l.cut != LetterCut::Whole && set.letters.len() == 1 {
        return solid_letter(l, says, faces);
    }
    let k = set.scale(l.thick);
    let mut mesh = RawMesh::default();
    for letter in set.letters.iter().filter(|c| !c.gap) {
        let mut one = solid_letter(l, letter.text, faces);
        let at = letter.at - set.middle;
        one.points.iter_mut().for_each(|p| *p = (*p + vec3(at.x, 0.0, at.y)) * k);
        mesh.append(&one);
    }
    mesh
}

// ---- Words made of pieces ----

/// Every piece at every text it helps to write: its place in a box from -1 to 1
/// and its size, 0 where it is not needed.
#[derive(Default)]
pub struct Crowd {
    pub places: Vec<Vec<(Vec3, f32)>>,
    /// Where along the line each piece was first, from 0 to 1.
    pub along: Vec<f32>,
}

impl Crowd {
    /// The places on the way from one text to the next.
    pub fn at(&self, form: f32) -> impl Iterator<Item = (Vec3, f32)> {
        let last = self.places.len() - 1;
        let k = (form.max(0.0) as usize).min(last);
        let (a, b, t) = (&self.places[k], &self.places[(k + 1).min(last)], (form - k as f32).clamp(0.0, 1.0));
        a.iter().zip(b).enumerate().map(move |(i, ((p, r), (q, s)))| {
            // They pass in front of and behind one another.
            let side = ((i as f32 * 0.618_034).fract() - 0.5) * p.distance(*q) * (t * std::f32::consts::PI).sin();
            (p.lerp(*q, t) + Vec3::Y * side * 0.8, r + (s - r) * t)
        })
    }
}

/// Points spread evenly over a letter, about so far apart along and up.
fn dots(l: &Lettering, letter: Words, gap: Vec2) -> Arc<Vec<Vec2>> {
    static RECENT: Recent<(Key, [u32; 2]), Vec<Vec2>> = Recent::new(256);
    let key = (key(l, letter), [gap.x.to_bits(), gap.y.to_bits()]);
    RECENT.get(key, || {
        const FINE: f32 = 5.0;
        // Work where the pieces are as wide as they are high.
        let rings: Vec<Ring> = pieces(outline(l, letter, 0.01)).into_iter().flatten().map(|r| r.into_iter().map(|p| p / gap).collect()).collect();
        let Some((lo, hi)) = bounds(rings.iter().flatten()) else { return vec![] };
        let (columns, rows) = (((hi - lo) * FINE).ceil().as_ivec2() + 1).into();
        let ground: Vec<Vec2> = (0..rows)
            .into_par_iter()
            .flat_map_iter(|y| {
                // To and fro, so that the first points are spread as well.
                let rings = &rings;
                (0..columns).map(move |x| lo + vec2(if y / FINE as i32 % 2 == 0 { x } else { columns - 1 - x } as f32, y as f32) / FINE).filter(move |p| rings.iter().filter(|r| inside(r, *p)).count() % 2 == 1)
            })
            .collect();
        if ground.is_empty() {
            return vec![];
        }
        let count = (ground.len() as f32 / (FINE * FINE) * 1.12).round().max(1.0) as usize;
        let mut at: Vec<Vec2> = (0..count).map(|i| ground[(i * ground.len() + ground.len() / 2) / count]).collect();
        let cell = |p: Vec2| (p / 1.5).floor().as_ivec2();
        for _ in 0..24 {
            let mut near: HashMap<IVec2, Vec<u32>> = HashMap::new();
            at.iter().enumerate().for_each(|(i, p)| near.entry(cell(*p)).or_default().push(i as u32));
            let closest = |p: &Vec2| {
                let c = cell(*p);
                let far = |i: &u32| at[*i as usize].distance_squared(*p);
                let around = (0..9).filter_map(|k| near.get(&(c + IVec2::new(k % 3 - 1, k / 3 - 1)))).flatten().copied();
                around.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or_else(|| (0..at.len() as u32).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0))
            };
            let mine: Vec<u32> = ground.par_iter().map(closest).collect();
            let mut sums = vec![(Vec2::ZERO, 0.0); count];
            for (p, i) in ground.iter().zip(mine) {
                let s = &mut sums[i as usize];
                *s = (s.0 + *p, s.1 + 1.0);
            }
            at.iter_mut().zip(sums).filter(|(_, s)| s.1 > 0.0).for_each(|(p, s)| *p = s.0 / s.1);
        }
        at.sort_by(|a, b| (a.y.round(), a.x).partial_cmp(&(b.y.round(), b.x)).unwrap_or(std::cmp::Ordering::Equal));
        at.into_iter().map(|p| p * gap).collect()
    })
}

/// Pieces that write one text after another. `tall` is the height of a piece
/// compared with its width.
pub fn crowd(l: &Lettering, texts: &[Words], depth: i32, tall: f32) -> Arc<Crowd> {
    static RECENT: Recent<(Key, Vec<Words>, i32, u32), Crowd> = Recent::new(12);
    let first = texts.first().copied().unwrap_or_default();
    RECENT.get((key(l, first), texts.to_vec(), depth, tall.to_bits()), || {
        let tall = tall.clamp(0.1, 1.5);
        let ink = |says: Words| layout(l, says).letters.iter().map(|c| pieces(outline(l, c.text, 0.02)).iter().flatten().map(|r| area(r)).sum::<f32>()).sum::<f32>();
        // The spacing follows from the text with the most to fill.
        let most = texts.iter().map(|t| ink(*t)).fold(0.0, f32::max).max(1e-3);
        let count = 45.0 * 1.5f32.powi(depth);
        let wide = (most / count / tall).sqrt();
        let mut made = Crowd::default();
        // Which piece stands where in the last text, letter by letter.
        let mut before: Vec<Vec<usize>> = vec![];
        for (n, says) in texts.iter().enumerate() {
            let set = layout(l, *says);
            let k = set.scale(l.thick.min(0.3)) * 2.0;
            let spots: Vec<Vec<Vec3>> = set.letters.iter().map(|c| dots(l, c.text, vec2(wide, wide * tall)).iter().map(|p| (*p + c.at - set.middle) * k).map(|p| vec3(p.x, 0.0, p.y)).collect()).collect();
            let size = wide * k * 0.5;
            let mut here = vec![(Vec3::ZERO, 0.0); made.along.len()];
            let mut now: Vec<Vec<usize>> = spots.iter().map(|s| vec![usize::MAX; s.len()]).collect();
            // Those of the same letter first, then whoever is left over.
            let mut free = vec![];
            for (i, old) in before.iter().enumerate() {
                let taken = now.get_mut(i).map_or(0, |to| {
                    let count = old.len().min(to.len());
                    let (from, into) = (old.len(), to.len());
                    (0..count).for_each(|j| to[j * into / count] = old[j * from / count]);
                    count
                });
                let kept: HashSet<usize> = now.get(i).into_iter().flatten().copied().collect();
                if taken < old.len() {
                    free.extend(old.iter().filter(|o| !kept.contains(o)));
                }
            }
            let mut free = free.into_iter();
            for (to, spot) in now.iter_mut().flatten().zip(spots.iter().flatten()) {
                if *to == usize::MAX {
                    *to = free.next().unwrap_or_else(|| {
                        // It grows where it is needed.
                        made.places.iter_mut().for_each(|p| p.push((*spot, 0.0)));
                        made.along.push((spot.x * 0.5 + 0.5).clamp(0.0, 1.0));
                        here.push((*spot, 0.0));
                        here.len() - 1
                    });
                }
                here[*to] = (*spot, size);
            }
            // The rest vanish where they were.
            if n > 0 {
                let last = &made.places[n - 1];
                here.iter_mut().zip(last).filter(|(h, _)| h.1 == 0.0).for_each(|(h, l)| h.0 = l.0);
                now.push(free.collect());
            }
            made.places.push(here);
            before = now;
        }
        made
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_font_is_told() {
        let mut p = crate::project::Project::default();
        p.shape.text.font = "No Such Font".into();
        assert!(missing(&p).is_empty(), "nothing is written");
        p.shape.kind = crate::project::ShapeKind::Text;
        assert_eq!(missing(&p), ["No Such Font"]);
        if let Some(there) = families().first() {
            p.shape.text.font = there.to_uppercase();
            assert!(missing(&p).is_empty());
        }
    }

    fn text(says: &str, cut: LetterCut) -> Lettering {
        Lettering { says: says.into(), cut, ..Lettering::default() }
    }

    fn volume(m: &RawMesh) -> f32 {
        let p = |i: u32| m.points[i as usize];
        m.tris.iter().map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0).sum()
    }

    #[test]
    fn letters_are_closed_solids_with_their_holes() {
        let mut bad = vec![];
        for font in ["", "Georgia", "Impact", "Segoe Script", "Jokerman", "Bahnschrift"] {
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789&@%?!#".chars() {
                for round in [0.0, 0.5, 1.0] {
                    let l = Lettering { font: font.into(), round, ..text(&c.to_string(), LetterCut::Letters) };
                    let m = solid(&l, 144.0);
                    let mut open: HashMap<(u32, u32), i32> = HashMap::new();
                    for t in &m.tris {
                        for k in 0..3 {
                            let (a, b) = (t[k], t[(k + 1) % 3]);
                            *open.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                        }
                    }
                    if open.values().any(|v| *v != 0) {
                        let off: Vec<_> = open.iter().filter(|e| *e.1 != 0).map(|(e, n)| (*n, m.points[e.0 as usize], m.points[e.1 as usize])).take(8).collect();
                        bad.push(format!("{font} {c} {round} is open: {off:?}"));
                    }
                    let flat: f32 = pieces(outline(&l, Words::new(&l.says), 0.5 / 144.0)).iter().flatten().map(|r| area(r)).sum();
                    // Triangles that overlap or are missing would change the volume.
                    let v = volume(&m);
                    if round == 0.0 {
                        if (v - flat * l.thick).abs() > 1e-3 * flat {
                            bad.push(format!("{font} {c}: {v} for {}", flat * l.thick));
                        }
                    } else if v > flat * l.thick || v < flat * l.thick * 0.6 {
                        bad.push(format!("{font} {c} {round}: {v} for {}", flat * l.thick));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn lines_are_set_in_reading_order() {
        let set = layout(&text("AB C\nD", LetterCut::Letters), Words::new("AB C\nD"));
        let said: Vec<&str> = set.letters.iter().map(|c| c.text.text()).collect();
        assert_eq!(said, ["A", "B", " ", "C", "D"]);
        assert!(set.letters[2].gap && set.letters[0].at.x < set.letters[1].at.x && set.letters[1].at.x < set.letters[3].at.x);
        assert!((set.letters[4].at.y - set.letters[0].at.y + 1.55).abs() < 1e-4);
        // The short line is in the middle.
        assert!((set.letters[4].at.x - set.middle.x).abs() < 0.15);
        let whole = solid(&text("AB C\nD", LetterCut::Whole), 100.0);
        assert!(whole.points.iter().all(|p| p.abs().max_element() < 0.5001));
        assert!(layout(&text("", LetterCut::Letters), Words::NONE).letters.is_empty());
    }

    #[test]
    fn a_vowel_sign_stays_with_its_letter() {
        if stand_in('\u{ba4}', &Lettering::default()).is_none() {
            return;
        }
        // "Tamil" in Tamil has five signs and three letters.
        let set = layout(&text("", LetterCut::Letters), Words::new("\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd}"));
        assert_eq!(set.letters.len(), 3);
        let mixed = layout(&text("", LetterCut::Letters), Words::new("2027 \u{ba4}\u{bae}\u{bbf} ok"));
        assert_eq!(mixed.letters.iter().filter(|c| !c.gap).count(), 8);
    }

    #[test]
    fn pieces_stay_when_the_letter_stays() {
        let texts = ["2026", "2027", "Hi"].map(Words::new);
        let made = crowd(&text("2026", LetterCut::Letters), &texts, 5, 1.0);
        let there = |n: usize| made.places[n].iter().filter(|p| p.1 > 0.0).count();
        assert!((250..600).contains(&there(0)), "{}", there(0));
        assert!(made.places.iter().all(|p| p.len() == made.along.len()));
        let still = made.places[0].iter().zip(&made.places[1]).filter(|(a, b)| a.1 > 0.0 && b.1 > 0.0 && a.0.distance(b.0) < 0.03).count();
        assert!(still * 10 > there(0) * 6, "{still} of {} stay", there(0));
        for (n, says) in texts.iter().enumerate() {
            let wide = made.places[n].iter().filter(|p| p.1 > 0.0).map(|p| p.0.abs().max_element()).fold(0.0, f32::max);
            assert!((0.85..=1.0).contains(&wide), "{says:?} reaches {wide}");
        }
        assert_eq!(made.at(1.0).count(), made.along.len());
    }
}
