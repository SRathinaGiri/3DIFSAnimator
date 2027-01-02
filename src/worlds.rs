//! Random kaleidoscopes and planetariums: every number makes one.

use crate::flower::{self, Colours, Tint};
use crate::motion::{Dice, mix};
use crate::presets;
use crate::scenery;
use crate::project::*;
use serde::{Deserialize, Serialize};

/// How the mirrors of a kaleidoscope stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mirrors {
    #[default]
    Any,
    /// Round one axis, as in the toy.
    Round,
    /// Meeting in a point, so that the pattern covers a ball.
    Ball,
}
impl Mirrors {
    pub const ALL: [(Mirrors, &'static str); 3] = [(Mirrors::Any, "Any"), (Mirrors::Round, "Round"), (Mirrors::Ball, "Ball")];
}

/// What planets and moons leave behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trails {
    None,
    #[default]
    Tails,
    Spirograph,
    Strings,
}
impl Trails {
    pub const ALL: [(Trails, &'static str); 4] =
        [(Trails::None, "None"), (Trails::Tails, "Tails"), (Trails::Spirograph, "Spirograph"), (Trails::Strings, "Strings")];
}

/// What may fall in a kaleidoscope, one bit for each of [`Pieces::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pieces(u32);
impl Default for Pieces {
    fn default() -> Self {
        Self((1 << Self::ALL.len()) - 1)
    }
}
impl Pieces {
    /// Bands, strings and stones, in the order `kaleidoscope` lists them.
    pub const ALL: [&'static str; 18] = [
        "Mobius strips", "Rings", "Wide ribbons", "Springs", "Knots", "Rods", "Thin ribbons", "Balls", "Gems", "Octahedra",
        "Soft cubes", "Spiky stars", "Flat stars", "Hearts", "Prisms", "Dodecahedra", "Doughnuts", "Cube frames",
    ];
    /// As many are all used when no more are chosen.
    const FEW: usize = 7;

    pub fn has(self, piece: usize) -> bool {
        self.0 >> piece & 1 == 1
    }

    /// Put one in or take it out.
    pub fn set(&mut self, piece: usize, on: bool) {
        let new = if on { self.0 | 1 << piece } else { self.0 & !(1 << piece) };
        self.0 = new;
    }

    pub fn only(piece: usize) -> Self {
        Self(1 << piece)
    }

    pub fn names(self) -> Vec<&'static str> {
        (0..Self::ALL.len()).filter(|i| self.has(*i)).map(|i| Self::ALL[i]).collect()
    }

    /// The pieces with these names, or which of them does not exist.
    pub fn named<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut all = 0;
        for name in names {
            let found = Self::ALL.iter().position(|n| n.eq_ignore_ascii_case(name.trim()));
            all |= 1 << found.ok_or_else(|| format!("there is no piece \"{}\"; choose from {}", name.trim(), Self::ALL.join(", ")))?;
        }
        Ok(Self(all))
    }
}
impl Serialize for Pieces {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.names().serialize(s)
    }
}
impl<'a> Deserialize<'a> for Pieces {
    fn deserialize<D: serde::Deserializer<'a>>(d: D) -> Result<Self, D::Error> {
        let names = Vec::<String>::deserialize(d)?;
        Self::named(names.iter().map(String::as_str)).map_err(serde::de::Error::custom)
    }
}

/// What the random generator makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum World {
    #[default]
    Flower,
    Kaleidoscope,
    Planets,
    Rangoli,
    #[serde(rename = "Snow crystal")]
    Snow,
    Fireworks,
    Tree,
    Galaxy,
    Clockwork,
    City,
    Castle,
    Butterflies,
    #[serde(rename = "Coral reef")]
    Reef,
    Jellyfish,
    #[serde(rename = "Crystal cave")]
    Cave,
    #[serde(rename = "3D kolam")]
    Kolam,
}
impl World {
    pub const ALL: [(World, &'static str); 16] = [
        (World::Flower, "Flower"),
        (World::Kaleidoscope, "Kaleidoscope"),
        (World::Planets, "Planets"),
        (World::Rangoli, "Rangoli"),
        (World::Snow, "Snow crystal"),
        (World::Fireworks, "Fireworks"),
        (World::Tree, "Tree"),
        (World::Galaxy, "Galaxy"),
        (World::Clockwork, "Clockwork"),
        (World::City, "City"),
        (World::Castle, "Castle"),
        (World::Butterflies, "Butterflies"),
        (World::Reef, "Coral reef"),
        (World::Jellyfish, "Jellyfish"),
        (World::Cave, "Crystal cave"),
        (World::Kolam, "3D kolam"),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    /// As the command line says it: `--snow-crystal`.
    pub fn flag(self) -> String {
        format!("--{}", self.label().to_lowercase().replace(' ', "-"))
    }

    /// Whether it grows once, rather than go on for ever.
    pub fn ends(self) -> bool {
        matches!(self, World::Flower | World::Rangoli | World::Snow | World::Tree | World::City | World::Castle | World::Cave | World::Kolam)
    }

    /// What a button says that makes one, what it is called, and what happens.
    pub fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            World::Flower => ("Bloom a new flower", "flower", "A bud that opens, with petals, colours and a heart of its own."),
            World::Kaleidoscope => ("Shake up a new kaleidoscope", "kaleidoscope", "Beads, strings, bands and Mobius strips fall between mirrors. With every turn they land in a new pattern."),
            World::Planets => ("Make new planets", "planetarium", "Suns, planets and moons, each on an orbit of its own."),
            World::Rangoli => ("Draw a new rangoli", "rangoli", "Lines, petals and dots of coloured powder, ring after ring from the centre. At the end the lamps are lit."),
            World::Snow => ("Grow a new snow crystal", "snow crystal", "Six arms grow one after the other, every time with other twigs and plates."),
            World::Fireworks => ("Light new fireworks", "firework show", "Balls, rings, palms, willows, hearts and stars. Repeats without a jump."),
            World::Tree => ("Plant a new tree", "tree", "It sprouts, blossoms, stands green, turns gold, loses its leaves and sleeps under snow."),
            World::Galaxy => ("Spin a new galaxy", "galaxy", "Thousands of stars on ways of their own, which crowd together into spiral arms. Repeats without a jump."),
            World::Clockwork => ("Build a new clockwork", "clockwork", "Wheels whose teeth really mesh: small ones turn faster. Repeats without a jump."),
            World::City => ("Build a new city", "city", "Towers rise floor by floor from the centre outwards, windows light up and cars begin to drive."),
            World::Castle => ("Build a new castle", "castle", "Stone falls on stone until walls, towers and roofs stand on their hill."),
            World::Butterflies => ("Let new butterflies out", "swarm of butterflies", "Each has wings with a pattern of its own and a way of its own through the air. Repeats without a jump."),
            World::Reef => ("Grow a new reef", "reef", "Corals, weeds and anemones sway, fish go round them and bubbles rise. Repeats without a jump."),
            World::Jellyfish => ("Let new jellyfish swim", "swarm of jellyfish", "Their bells close and open, and the threads follow. Repeats without a jump."),
            World::Cave => ("Open a new cave", "cave", "Crystals grow on all sides of a hollow in the rock."),
            World::Kolam => ("Draw a new 3D kolam", "3D kolam", "One thick line loops through space. Then others like it weave through it from all sides, as even as a cube or a football."),
        }
    }
}

/// A copy of an object that tumbles in a kaleidoscope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thing {
    pub name: String,
    pub shape: Shape,
    pub colors: [Rgb; 3],
}
impl Default for Thing {
    fn default() -> Self {
        Self { name: String::new(), shape: Shape::default(), colors: [[70, 120, 220], [240, 240, 250], [250, 170, 60]] }
    }
}

/// Everything that is decided before chance does the rest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    pub world: World,
    pub colours: Colours,
    /// For flowers: close again at the end.
    pub closes: bool,
    pub mirrors: Mirrors,
    pub pieces: Pieces,
    /// For kaleidoscopes: words that tumble inside, with commas between them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// For kaleidoscopes: objects that do.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<Thing>,
    pub trails: Trails,
}
impl Order {
    /// As many words and things fit into a kaleidoscope.
    pub const OWN: usize = 8;

    /// The words for a kaleidoscope, one by one.
    pub fn spoken(&self) -> Vec<&str> {
        self.words.split(',').map(str::trim).filter(|w| !w.is_empty()).take(Self::OWN).collect()
    }

    /// Words and things in a kaleidoscope.
    pub fn own(&self) -> usize {
        (self.spoken().len() + self.things.len()).min(Self::OWN)
    }

    /// The same seed and order always give the same project.
    pub fn make(&self, seed: u64, picture: Option<(u32, u32)>) -> Project {
        match self.world {
            World::Flower => flower::grow_for(seed, flower::Wish { colours: self.colours, closes: self.closes }, picture),
            World::Kaleidoscope => kaleidoscope(seed, self, picture),
            World::Planets => planetarium(seed, self.colours, self.trails, picture),
            world => scenery::scene(world, seed, self.colours, picture),
        }
    }

    /// One of them for a small picture, with the frame that shows it best.
    #[cfg(feature = "editor")]
    pub(crate) fn portrait(&self, seed: u64) -> (Project, u32) {
        if self.world == World::Flower {
            return flower::whole(seed, self.colours);
        }
        let p = self.make(seed, None);
        let last = crate::timeline::total_frames(&p) - 1;
        let round = (p.keyframes.items[0].duration * p.animation.fps) as u32;
        let share = match self.world {
            World::Kaleidoscope => 0,
            // A finished spirograph from above.
            World::Planets if matches!(self.trails, Trails::Spirograph | Trails::Strings) => last * 7 / 10,
            World::Planets | World::Fireworks => last * 9 / 25,
            // Green, before the leaves turn.
            World::Tree => round * 14 / 25,
            world if world.ends() => last,
            _ => round / 8,
        };
        (p, share)
    }
}

/// Half the size of the space everything moves in.
pub(crate) const REACH: f32 = 5.0;

/// The colours of one world, `n` of them.
pub(crate) fn paints(d: &mut Dice, colours: Colours, n: usize) -> Vec<Tint> {
    let decided = d.pick(&[Colours::One, Colours::Two, Colours::Many, Colours::Many, Colours::Many]);
    let plan = if colours == Colours::Any { decided } else { colours };
    let first = Tint { h: d.range(0.0, 360.0), s: d.range(0.65, 1.0), v: d.range(0.85, 1.0) };
    let other = Tint { h: first.h + d.range(80.0, 280.0), s: d.range(0.65, 1.0), v: 1.0 };
    let step = d.pick(&[137.5f32, 72.0, 97.0, 47.0]) * d.sign();
    (0..n)
        .map(|i| {
            let shade = [0.0, 0.5, -0.45, 0.25, -0.2, 0.7][i % 6];
            match plan {
                Colours::One | Colours::Any => first.shade(shade),
                Colours::Two => if i % 2 == 0 { first } else { other }.shade(if i < 2 { 0.0 } else { shade * 0.8 }),
                Colours::Many => Tint { h: first.h + step * i as f32, s: d.range(0.6, 1.0), v: d.range(0.85, 1.0) },
            }
        })
        .collect()
}

fn still() -> Transform {
    Transform { iterations: 1.0, ..Transform::default() }
}

pub(crate) fn alone(shape: Shape, colors: [Rgb; 3]) -> Object {
    Object { parent: None, size: 1.0, position: [0.0; 3], turn: [0.0; 3], own_colors: true, colors, shape, transform: still(), ..Object::default() }
}

/// Make the first object the main form and add the rest.
pub(crate) fn stage(mut parts: Vec<Object>) -> Project {
    let mut p = Project::default();
    let main = parts.remove(0);
    presets::apply_material(&mut p.material, presets::MATERIALS.iter().find(|m| m.name == "Porcelain").expect("listed"));
    let m = &mut p.material;
    // Pieces, planets and trails each keep a colour of their own.
    (m.gradient_enabled, m.gradient_source) = (true, ColorSource::Depth);
    [m.gradient_left, m.gradient_mid, m.gradient_right] = main.colors;
    (p.shape, p.transform) = (main.shape, main.transform);
    p.objects = parts;
    p.keyframes.items.clear();
    p.view.show_floor = false;
    p.view.background_gradient = true;
    p
}

/// Distance from which a ball of radius `reach` just fills the picture.
pub(crate) fn distance(p: &Project, reach: f32) -> f32 {
    let half = (p.camera.fov.to_radians() * 0.5).tan();
    let aspect = (p.view.render_width / p.view.render_height).min(1.0);
    reach / (half * aspect).atan().sin()
}

/// Let the clock of every object run on during a move.
pub(crate) fn run(p: &mut Project, duration: f32, morph: f32, camera_motion: CameraMotion) {
    let step = Transform { morph, ..Transform::default() };
    // Steps of scale and spread multiply, so the default changes nothing.
    let config = KeyframeConfig { transform: step, objects: vec![step; p.objects.len()], camera_motion };
    p.keyframes.items.push(Keyframe { duration, easing: Easing::Linear, config });
}

/// Small pieces that fall between mirrors, turn after turn.
pub fn kaleidoscope(seed: u64, order: &Order, picture: Option<(u32, u32)>) -> Project {
    let &Order { colours, mirrors, pieces, .. } = order;
    let d = &mut Dice(mix(seed ^ 0xCA1E_1D05));
    let round = match mirrors {
        Mirrors::Any => d.chance(0.6),
        m => m == Mirrors::Round,
    };
    let (fold_mode, fold_count) = if round {
        (FoldMode::Symmetry, d.pick(&[3, 4, 5, 5, 6, 6, 7, 8, 8, 9, 10, 12]))
    } else {
        (d.pick(&[FoldMode::Octant, FoldMode::CubeMirrors, FoldMode::CubeMirrors, FoldMode::StarMirrors, FoldMode::StarMirrors]), 4)
    };
    // Sides of each piece, compared with the ball it rolls as.
    let wide = REACH * 2.0;
    let s = |kind: ShapeKind, x: f32, y: f32, z: f32, faces: f32| Shape { kind, size_x: wide * x, size_y: wide * y, size_z: wide * z, faces, ..Shape::default() };
    let ribbon = |d: &mut Dice, width: f32| Shape {
        petal: Petal { tip: 0.0, widest: 0.5, foot: 0.8, cup: 0.0, curl: d.range(150.0, 270.0) * d.sign(), thickness: 0.03, markings: Markings::Edges, marking_size: 0.5, ..Petal::default() },
        ..s(ShapeKind::Petal, 1.0, width, 1.0, 300.0)
    };
    // Bands, strings and strips first: there is always one of each family.
    let bands = [s(ShapeKind::Mobius, 1.0, 1.0, 1.0, 500.0), s(ShapeKind::Ring, 1.0, 1.0, 1.0, 300.0), ribbon(d, 0.4)];
    let strings = [s(ShapeKind::Spring, 0.45, 0.45, 1.0, 700.0), s(ShapeKind::TorusKnot, 1.0, 1.0, 1.0, 700.0), s(ShapeKind::Capsule, 0.18, 0.18, 1.0, 160.0), ribbon(d, 0.14)];
    let stones = [
        s(ShapeKind::Sphere, 0.9, 0.9, 0.9, 300.0),
        s(ShapeKind::Gem, 0.9, 0.9, 0.9, 100.0),
        s(ShapeKind::Octahedron, 1.0, 1.0, 1.0, 20.0),
        s(ShapeKind::RoundedCube, 0.75, 0.75, 0.75, 200.0),
        s(ShapeKind::Stellated, 1.0, 1.0, 1.0, 60.0),
        s(ShapeKind::Star, 1.0, 1.0, 0.45, 60.0),
        s(ShapeKind::Heart, 1.0, 1.0, 0.8, 300.0),
        s(ShapeKind::Prism, 0.6, 0.6, 0.9, 60.0),
        s(ShapeKind::Dodecahedron, 0.9, 0.9, 0.9, 60.0),
        s(ShapeKind::Torus, 1.0, 1.0, 1.0, 300.0),
        s(ShapeKind::Frame, 0.8, 0.8, 0.8, 100.0),
    ];
    let families = [&bands[..], &strings[..], &stones[..]];
    // What someone brought along: as large as the other pieces.
    let fitted = |mut s: Shape| {
        let widest = crate::ifs::half_size(&s).max_element().max(1e-3);
        [&mut s.size_x, &mut s.size_y, &mut s.size_z].into_iter().for_each(|v| *v *= REACH / widest);
        s
    };
    let words = order.spoken().into_iter().map(|w| {
        let text = Lettering { says: w.into(), cut: LetterCut::Whole, thick: 0.4, ..Lettering::default() };
        (fitted(Shape { kind: ShapeKind::Text, text, faces: 300.0, ..Shape::default() }), None)
    });
    let things = order.things.iter().map(|t| {
        // Only the form itself: how it repeats and moves is up to the mirrors.
        let s = &t.shape;
        let text = Lettering { cut: LetterCut::Whole, ..s.text.clone() };
        let only = Shape { kind: s.kind, mesh_path: s.mesh_path.clone(), size_x: s.size_x, size_y: s.size_y, size_z: s.size_z, vertices: s.vertices, faces: s.faces, smooth: s.smooth, julia_c: s.julia_c, petal: s.petal, text, shine: s.shine, surface: s.surface, ..Shape::default() };
        (fitted(only), Some(t.colors))
    });
    let own: Vec<(Shape, Option<[Rgb; 3]>)> = words.chain(things).take(Order::OWN).collect();
    let pieces = if pieces.0 == 0 && own.is_empty() { Pieces::default() } else { pieces };
    // Those of each family that were chosen.
    let mut number = 0..Pieces::ALL.len();
    let chosen = families.map(|f| (0..f.len()).zip(&mut number).filter(|(_, n)| pieces.has(*n)).map(|(k, _)| k).collect::<Vec<usize>>());
    let mut kinds: Vec<(usize, usize)> = (0..3).filter(|f| !chosen[*f].is_empty()).map(|f| (f, d.pick(&chosen[f]))).collect();
    for _ in 0..d.count(1, 4) {
        let f = d.pick(&[0, 1, 2, 2, 2]);
        if chosen[f].is_empty() {
            continue;
        }
        let more = (f, d.pick(&chosen[f]));
        if !kinds.contains(&more) {
            kinds.push(more);
        }
    }
    if chosen.iter().map(Vec::len).sum::<usize>() <= Pieces::FEW {
        kinds = (0..3).flat_map(|f| chosen[f].iter().map(move |k| (f, *k))).collect();
    }
    kinds.sort_by_key(|k| mix(seed ^ (k.0 * 100 + k.1) as u64));
    kinds.truncate(MAX_OBJECTS + 1 - own.len());
    let depth = match fold_mode {
        FoldMode::Symmetry => d.count(3, 6),
        FoldMode::Octant => d.count(4, 7),
        _ => d.count(2, 4),
    };
    let count = kinds.len() + own.len();
    let paint = paints(d, colours, count);
    let (chance, shares) = ((d.next() >> 32) as u32, count as i32);
    // Thin things may be larger, and words are to be read.
    let usual = kinds.iter().map(|(family, k)| (families[*family][*k].clone(), None, if *family == 2 { 1.0 } else { 1.35 }));
    let brought = own.into_iter().map(|(s, colors)| {
        let light = if s.kind == ShapeKind::Text { 1.6 } else { 1.2 };
        (s, colors, light)
    });
    let parts = usual.chain(brought).enumerate().map(|(i, (mut shape, colors, light))| {
        shape.structure = StructureKind::Falling;
        shape.structure_depth = depth;
        (shape.fold_mode, shape.fold_count) = (fold_mode, fold_count);
        shape.chance = Chance { seed: chance, share: i as i32, shares, size: d.range(0.95, 1.4) * light, ..Chance::default() };
        let c = paint[i];
        shape.petal.marking_color = c.shade(0.6).rgb();
        let usual = [c.shade(-0.2).rgb(), c.rgb(), Tint { h: c.h + d.range(-25.0, 25.0), ..c }.shade(0.3).rgb()];
        alone(shape, colors.unwrap_or(usual))
    });
    let mut p = stage(parts.collect());
    let m = &mut p.material;
    (m.ambient, m.diffuse, m.specular, m.gloss, m.rim) = (0.32, 1.7, d.range(0.3, 0.9), d.range(0.55, 0.9), d.range(0.15, 0.5));
    if d.chance(0.35) {
        m.glow = d.range(0.15, 0.45);
    }
    let far = Tint { h: paint[0].h + d.range(120.0, 240.0), s: d.range(0.3, 0.7), v: d.range(0.02, 0.07) };
    p.view.background_color = far.rgb();
    p.view.background_top = Tint { v: far.v + d.range(0.05, 0.14), ..far }.rgb();
    if let Some((w, h)) = picture {
        (p.view.render_width, p.view.render_height) = (w as f32, h as f32);
    }

    // A slow circle, now face to face with the pattern and now from its side.
    let (high, low) = if round { (84.0, d.range(38.0, 58.0)) } else { (d.range(25.0, 50.0), d.range(-20.0, 10.0)) };
    p.camera = Camera { elevation: high, azimuth: d.range(-180.0, 180.0), fov: 35.0, ..Camera::default() };
    p.camera.distance = distance(&p, REACH * 1.09);
    let (turns, way) = (d.count(4, 5), d.sign());
    for i in 0..turns {
        let pitch = if i == turns - 1 && turns % 2 == 1 { 0.0 } else if i % 2 == 0 { low - high } else { high - low };
        let camera = CameraMotion { yaw_turns: way * d.range(0.12, 0.16), pitch_delta: pitch, ..CameraMotion::default() };
        run(&mut p, 4.0, 360.0, camera);
    }
    p.sanitize();
    p
}

/// Suns, planets and moons on random orbits. The animation always closes.
pub fn planetarium(seed: u64, colours: Colours, trails: Trails, picture: Option<(u32, u32)>) -> Project {
    let d = &mut Dice(mix(seed ^ 0x9_1A2E_7A21));
    let wide = REACH * 2.0;
    let chance = Chance { seed: (d.next() >> 32) as u32, ..Chance::default() };
    let planets = d.count(3, 9);
    let paint = paints(d, colours, 6);
    let (sun, glow) = (Tint { h: d.range(18.0, 58.0), s: d.range(0.35, 0.85), v: 1.0 }, d.range(0.35, 0.7));
    let sun = if d.chance(0.25) { Tint { h: d.range(185.0, 225.0), s: 0.4, v: 1.0 } } else { sun };
    let make = |part: OrbitPart, kind: ShapeKind, faces: f32, colors: [Rgb; 3]| {
        let shape = Shape { kind, size_x: wide, size_y: wide, size_z: wide, faces, structure: StructureKind::Orbits, structure_depth: planets, chance: Chance { part, ..chance }, ..Shape::default() };
        alone(shape, colors)
    };
    let three = [paint[0], paint[1], paint[2]].map(Tint::rgb);
    let pale = [paint[3], paint[4], paint[5]].map(|c| c.shade(0.35).rgb());
    let mut suns = make(OrbitPart::Suns, ShapeKind::Sphere, 1300.0, [sun.rgb(), Tint { h: sun.h - 25.0, ..sun }.rgb(), Tint { h: sun.h + 160.0, s: 0.3, v: 1.0 }.rgb()]);
    suns.shape.shine = 2.2;
    let mut parts = vec![
        suns,
        make(OrbitPart::Planets, ShapeKind::Sphere, 1000.0, three),
        make(OrbitPart::Moons, ShapeKind::Sphere, 400.0, pale),
        make(OrbitPart::Rings, ShapeKind::Ring, 500.0, three.map(|c| c.map(|v| v / 2 + 110))),
    ];
    parts[3].shape.size_z = wide * 0.12;
    // Worlds look better a little larger when there are only a few.
    let grand = 1.0 + (9 - planets) as f32 * 0.07;
    parts[1..].iter_mut().for_each(|o| o.shape.chance.size = grand);
    let mut path = |part: OrbitPart, colors: [Rgb; 3], shine: f32, trail: f32, size: f32| {
        let mut o = make(part, ShapeKind::Cylinder, 14.0, colors);
        // Laid along X, the way the pieces of a trail point.
        o.shape.kind = ShapeKind::Cube;
        o.shape.shine = shine;
        o.shape.chance = Chance { trail, size, fades: trail < 360.0, ..o.shape.chance };
        parts.push(o);
    };
    match trails {
        Trails::None => {}
        Trails::Tails => {
            path(OrbitPart::Paths, three, 0.8, d.range(16.0, 34.0), 1.0);
            path(OrbitPart::MoonPaths, pale, 0.7, d.range(16.0, 34.0), 1.0);
        }
        Trails::Spirograph => {
            path(OrbitPart::Paths, three, 0.7, 360.0, 0.9);
            path(OrbitPart::MoonPaths, pale, 0.6, 360.0, 0.9);
        }
        Trails::Strings => {
            path(OrbitPart::Paths, three, 0.4, 24.0, 0.8);
            path(OrbitPart::Strings, [paint[0].rgb(), paint[1].rgb(), paint[3].rgb()], 0.8, 360.0, 1.0);
        }
    }
    let far = Tint { h: d.range(200.0, 300.0), s: d.range(0.4, 0.8), v: d.range(0.012, 0.035) };
    let mut stars = make(OrbitPart::Stars, ShapeKind::Octahedron, 12.0, [[255, 226, 190], [255; 3], [190, 214, 255]]);
    stars.shape.shine = 1.5;
    parts.push(stars);
    let mut p = stage(parts);
    let m = &mut p.material;
    (m.ambient, m.diffuse, m.specular, m.gloss, m.rim, m.glow) = (0.3, 1.5, 0.25, 0.5, 0.2, glow);
    // One light in the sun, and soft ones so that night sides stay visible.
    m.lights = default_lights();
    m.lights[0] = Light { enabled: true, color: sun.shade(0.4).rgb(), position: [0.0; 3] };
    for l in &mut m.lights[1..] {
        l.color = l.color.map(|v| v / 3);
    }
    p.view.background_color = far.rgb();
    p.view.background_top = Tint { v: far.v + d.range(0.02, 0.07), h: far.h + d.range(-40.0, 40.0), ..far }.rgb();
    if let Some((w, h)) = picture {
        (p.view.render_width, p.view.render_height) = (w as f32, h as f32);
    }
    p.camera = Camera { elevation: d.range(28.0, 62.0), azimuth: d.range(-180.0, 180.0), fov: 40.0, ..Camera::default() };
    p.camera.distance = distance(&p, REACH) * 0.97;
    let (seconds, way) = (d.range(18.0, 26.0).round(), d.sign());
    if trails == Trails::Spirograph || trails == Trails::Strings {
        // Draw the whole figure, then take a moment to look at it from above.
        let up = 82.0 - p.camera.elevation;
        run(&mut p, seconds, 360.0, CameraMotion { yaw_turns: way * 0.5, pitch_delta: up, ..CameraMotion::default() });
        run(&mut p, 5.0, 60.0, CameraMotion { yaw_turns: way * 0.125, pitch_delta: -up, ..CameraMotion::default() });
    } else {
        run(&mut p, seconds, 360.0, CameraMotion { yaw_turns: way, ..CameraMotion::default() });
        p.animation.seamless_loop = true;
    }
    p.sanitize();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{pose_at, total_frames};

    fn check(p: &Project, name: &str) {
        assert_eq!(&Project::from_json(&p.to_json()).unwrap(), p, "{name}");
        assert!(p.objects.len() <= MAX_OBJECTS, "{name}");
        for f in [0, total_frames(p) / 2, total_frames(p) - 1] {
            let built = crate::ifs::build(p, &pose_at(p, f), &vec![300; p.objects.len() + 1]);
            assert!(!built.limited && built.list.len() > 20, "{name} {}", built.list.len());
        }
    }

    #[test]
    fn every_kaleidoscope_is_valid_and_different() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..24u64 {
            let (colours, mirrors) = (Colours::ALL[i as usize % 4].0, Mirrors::ALL[i as usize % 3].0);
            let order = Order { colours, mirrors, ..Order::default() };
            let p = kaleidoscope(i, &order, None);
            assert_eq!(p, kaleidoscope(i, &order, None));
            assert!(seen.insert(p.to_json()));
            check(&p, &format!("kaleidoscope {i}"));
        }
    }

    #[test]
    fn only_chosen_pieces_fall_in_a_kaleidoscope() {
        let kinds = |p: &Project| (0..=p.objects.len()).map(|n| p.shape_of(n).kind.label()).collect::<std::collections::HashSet<_>>();
        let of = |seed: u64, names: &[&str]| kaleidoscope(seed, &Order { pieces: Pieces::named(names.iter().copied()).unwrap(), ..Order::default() }, None);
        for seed in 0..12 {
            assert_eq!(kinds(&of(seed, &["hearts", "Flat stars"])), ["Heart", "Star"].into());
            for i in 0..Pieces::ALL.len() {
                let p = of(seed, &[Pieces::ALL[i]]);
                assert!(p.objects.is_empty());
                if seed == 0 {
                    check(&p, Pieces::ALL[i]);
                }
                // All but one, where chance still chooses.
                let mut rest = Pieces::default();
                rest.set(i, false);
                let q = kaleidoscope(seed, &Order { pieces: rest, ..Order::default() }, None);
                // Both ribbons are petals.
                assert!([2, 6].contains(&i) || !kinds(&q).contains(p.shape.kind.label()), "{}", Pieces::ALL[i]);
                assert!((1..8).contains(&(q.objects.len() + 1)));
            }
        }
        assert!(Pieces::named(["teapots"]).is_err());
        // Nothing at all would be an empty tube.
        assert!(!of(1, &[]).objects.is_empty());
    }

    #[test]
    fn words_and_objects_fall_in_a_kaleidoscope() {
        let red = [[200, 0, 0]; 3];
        let gear = Thing { name: "1 Gear".into(), shape: Shape { kind: ShapeKind::Gear, structure: StructureKind::Menger, size_x: 40.0, guest: Some(Default::default()), ..Shape::default() }, colors: red };
        let mut order = Order { words: " Giri, ,2027 ".into(), things: vec![gear.clone()], pieces: Pieces::named([]).unwrap(), ..Order::default() };
        let p = kaleidoscope(4, &order, None);
        check(&p, "own pieces");
        let shapes: Vec<&Shape> = (0..=p.objects.len()).map(|n| p.shape_of(n)).collect();
        assert_eq!(shapes.iter().map(|s| s.kind).collect::<Vec<_>>(), [ShapeKind::Text, ShapeKind::Text, ShapeKind::Gear]);
        assert_eq!((&*shapes[0].text.says, &*shapes[1].text.says), ("Giri", "2027"));
        assert!(shapes.iter().all(|s| s.structure == StructureKind::Falling && s.guest.is_none() && (crate::ifs::half_size(s).max_element() - REACH).abs() < 0.01));
        assert_eq!(p.objects[1].colors, red);
        // Together with all others there is still room.
        order.pieces = Pieces::default();
        order.things = vec![gear; 20];
        let p = kaleidoscope(4, &order, None);
        check(&p, "many of them");
        assert!(p.objects.len() > 8);
        let text = serde_json::to_string(&order).unwrap();
        assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
    }

    #[test]
    fn every_planetarium_is_valid_and_different() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..60u64 {
            let (colours, trails) = (Colours::ALL[i as usize % 4].0, Trails::ALL[i as usize / 4 % 4].0);
            let p = planetarium(i, colours, trails, None);
            assert_eq!(p, planetarium(i, colours, trails, None));
            assert!(seen.insert(p.to_json()));
            check(&p, &format!("planetarium {i}"));
        }
    }
}
