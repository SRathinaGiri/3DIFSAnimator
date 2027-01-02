//! The project document and its JSON format.
//!
//! The JSON layout is a superset of the one written by the original Qt/Python
//! application (schema versions 1 and 2), so those files open directly. New
//! fields that change how a scene looks default to "off" for old files.

use crate::letters::Words;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 4;
/// Objects in a scene besides the main one.
pub const MAX_OBJECTS: usize = 11;
pub const MAX_ITERATIONS: i32 = 400;
/// An object with more than this missing counts as not there.
pub const GONE: f32 = 0.999;

macro_rules! label_enum {
    ($(#[$m:meta])* $name:ident { $first:ident = $first_label:literal $(, $var:ident = $label:literal)* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            #[default]
            #[serde(rename = $first_label)]
            $first,
            $(#[serde(rename = $label)] $var,)*
        }
        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first $(, $name::$var)*];
            pub fn label(self) -> &'static str {
                match self { $name::$first => $first_label $(, $name::$var => $label)* }
            }
        }
    };
}

label_enum!(ShapeKind {
    Cube = "Cube",
    Cylinder = "Cylinder",
    Sphere = "Sphere",
    Torus = "Torus",
    Tetrahedron = "Tetrahedron",
    Octahedron = "Octahedron",
    Icosahedron = "Icosahedron",
    Dodecahedron = "Dodecahedron",
    Cone = "Cone",
    Prism = "Hex Prism",
    Crystal = "Crystal",
    Pyramid = "Pyramid",
    Capsule = "Capsule",
    RoundedCube = "Rounded Cube",
    Gem = "Gem",
    Stellated = "Stellated Star",
    Frame = "Cube Frame",
    Ring = "Ring",
    TorusKnot = "Torus Knot",
    Spring = "Spring",
    Mobius = "Mobius Strip",
    Star = "Star",
    Gear = "Gear",
    Heart = "Heart",
    Cross = "Cross",
    Plane = "Tile",
    Skull = "Skull",
    Mushroom = "Mushroom",
    Turret = "Turret",
    Column = "Column",
    Arch = "Arch",
    Sunburst = "Sunburst",
    Ammonite = "Ammonite",
    Mandelbulb = "Mandelbulb",
    JuliaSolid = "Julia Solid",
    Gyroid = "Gyroid",
    Supershape = "Supershape",
    Harmonic = "Harmonic",
    Petal = "Petal",
    Text = "Text",
    Custom = "Imported Mesh",
});

impl ShapeKind {
    /// Whether one can look right through it from its middle.
    pub fn has_gaps(self) -> bool {
        use ShapeKind::*;
        matches!(self, Torus | Frame | Ring | TorusKnot | Spring | Mobius | Arch | Petal | Text | Custom)
    }
}

label_enum!(
    /// What one copy of a text is.
    LetterCut {
        Letters = "Letters",
        Whole = "Whole",
        Turns = "Turns",
    }
);

label_enum!(LineUp {
    Centre = "Centre",
    Left = "Left",
    Right = "Right",
});

/// A text, for the Text shape and the Writing structure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lettering {
    /// What it says at the beginning. Moves change it with [`Transform::says`].
    pub says: String,
    /// Name of a font of this computer; empty for a plain one.
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    /// Letters: each is a copy of its own, in its place. Whole: all are one form.
    /// Turns: every copy shows the next letter.
    pub cut: LetterCut,
    pub align: LineUp,
    /// From front to back, compared with the height of a capital.
    pub thick: f32,
    /// How round the edges are, from 0 to 1.
    pub round: f32,
    /// More room between letters, in heights of a capital.
    pub gap: f32,
    /// Distance of the lines, where 1 is usual.
    pub lines: f32,
}
impl Default for Lettering {
    fn default() -> Self {
        Self { says: "Hello".into(), font: String::new(), bold: true, italic: false, cut: LetterCut::Letters, align: LineUp::Centre, thick: 0.3, round: 0.3, gap: 0.0, lines: 1.0 }
    }
}

/// A shape an object has for a while, and what it says then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub kind: ShapeKind,
    pub says: Words,
}

label_enum!(MusicPart {
    Volume = "Volume",
    Bass = "Bass",
    Middle = "Middle",
    Treble = "Treble",
    Beat = "Beat",
});

label_enum!(PathWay {
    Fly = "Fly",
    Grow = "Grow",
    Parade = "Parade",
});

label_enum!(PathFace {
    Forward = "Forward",
    Thread = "Thread",
    Still = "Still",
});

label_enum!(PathCurve {
    Circle = "Circle",
    Eight = "Figure Eight",
    Spiral = "Spiral",
    Wave = "Wave",
    Loop = "Loop",
    Heart = "Heart",
    Knot = "Knot",
    Rose = "Rose",
});

label_enum!(
    /// What light does at the surface of a form.
    Look {
        Plain = "Plain",
        Mirror = "Mirror",
        Glass = "Glass",
    }
);

label_enum! {
    /// What is seen of the ground.
    GroundLook {
        None = "None",
        Shadows = "Shadows",
        Stage = "Stage",
    }
}

label_enum!(
    /// What a magnet does to the copies of other objects.
    Force {
        None = "None",
        Pull = "Pull",
        Push = "Push",
        Swirl = "Swirl",
        Face = "Face",
        Swell = "Swell",
    }
);

label_enum!(ScatterWay {
    Burst = "Burst",
    Swirl = "Swirl",
    Wind = "Wind",
    Fall = "Fall",
});

label_enum!(
/// From where an object flies in or to where it flies off, as the camera sees it.
Side {
    None = "None",
    Left = "Left",
    Right = "Right",
    Above = "Above",
    Below = "Below",
    Front = "Front",
    Behind = "Behind",
});

label_enum!(FoldMode {
    None = "None",
    Mirror = "Mirror",
    PolyFold = "PolyFold",
    Symmetry = "Symmetry",
    Dihedral = "Dihedral",
    Octant = "Octant Mirror",
    Tetrahedral = "Tetrahedral",
    Octahedral = "Octahedral",
    CubeMirrors = "Cube Mirrors",
    StarMirrors = "Star Mirrors",
});

impl FoldMode {
    /// Whether the fold count setting has any effect.
    pub fn uses_count(self) -> bool {
        matches!(self, FoldMode::PolyFold | FoldMode::Symmetry | FoldMode::Dihedral)
    }
}

label_enum!(
    /// How the step transform evolves from one iteration to the next.
    IterationRule {
        Repeat = "Repeat",
        Alternate = "Alternate",
        Accelerate = "Accelerate",
        Wave = "Wave",
        Reflect = "Reflect",
    }
);

label_enum!(
    /// A branching map set applied to the base shape before iteration.
    StructureKind {
        None = "None",
        Sierpinski = "Sierpinski Tetrahedron",
        Octa = "Octahedron Fractal",
        Menger = "Menger Sponge",
        Jerusalem = "Jerusalem Cube",
        Cantor = "Cantor Dust",
        Vicsek = "Vicsek Cross",
        AmazingBox = "Amazing Box",
        Tree = "Fractal Tree",
        Spiral = "Spiral Branch",
        Custom = "Custom Maps",
        Julia = "Julia Set",
        Apollonian = "Apollonian Spheres",
        Hopf = "Hopf Rings",
        Lorenz = "Lorenz Attractor",
        Aizawa = "Aizawa Attractor",
        Thomas = "Thomas Attractor",
        Halvorsen = "Halvorsen Attractor",
        Field = "Field",
        Falling = "Falling Pieces",
        Orbits = "Orbits",
        Writing = "Writing",
        Scenery = "Scenery",
    }
);

label_enum!(
    /// A curved transformation: unlike a move, turn or scale, it bends space.
    Warp {
        None = "None",
        Twist = "Twist",
        Bend = "Bend",
        Swirl = "Swirl",
        Inversion = "Inversion",
        Power = "Power",
        Ripple = "Ripple",
        Flow = "Flow",
    }
);

label_enum!(
    /// What an object shows of the planets of the Orbits structure.
    OrbitPart {
        Planets = "Planets",
        Moons = "Moons",
        Rings = "Rings",
        Suns = "Suns",
        Paths = "Planet trails",
        MoonPaths = "Moon trails",
        Strings = "Strings",
        Stars = "Star field",
    }
);

label_enum!(
    /// Which copies move first.
    WaveOrder {
        None = "Together",
        Outward = "First to last",
        Inward = "Last to first",
        Middle = "From the middle",
        Scattered = "Scattered",
    }
);

label_enum!(
    /// What a moving copy leaves behind.
    TailStyle {
        None = "None",
        Tail = "Tail",
        Path = "Path",
        Strings = "Strings",
        Echoes = "Echoes",
    }
);

label_enum!(
    /// Where a petal shows its second colour.
    Markings {
        Plain = "Plain",
        Throat = "Throat",
        Tips = "Tips",
        Edges = "Edges",
        Stripe = "Stripe",
        Veins = "Veins",
    }
);

label_enum!(Easing {
    Linear = "Linear",
    In = "Ease In",
    Out = "Ease Out",
    InOut = "Ease In Out",
    Sine = "Smooth",
    Back = "Overshoot",
    Elastic = "Elastic",
    Bounce = "Bounce",
    Hold = "Hold",
});

label_enum!(ViewMode {
    Mono = "Mono",
    Cross = "Cross View",
    Parallel = "Parallel View",
    HalfSbs = "Half SBS",
    OverUnder = "Over / Under",
    Anaglyph = "Anaglyph",
    Interlaced = "Interlaced",
});

impl ViewMode {
    pub fn is_stereo(self) -> bool {
        self != ViewMode::Mono
    }
}

label_enum!(AnaglyphKind {
    Color = "Red / Cyan",
    Half = "Red / Cyan (half colour)",
    Gray = "Red / Cyan (grey)",
    Dubois = "Red / Cyan (Dubois)",
    AmberBlue = "Amber / Blue",
    GreenMagenta = "Green / Magenta",
});

label_enum!(WireStyle {
    Lines = "Lines",
    Tubes = "Tubes",
});

label_enum!(ColorSource {
    Iteration = "Iteration",
    Depth = "Branch",
    Fold = "Fold copy",
    Height = "Height",
    Radius = "Distance from centre",
    Level = "Level",
});

label_enum!(
    /// Where an object grows on every copy of its parent.
    Sides {
        All = "All six sides",
        Top = "Top",
        Ends = "Top and bottom",
        Around = "Around",
        Corners = "Corners",
        Everywhere = "Everywhere",
        Center = "In its place",
    }
);

impl Sides {
    pub fn uses_count(self) -> bool {
        matches!(self, Self::Around | Self::Everywhere)
    }
}

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInfo {
    pub app: String,
    pub schema_version: u32,
}
impl Default for ProjectInfo {
    fn default() -> Self {
        Self { app: "IFS Animator".into(), schema_version: SCHEMA_VERSION }
    }
}

/// One contraction of a custom iterated function system.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IfsMap {
    pub scale: f32,
    pub rotation: [f32; 3],
    /// Offset in units of half the base shape's size.
    pub offset: [f32; 3],
}
impl Default for IfsMap {
    fn default() -> Self {
        Self { scale: 0.5, rotation: [0.0; 3], offset: [0.0, 0.0, 0.5] }
    }
}

/// The outline, bend and colouring of the Petal shape. A petal grows along its
/// X axis from a foot at -0.5; the shape's size gives length and width.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Petal {
    /// -1 notched like a heart, 0 round, 1 pointed.
    pub tip: f32,
    /// Where along its length it is widest, 0..1.
    pub widest: f32,
    /// Width of the foot compared with the widest place.
    pub foot: f32,
    /// How far the sides rise into a spoon. Negative droops them.
    pub cup: f32,
    /// Degrees the petal bends from foot to tip. Positive curls up and in.
    pub curl: f32,
    /// Strength of the waves along the rim.
    pub ruffle: f32,
    pub waves: f32,
    /// Compared with the length.
    pub thickness: f32,
    pub markings: Markings,
    pub marking_color: Rgb,
    /// How much of the petal the markings take, 0..1.
    pub marking_size: f32,
}
impl Default for Petal {
    fn default() -> Self {
        Self {
            tip: 0.3,
            widest: 0.6,
            foot: 0.3,
            cup: 0.3,
            curl: 25.0,
            ruffle: 0.0,
            waves: 4.0,
            thickness: 0.04,
            markings: Markings::Plain,
            marking_color: [255, 224, 120],
            marking_size: 0.5,
        }
    }
}

/// What every copy of a form leaves behind as it moves.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tail {
    pub style: TailStyle,
    /// How long it stays visible. A Path stays for good.
    pub seconds: f32,
    pub width: f32,
    /// Light of its own.
    pub shine: f32,
    /// How much it lights up what is near it.
    pub light: f32,
    /// The colours run along it, instead of each copy keeping its own.
    pub rainbow: bool,
}
impl Tail {
    pub fn gives_light(&self) -> bool {
        self.style != TailStyle::None && self.light > 0.0
    }
}
impl Default for Tail {
    fn default() -> Self {
        Self { style: TailStyle::None, seconds: 1.0, width: 1.0, shine: 0.8, light: 0.0, rainbow: false }
    }
}

/// Lets the copies of a form move one after another instead of all at once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wave {
    pub order: WaveOrder,
    /// Part of every move that passes before the last copy starts.
    pub spread: f32,
    /// Never wait for each other: the last copy is always `seconds` behind.
    pub flows: bool,
    pub seconds: f32,
}
impl Default for Wave {
    fn default() -> Self {
        Self { order: WaveOrder::None, spread: 0.6, flows: false, seconds: 1.0 }
    }
}

/// Something that follows a part of the music.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub to: MusicPart,
    /// How much, where 0 is off and 1 is a lot.
    pub amount: f32,
    /// Seconds in which it dies away.
    pub fade: f32,
}
impl Default for Step {
    fn default() -> Self {
        Self::to(MusicPart::Beat)
    }
}
impl Step {
    pub fn to(to: MusicPart) -> Self {
        Self { to, amount: 0.0, fade: 0.25 }
    }
}

/// How an object dances to [`View::audio_file`]. All of it comes on top of the
/// moves and dies away with the music.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dance {
    /// The whole object swells. 1 doubles it.
    pub size: Step,
    /// Every copy swells where it is.
    pub pulse: Step,
    /// Copies come out with the music, and only a part stays without it.
    pub grow: Step,
    /// The copies move apart.
    pub open: Step,
    /// Every copy turns further from the last. 1 is 20 degrees.
    pub curl: Step,
    /// The whole object keeps turning, the faster the louder. 1 is a turn a second.
    pub spin: Step,
    /// Up, or away from what it grows on. 1 is its own height.
    pub jump: Step,
    /// Colours change. 1 is half way round the colour wheel.
    pub hue: Step,
    /// The copies burst into dust.
    pub scatter: Step,
    /// Seconds the music takes from the first copy to the last.
    pub ripple: f32,
}
impl Default for Dance {
    fn default() -> Self {
        use MusicPart::*;
        Self {
            size: Step::to(Bass),
            pulse: Step::to(Beat),
            grow: Step::to(Volume),
            open: Step::to(Bass),
            curl: Step::to(Middle),
            spin: Step::to(Volume),
            jump: Step::to(Beat),
            hue: Step::to(Treble),
            scatter: Step::to(Beat),
            ripple: 0.0,
        }
    }
}
impl Dance {
    pub fn steps_mut(&mut self) -> [&mut Step; 9] {
        [&mut self.size, &mut self.pulse, &mut self.grow, &mut self.open, &mut self.curl, &mut self.spin, &mut self.jump, &mut self.hue, &mut self.scatter]
    }

    pub fn is_on(&self) -> bool {
        let mut all = *self;
        all.steps_mut().iter().any(|s| s.amount != 0.0)
    }
}

/// What the music does to the whole scene, and where in the song it begins.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Music {
    /// Second of the song at which the animation starts.
    pub start: f32,
    /// Bright parts shine out.
    pub glow: Step,
    /// The camera moves in.
    pub zoom: Step,
}
impl Default for Music {
    fn default() -> Self {
        Self { start: 0.0, glow: Step::to(MusicPart::Beat), zoom: Step::to(MusicPart::Bass) }
    }
}

/// What the music adds to a [`Transform`] at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    pub size: f32,
    pub pulse: f32,
    pub jump: f32,
}

/// A curve a form travels on. How far it has come is [`Transform::travel`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    /// Drawn in the scene, or from the spot the object grows on.
    pub points: Vec<[f32; 3]>,
    /// Leads back to its start, for as many rounds as wanted.
    pub closed: bool,
    pub by: PathWay,
    pub face: PathFace,
    /// Part of the way between one copy and the next in a parade.
    pub gap: f32,
}
impl Default for Route {
    fn default() -> Self {
        Self { points: vec![], closed: false, by: PathWay::Fly, face: PathFace::Forward, gap: 0.03 }
    }
}

/// How an object comes into a move or goes at its end: any of these together,
/// or none of them to be there or gone at once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Passage {
    /// From nothing to its full size, or back.
    pub grow: bool,
    pub fade: bool,
    /// Copy after copy.
    pub each: bool,
    /// Degrees it turns about its upright axis on the way.
    pub turn: f32,
    pub fly: Side,
    /// How far it flies, where 1 is just out of the picture.
    pub far: f32,
    /// Out of dust that flies like this, or into it.
    pub dust: Option<Scatter>,
    /// Which part of the move it takes, at its beginning or end.
    pub part: f32,
    /// Or none for that of the move.
    pub easing: Option<Easing>,
    /// How much of the object is still missing once it came in, as in
    /// [`Transform::absent`]. Nothing for exits.
    pub less: f32,
}
impl Default for Passage {
    fn default() -> Self {
        Self::CUT
    }
}
impl Passage {
    /// At once.
    pub const CUT: Self = Self { grow: false, fade: false, each: false, turn: 0.0, fly: Side::None, far: 1.0, dust: None, part: 1.0, easing: None, less: 0.0 };
    pub const GROW: Self = Self { grow: true, ..Self::CUT };
    pub const ENTRIES: [&str; 7] = ["Just show", "Grow", "Fade", "Turn", "Fly", "Gather", "One by one"];
    pub const EXITS: [&str; 7] = ["Just hide", "Shrink", "Fade", "Turn", "Fly", "Scatter", "One by one"];

    /// Whether it does what stands at a place in the lists above.
    pub fn does(&self, what: usize) -> bool {
        match what {
            0 => !(1..7).any(|w| self.does(w)),
            1 => self.grow,
            2 => self.fade,
            3 => self.turn != 0.0,
            4 => self.fly != Side::None,
            5 => self.dust.is_some(),
            _ => self.each,
        }
    }

    /// Let it do that too, or no longer. The first place clears all others.
    pub fn set(&mut self, what: usize, on: bool) {
        match what {
            0 => *self = Self { part: self.part, easing: self.easing, less: self.less, ..Self::CUT },
            1 => self.grow = on,
            2 => self.fade = on,
            3 => self.turn = if on { 180.0 } else { 0.0 },
            4 => self.fly = if on { Side::Left } else { Side::None },
            5 => self.dust = on.then(Scatter::default),
            _ => self.each = on,
        }
    }

    /// The same with whatever differs between two others.
    pub fn with_changes(&self, before: &Self, after: &Self) -> Self {
        fn pick<T: PartialEq>(own: T, before: T, after: T) -> T {
            if before == after { own } else { after }
        }
        Self {
            grow: pick(self.grow, before.grow, after.grow),
            fade: pick(self.fade, before.fade, after.fade),
            each: pick(self.each, before.each, after.each),
            turn: pick(self.turn, before.turn, after.turn),
            fly: pick(self.fly, before.fly, after.fly),
            far: pick(self.far, before.far, after.far),
            dust: pick(self.dust, before.dust, after.dust),
            part: pick(self.part, before.part, after.part),
            easing: pick(self.easing, before.easing, after.easing),
            less: self.less,
        }
    }

    pub fn is_cut(&self) -> bool {
        self.does(0)
    }
}

/// How far an object is from being all there while it comes or goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passing {
    /// How much of its passage is still to come, or done already if it goes.
    pub away: f32,
    /// How much it has faded.
    pub fade: f32,
    /// How much of its copies is missing.
    pub fewer: f32,
    pub off: [f32; 3],
}

/// How the copies of a form come apart, see [`Transform::flies`]. How far they
/// have is [`Transform::scatter`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scatter {
    pub way: ScatterWay,
    /// How far the pieces go, compared with the size of the whole form.
    pub reach: f32,
    /// Size of the pieces once they are on their own.
    pub grain: f32,
}
impl Default for Scatter {
    fn default() -> Self {
        Self { way: ScatterWay::Burst, reach: 0.6, grain: 0.9 }
    }
}

/// How a form deals with light. The rest of its finish is shared by all forms.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Surface {
    pub look: Look,
    /// How much of the light a mirror gives back, or how clear glass is.
    pub clear: f32,
    /// How strongly its own colour dyes what is seen in it.
    pub tint: f32,
    /// How strongly glass bends light: 1 not at all, 1.5 window glass, 2.4 diamond.
    pub bend: f32,
    /// Rainbow edges, as glass bends every colour a little differently.
    pub rainbow: f32,
}
impl Default for Surface {
    fn default() -> Self {
        Self { look: Look::Plain, clear: 0.9, tint: 0.4, bend: 1.45, rainbow: 0.0 }
    }
}

/// The force an object has on the copies of others near it. A move can switch
/// it on and off by [`Transform::rest`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Magnet {
    pub does: Force,
    /// 1 is all the way. Below 0 it does the opposite.
    pub strength: f32,
    /// How far from its surface it can be felt.
    pub reach: f32,
}
impl Default for Magnet {
    fn default() -> Self {
        Self { does: Force::None, strength: 0.8, reach: 4.0 }
    }
}

/// Softness of a real camera. Every picture is then put together from many.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blur {
    /// Part of each frame the shutter stays open. Film uses a half.
    pub motion: f32,
    /// Opening of the lens. What is out of focus gets soft.
    pub lens: f32,
    /// Sharp distance, where 1 is the point the camera looks at.
    pub focus: f32,
    /// Pictures per frame.
    pub samples: i32,
}
impl Default for Blur {
    fn default() -> Self {
        Self { motion: 0.0, lens: 0.0, focus: 1.0, samples: 48 }
    }
}
impl Blur {
    pub fn is_on(&self) -> bool {
        self.motion > 0.0 || self.lens > 0.0
    }
}

/// Choices of the structures that move by themselves, Falling Pieces and Orbits.
/// Objects with the same seed belong together.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chance {
    pub seed: u32,
    /// This object is every `shares`-th falling piece, starting at `share`.
    pub share: i32,
    pub shares: i32,
    pub part: OrbitPart,
    /// What the Scenery structure shows; `share` is the layer of it.
    pub world: crate::worlds::World,
    /// Size of the pieces or planets, or width of the trails.
    pub size: f32,
    /// Length of the trails in degrees of morph.
    pub trail: f32,
    /// Trails that thin out behind, instead of being drawn from the start.
    pub fades: bool,
}
impl Default for Chance {
    fn default() -> Self {
        Self { seed: 1, share: 0, shares: 1, part: OrbitPart::Planets, world: Default::default(), size: 1.0, trail: 60.0, fades: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    #[serde(rename = "type")]
    pub kind: ShapeKind,
    /// A flower, kaleidoscope or planetarium in place of the shape.
    pub guest: Option<crate::guest::Guest>,
    pub mesh_path: String,
    pub size_x: f32,
    pub size_y: f32,
    pub size_z: f32,
    pub vertices: f32,
    pub faces: f32,
    pub smooth: bool,
    pub fold_mode: FoldMode,
    pub fold_count: i32,
    pub rule: IterationRule,
    pub structure: StructureKind,
    pub structure_depth: i32,
    /// Keep the intermediate generations (trees) rather than only the last one.
    pub structure_keep: bool,
    pub maps: Vec<IfsMap>,
    /// The constant of q² + c, for Julia structures and solids.
    pub julia_c: [f32; 3],
    pub petal: Petal,
    pub text: Lettering,
    pub chance: Chance,
    /// Light of its own, for suns and lamps.
    pub shine: f32,
    pub tail: Tail,
    pub wave: Wave,
    pub path: Route,
    /// Others that moves set out on, see [`Transform::path`].
    pub paths: Vec<Route>,
    /// What moves make of the fractal, see [`Transform::fractal`].
    pub fractals: Vec<Fractal>,
    pub dance: Dance,
    pub magnet: Magnet,
    pub surface: Surface,
    /// How strongly it bends is [`Transform::warp`].
    pub warp: Warp,
    /// Bend at every step, so the curve itself is iterated.
    pub warp_each: bool,
    /// Distance over which the bending happens.
    pub warp_radius: f32,
}
impl Default for Shape {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Cube,
            guest: None,
            mesh_path: String::new(),
            size_x: 2.0,
            size_y: 2.0,
            size_z: 2.0,
            vertices: 96.0,
            faces: 144.0,
            smooth: true,
            fold_mode: FoldMode::None,
            fold_count: 4,
            rule: IterationRule::Repeat,
            structure: StructureKind::None,
            structure_depth: 3,
            structure_keep: false,
            maps: Vec::new(),
            julia_c: [-0.4, 0.6, 0.0],
            petal: Petal::default(),
            text: Lettering::default(),
            chance: Chance::default(),
            shine: 0.0,
            tail: Tail::default(),
            wave: Wave::default(),
            path: Route::default(),
            paths: vec![],
            fractals: vec![],
            dance: Dance::default(),
            magnet: Magnet::default(),
            surface: Surface::default(),
            warp: Warp::None,
            warp_each: false,
            warp_radius: 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Light {
    pub enabled: bool,
    pub color: Rgb,
    pub position: [f32; 3],
}
impl Default for Light {
    fn default() -> Self {
        Self { enabled: true, color: [255; 3], position: [8.0, 8.0, 10.0] }
    }
}

pub fn default_lights() -> Vec<Light> {
    vec![
        Light { enabled: true, color: [255, 244, 214], position: [8.0, 8.0, 10.0] },
        Light { enabled: true, color: [214, 235, 255], position: [-8.0, 8.0, 10.0] },
        Light { enabled: true, color: [255, 214, 235], position: [8.0, -8.0, 10.0] },
        Light { enabled: true, color: [214, 255, 227], position: [-8.0, -8.0, 10.0] },
    ]
}

/// The shadows that solid forms cast on each other and on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shadows {
    pub on: bool,
    /// 1 takes all light of a lamp away.
    pub strength: f32,
    /// How large the lamps are. 0 gives hard edges.
    pub softness: f32,
    /// How dark narrow places get, where little light comes in from anywhere.
    pub corners: f32,
}
impl Default for Shadows {
    fn default() -> Self {
        Self { on: false, strength: 1.0, softness: 0.3, corners: 0.6 }
    }
}

/// Something flat under the scene for shadows to fall on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground {
    pub seen: GroundLook,
    pub height: f32,
    /// How far from the middle it has faded away.
    pub size: f32,
    pub color: Rgb,
}
impl Default for Ground {
    fn default() -> Self {
        Self { seen: GroundLook::None, height: -2.5, size: 20.0, color: [150, 154, 166] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    pub preset: String,
    pub hollow: bool,
    pub wire_style: WireStyle,
    pub wire_thickness: f32,
    /// Draw feature edges on top of the solid faces.
    pub edges: bool,
    /// Opacity in percent.
    pub alpha: f32,
    pub additive: bool,
    pub color: Rgb,
    pub gradient_enabled: bool,
    pub gradient_left: Rgb,
    pub gradient_mid: Rgb,
    pub gradient_right: Rgb,
    pub gradient_speed: f32,
    pub gradient_source: ColorSource,
    /// Whole gradient cycles travelled over the animation.
    pub gradient_cycles: f32,
    pub ambient: f32,
    pub diffuse: f32,
    pub specular: f32,
    pub gloss: f32,
    pub rim: f32,
    pub glow: f32,
    /// Light of a studio around the scene, seen only in mirrors and glass.
    pub surroundings: f32,
    pub shadows: Shadows,
    pub ground: Ground,
    pub lights: Vec<Light>,
}
impl Default for Material {
    fn default() -> Self {
        Self {
            preset: "Custom".into(),
            hollow: true,
            wire_style: WireStyle::Lines,
            wire_thickness: 0.1,
            edges: false,
            alpha: 90.0,
            additive: false,
            color: [54, 166, 255],
            gradient_enabled: false,
            gradient_left: [54, 166, 255],
            gradient_mid: [255, 191, 0],
            gradient_right: [255, 92, 138],
            gradient_speed: 1.0,
            gradient_source: ColorSource::Iteration,
            gradient_cycles: 0.0,
            ambient: 0.55,
            diffuse: 1.35,
            specular: 0.0,
            gloss: 0.5,
            rim: 0.0,
            glow: 0.0,
            surroundings: 0.6,
            shadows: Shadows::default(),
            ground: Ground::default(),
            lights: default_lights(),
        }
    }
}

/// The per-iteration transform. In the base this is absolute; in a keyframe it
/// is a step relative to the previous state (scale multiplies, the rest adds).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    pub scale_x: f32,
    pub scale_y: f32,
    pub scale_z: f32,
    pub rotate_x: f32,
    pub rotate_y: f32,
    pub rotate_z: f32,
    pub add_x: f32,
    pub add_y: f32,
    pub add_z: f32,
    pub iterations: f32,
    /// Extra rotation in degrees applied by every structure map.
    pub twist: f32,
    /// Multiplier on structure map offsets.
    pub spread: f32,
    /// Hue rotation in degrees.
    pub hue: f32,
    /// Strength of the shape's curved transformation.
    pub warp: f32,
    /// Phase in degrees that carries a curve or equation through its shapes.
    pub morph: f32,
    /// How much of an object is missing: 0 is all there, 1 is not there yet.
    /// A move may change it in part; for the whole way see the next two.
    pub absent: f32,
    /// How the object comes in during this move, if it was not there before, and
    /// how it goes at the end, or none if it stays. Only for moves.
    pub enters: Option<Passage>,
    pub leaves: Option<Passage>,
    /// Its eye was closed in this move: it is gone from its first picture on,
    /// whatever its entry and exit say. They are kept for when it opens again.
    pub hidden: bool,
    /// How much of it was missing at the start before its eye was closed there.
    /// Only for the start.
    pub absent_before: f32,
    #[serde(skip)]
    pub passing: Passing,
    /// Degrees each copy is lifted out of the flat plane about the centre, from
    /// 0 lying flat to 90 upright. With a PolyFold this opens and closes a flower.
    pub raise: f32,
    /// Extra lift from one copy to the next. No copy goes past upright.
    pub raise_step: f32,
    /// Turns the whole object, all copies together, in degrees about the axes of
    /// the scene, or of the spot it grows on.
    pub turn_x: f32,
    pub turn_y: f32,
    pub turn_z: f32,
    /// How firmly an object that does not follow its parent still holds on to it:
    /// 0 it has let go, 1 it follows. A move of -1 lets go slowly.
    pub grip: f32,
    /// How far the copies have come apart: 0 whole, 1 all dust. A move changes it
    /// by 1 to scatter and by -1 to gather.
    pub scatter: f32,
    /// How the pieces fly from this move on, or none to go on as before.
    pub flies: Option<Scatter>,
    /// How they flew before, and how far they have changed over. Only while a
    /// move changes it for pieces that are in the air.
    #[serde(skip)]
    pub flew: Option<Scatter>,
    #[serde(skip)]
    pub veered: f32,
    /// How much of its [`Magnet`] is switched off: 0 it works, 1 it rests.
    pub rest: f32,
    /// How far along its path it has come, where 1 is the whole way.
    pub travel: f32,
    /// The shape every copy melts into during this move. Only for moves.
    pub becomes: Option<ShapeKind>,
    /// The text it changes into during this move, if any. Only for moves.
    pub says: Words,
    /// How far along [`Project::forms_of`] it has come.
    #[serde(skip)]
    pub form: f32,
    #[serde(skip)]
    pub beat: Beat,
    /// What the object does from this move on, or none to go on as before.
    /// Only for moves; at the start its [`Shape`] says it.
    pub tail: Option<Tail>,
    pub wave: Option<Wave>,
    pub magnet: Option<Magnet>,
    pub surface: Option<Surface>,
    /// One of [`Shape::paths`], counted from 1, which it sets out on from where it
    /// is then. 0 leaves the path and stays there.
    pub path: Option<usize>,
    /// The copies are arranged like this from here on; the other numbers of the
    /// move then come on top.
    pub pattern: Option<Pattern>,
    /// One of [`Shape::fractals`], counted from 1, or 0 for that of the shape.
    pub fractal: Option<usize>,
    pub symmetry: Option<Symmetry>,
    pub bend: Option<Bend>,
    pub change: Change,
    /// All this at the moment, where it is known.
    #[serde(skip)]
    pub now: Option<crate::effects::Works>,
}
impl Default for Transform {
    fn default() -> Self {
        Self::STILL
    }
}
impl Transform {
    /// A step that changes nothing.
    /// The most a move may multiply a size by.
    pub const MOST: f32 = 1e4;
    pub const STILL: Self = Self {
        scale_x: 1.0,
        scale_y: 1.0,
        scale_z: 1.0,
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        add_x: 0.0,
        add_y: 0.0,
        add_z: 0.0,
        iterations: 0.0,
        twist: 0.0,
        spread: 1.0,
        hue: 0.0,
        warp: 0.0,
        morph: 0.0,
        absent: 0.0,
        enters: None,
        leaves: None,
        hidden: false,
        absent_before: 0.0,
        passing: Passing { away: 0.0, fade: 0.0, fewer: 0.0, off: [0.0; 3] },
        raise: 0.0,
        raise_step: 0.0,
        turn_x: 0.0,
        turn_y: 0.0,
        turn_z: 0.0,
        grip: 0.0,
        scatter: 0.0,
        flies: None,
        flew: None,
        veered: 0.0,
        rest: 0.0,
        travel: 0.0,
        becomes: None,
        says: Words::NONE,
        form: 0.0,
        beat: Beat { size: 0.0, pulse: 0.0, jump: 0.0 },
        tail: None,
        wave: None,
        magnet: None,
        surface: None,
        path: None,
        pattern: None,
        fractal: None,
        symmetry: None,
        bend: None,
        change: Change::Grow,
        now: None,
    };
}
impl Transform {
    pub fn base_default() -> Self {
        Self { scale_x: 0.9, scale_y: 0.9, scale_z: 0.9, rotate_z: 1.0, iterations: 12.0, ..Self::default() }
    }

    /// How the pieces fly in this state.
    pub fn flight(&self) -> Scatter {
        self.flies.unwrap_or_default()
    }

    /// Whether this move leads to another [`Stage`].
    pub fn changes_form(&self) -> bool {
        self.becomes.is_some() || !self.says.is_empty()
    }

    /// Itself, with whatever differs between two others set as in the second.
    /// When it is there is left alone.
    pub fn with_changes(&self, before: &Transform, after: &Transform) -> Transform {
        let fields = |t: &Transform| serde_json::to_value(t).expect("a transform serialises");
        let (mut mine, a, b) = (fields(self), fields(before), fields(after));
        // A path belongs to one object.
        for (k, v) in b.as_object().into_iter().flatten().filter(|(k, v)| a[k.as_str()] != **v && !["absent", "enters", "leaves", "path", "fractal"].contains(&k.as_str())) {
            let (k, parts) = (k.as_str(), ["tail", "wave", "magnet", "surface", "pattern", "symmetry", "bend"].contains(&k.as_str()));
            if let (true, Some(was), Some(now), true) = (parts, a[k].as_object(), v.as_object(), mine[k].is_object()) {
                now.iter().filter(|(part, v)| was.get(*part) != Some(*v)).for_each(|(part, v)| mine[k][part.as_str()] = v.clone());
            } else {
                mine[k] = v.clone();
            }
        }
        Transform { now: self.now, form: self.form, beat: self.beat, passing: self.passing, ..serde_json::from_value(mine).unwrap_or(*self) }
    }

    /// The entry and the exit that take place in this move, where the object was
    /// so much absent before: what is there cannot come in, and what is not
    /// cannot go. Those wait until the moves before them change.
    pub fn passages(&self, absent: f32) -> (Option<Passage>, Option<Passage>) {
        if self.hidden {
            return (None, None);
        }
        let away = absent > GONE;
        let enters = self.enters.filter(|_| away);
        (enters, self.leaves.filter(|_| !away || enters.is_some()))
    }

    /// The same for a new level of the object. What the object does as a whole
    /// reaches the level anyway, also whether it is there.
    fn for_level(&self) -> Transform {
        Transform {
            hue: 0.0,
            absent: 0.0,
            enters: None,
            leaves: None,
            hidden: false,
            absent_before: 0.0,
            grip: 0.0,
            scatter: 0.0,
            flies: None,
            rest: 0.0,
            travel: 0.0,
            turn_x: 0.0,
            turn_y: 0.0,
            turn_z: 0.0,
            magnet: None,
            path: None,
            ..*self
        }
    }

    fn absent_after(&self, absent: f32) -> f32 {
        match self.passages(absent) {
            _ if self.hidden => 1.0,
            (_, Some(_)) => 1.0,
            (Some(p), None) => p.less,
            _ => (absent + self.absent).clamp(0.0, 1.0),
        }
    }

    /// The state reached after applying `step` on top of `self`.
    pub fn then(&self, step: &Transform) -> Transform {
        if let Some(p) = &step.pattern {
            return p.onto(self).then(&Transform { pattern: None, ..*step });
        }
        Transform {
            scale_x: self.scale_x * step.scale_x,
            scale_y: self.scale_y * step.scale_y,
            scale_z: self.scale_z * step.scale_z,
            rotate_x: self.rotate_x + step.rotate_x,
            rotate_y: self.rotate_y + step.rotate_y,
            rotate_z: self.rotate_z + step.rotate_z,
            add_x: self.add_x + step.add_x,
            add_y: self.add_y + step.add_y,
            add_z: self.add_z + step.add_z,
            iterations: (self.iterations + step.iterations).clamp(1.0, MAX_ITERATIONS as f32),
            twist: self.twist + step.twist,
            spread: self.spread * step.spread,
            hue: self.hue + step.hue,
            warp: self.warp + step.warp,
            morph: self.morph + step.morph,
            absent: step.absent_after(self.absent),
            enters: None,
            leaves: None,
            hidden: false,
            absent_before: 0.0,
            passing: Passing::default(),
            raise: self.raise + step.raise,
            raise_step: self.raise_step + step.raise_step,
            turn_x: self.turn_x + step.turn_x,
            turn_y: self.turn_y + step.turn_y,
            turn_z: self.turn_z + step.turn_z,
            grip: (self.grip + step.grip).clamp(0.0, 1.0),
            scatter: (self.scatter + step.scatter).clamp(0.0, 1.0),
            flies: step.flies.or(self.flies),
            flew: None,
            veered: 0.0,
            rest: (self.rest + step.rest).clamp(0.0, 1.0),
            travel: self.travel + step.travel,
            becomes: None,
            says: Words::NONE,
            form: self.form + step.changes_form() as u32 as f32,
            beat: self.beat,
            tail: None,
            wave: None,
            magnet: None,
            surface: None,
            path: None,
            pattern: None,
            fractal: None,
            symmetry: None,
            bend: None,
            change: Change::Grow,
            now: None,
        }
    }

    pub fn lerp(&self, o: &Transform, t: f32) -> Transform {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Transform {
            scale_x: l(self.scale_x, o.scale_x),
            scale_y: l(self.scale_y, o.scale_y),
            scale_z: l(self.scale_z, o.scale_z),
            rotate_x: l(self.rotate_x, o.rotate_x),
            rotate_y: l(self.rotate_y, o.rotate_y),
            rotate_z: l(self.rotate_z, o.rotate_z),
            add_x: l(self.add_x, o.add_x),
            add_y: l(self.add_y, o.add_y),
            add_z: l(self.add_z, o.add_z),
            iterations: l(self.iterations, o.iterations),
            twist: l(self.twist, o.twist),
            spread: l(self.spread, o.spread),
            hue: l(self.hue, o.hue),
            warp: l(self.warp, o.warp),
            morph: l(self.morph, o.morph),
            absent: l(self.absent, o.absent),
            enters: None,
            leaves: None,
            hidden: false,
            absent_before: 0.0,
            passing: Passing::default(),
            raise: l(self.raise, o.raise),
            raise_step: l(self.raise_step, o.raise_step),
            turn_x: l(self.turn_x, o.turn_x),
            turn_y: l(self.turn_y, o.turn_y),
            turn_z: l(self.turn_z, o.turn_z),
            grip: l(self.grip, o.grip),
            scatter: l(self.scatter, o.scatter),
            flies: o.flies,
            // What is still whole just leaves in the new way.
            flew: (self.flight() != o.flight() && (self.scatter > 0.0 || o.scatter <= 0.0)).then(|| self.flight()),
            veered: t.clamp(0.0, 1.0),
            rest: l(self.rest, o.rest),
            travel: l(self.travel, o.travel),
            becomes: None,
            says: Words::NONE,
            // Swinging past the end would begin the next shape.
            form: self.form + (o.form - self.form) * t.clamp(0.0, 1.0),
            beat: self.beat,
            tail: None,
            wave: None,
            magnet: None,
            surface: None,
            path: None,
            pattern: None,
            fractal: None,
            symmetry: None,
            bend: None,
            change: Change::Grow,
            now: None,
        }
    }
}

label_enum!(
    /// How a move passes from one pattern, fractal or symmetry to another: the old
    /// copies shrink away while the new ones grow, or it happens at once.
    Change {
        Grow = "Grow over",
        Cut = "At once",
    }
);

/// The step from copy to copy, as a move sets it anew.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub rule: IterationRule,
    pub scale_x: f32,
    pub scale_y: f32,
    pub scale_z: f32,
    pub rotate_x: f32,
    pub rotate_y: f32,
    pub rotate_z: f32,
    pub add_x: f32,
    pub add_y: f32,
    pub add_z: f32,
    pub iterations: f32,
    pub raise: f32,
    pub raise_step: f32,
}
impl Default for Pattern {
    fn default() -> Self {
        Self::of(&Transform { iterations: 1.0, ..Transform::default() }, IterationRule::Repeat)
    }
}
impl Pattern {
    /// The one in a state of an object.
    pub fn of(t: &Transform, rule: IterationRule) -> Self {
        Self {
            rule,
            scale_x: t.scale_x,
            scale_y: t.scale_y,
            scale_z: t.scale_z,
            rotate_x: t.rotate_x,
            rotate_y: t.rotate_y,
            rotate_z: t.rotate_z,
            add_x: t.add_x,
            add_y: t.add_y,
            add_z: t.add_z,
            iterations: t.iterations,
            raise: t.raise,
            raise_step: t.raise_step,
        }
    }

    /// A state with this pattern instead of its own.
    pub fn onto(&self, t: &Transform) -> Transform {
        Transform {
            scale_x: self.scale_x,
            scale_y: self.scale_y,
            scale_z: self.scale_z,
            rotate_x: self.rotate_x,
            rotate_y: self.rotate_y,
            rotate_z: self.rotate_z,
            add_x: self.add_x,
            add_y: self.add_y,
            add_z: self.add_z,
            iterations: self.iterations,
            raise: self.raise,
            raise_step: self.raise_step,
            ..*t
        }
    }
}

/// What a move can change about the fractal of a [`Shape`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fractal {
    pub structure: StructureKind,
    pub structure_depth: i32,
    pub structure_keep: bool,
    pub maps: Vec<IfsMap>,
    pub julia_c: [f32; 3],
    pub chance: Chance,
}
impl Default for Fractal {
    fn default() -> Self {
        Self::of(&Shape::default())
    }
}
impl Fractal {
    pub fn of(s: &Shape) -> Self {
        Self { structure: s.structure, structure_depth: s.structure_depth, structure_keep: s.structure_keep, maps: s.maps.clone(), julia_c: s.julia_c, chance: s.chance }
    }

    pub fn onto(&self, s: &mut Shape) {
        (s.structure, s.structure_depth, s.structure_keep) = (self.structure, self.structure_depth, self.structure_keep);
        (s.maps, s.julia_c, s.chance) = (self.maps.clone(), self.julia_c, self.chance);
    }
}

/// The symmetry a move gives.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Symmetry {
    pub fold_mode: FoldMode,
    pub fold_count: i32,
}
impl Default for Symmetry {
    fn default() -> Self {
        Self::of(&Shape::default())
    }
}
impl Symmetry {
    pub fn of(s: &Shape) -> Self {
        Self { fold_mode: s.fold_mode, fold_count: s.fold_count }
    }
}

/// The warp a move gives, and how strong it is then.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bend {
    pub warp: Warp,
    pub strength: f32,
    pub warp_each: bool,
    pub warp_radius: f32,
}
impl Default for Bend {
    fn default() -> Self {
        Self::of(&Shape::default(), 1.0)
    }
}
impl Bend {
    pub fn of(s: &Shape, strength: f32) -> Self {
        Self { warp: s.warp, strength, warp_each: s.warp_each, warp_radius: s.warp_radius }
    }

    pub fn onto(&self, s: &mut Shape) {
        (s.warp, s.warp_each, s.warp_radius) = (self.warp, self.warp_each, self.warp_radius);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub center_x: f32,
    pub center_y: f32,
    pub center_z: f32,
    pub distance: f32,
    pub elevation: f32,
    pub azimuth: f32,
    pub fov: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self { center_x: 0.0, center_y: 0.0, center_z: 0.0, distance: 12.0, elevation: 20.0, azimuth: 35.0, fov: 60.0 }
    }
}
impl Camera {
    pub fn then(&self, m: &CameraMotion) -> Camera {
        Camera {
            center_x: self.center_x + m.pan_x,
            center_y: self.center_y + m.pan_y,
            center_z: self.center_z + m.pan_z,
            distance: (self.distance + m.zoom_delta).max(0.05),
            elevation: self.elevation + m.pitch_delta,
            azimuth: self.azimuth + m.yaw_turns * 360.0,
            fov: (self.fov + m.fov_delta).clamp(5.0, 150.0),
        }
    }
    pub fn lerp(&self, o: &Camera, t: f32) -> Camera {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Camera {
            center_x: l(self.center_x, o.center_x),
            center_y: l(self.center_y, o.center_y),
            center_z: l(self.center_z, o.center_z),
            distance: l(self.distance, o.distance).max(0.05),
            elevation: l(self.elevation, o.elevation),
            azimuth: l(self.azimuth, o.azimuth),
            fov: l(self.fov, o.fov).clamp(5.0, 150.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraMotion {
    pub zoom_delta: f32,
    pub pitch_delta: f32,
    pub yaw_turns: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub pan_z: f32,
    pub fov_delta: f32,
}

/// Another form in the scene with its own shape and iterations. It grows on
/// every copy of its parent, which may itself be such an object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Object {
    /// `Some(0)` is the main form, `Some(n)` is `objects[n - 1]`, and `None`
    /// stands on its own. A parent always comes before its children.
    pub parent: Option<usize>,
    pub visible: bool,
    pub sides: Sides,
    pub side_count: i32,
    /// Grow on every n-th copy of the parent.
    pub every: i32,
    /// Size compared with the parent copy.
    pub size: f32,
    /// Distance from the parent's centre, where 1 is its surface.
    pub distance: f32,
    /// The object's own X axis points outward before this turn.
    pub turn: [f32; 3],
    /// What it takes over from the copy it grows on, besides its place. Without
    /// the turn it stays upright, without the size all are as big as the first,
    /// and without the moves it stays where that copy was when it grew in.
    pub takes_turn: bool,
    pub takes_size: bool,
    pub takes_moves: bool,
    /// Where an object without a parent stands.
    pub position: [f32; 3],
    pub own_colors: bool,
    pub colors: [Rgb; 3],
    pub shape: Shape,
    pub transform: Transform,
    /// Set for the parts of a guest, in a scene that was unfolded.
    #[serde(skip)]
    pub within: Option<crate::guest::Within>,
}
impl Default for Object {
    fn default() -> Self {
        Self {
            parent: Some(0),
            visible: true,
            sides: Sides::All,
            side_count: 6,
            every: 1,
            size: 0.3,
            distance: 1.0,
            turn: [0.0; 3],
            takes_turn: true,
            takes_size: true,
            takes_moves: true,
            position: [0.0; 3],
            own_colors: false,
            colors: [[54, 166, 255], [255, 191, 0], [255, 92, 138]],
            shape: Shape::default(),
            transform: Transform { iterations: 1.0, ..Transform::default() },
            within: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animation {
    pub frames: f32,
    pub current_frame: f32,
    pub fps: f32,
    /// Grow fractional iterations smoothly instead of popping whole ones in.
    pub smooth_iterations: bool,
    /// Omit the duplicate last frame so a looping export has no hitch.
    pub seamless_loop: bool,
}
impl Default for Animation {
    fn default() -> Self {
        Self { frames: 24.0, current_frame: 0.0, fps: 24.0, smooth_iterations: true, seamless_loop: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub mode: ViewMode,
    pub anaglyph: AnaglyphKind,
    pub eye_separation: f32,
    /// Horizontal image shift in percent; tunes convergence.
    pub stereo_window: f32,
    /// Shift the projection instead of the picture, so no columns are lost.
    pub stereo_offaxis: bool,
    pub stereo_border_enabled: bool,
    pub stereo_border_thickness: f32,
    pub stereo_outline_enabled: bool,
    pub stereo_outline_thickness: f32,
    pub stereo_crop_enabled: bool,
    pub background_color: Rgb,
    pub background_gradient: bool,
    pub background_top: Rgb,
    pub fog: f32,
    pub blur: Blur,
    pub preview_quality: f32,
    pub render_quality: f32,
    pub supersample: bool,
    pub export_preset: String,
    pub preview_width: f32,
    pub preview_height: f32,
    pub render_width: f32,
    pub render_height: f32,
    pub transparent_export: bool,
    pub show_floor: bool,
    pub audio_file: String,
    pub sequence_pattern: String,
}
impl View {
    /// Take over how someone likes to watch and export: the 3D layout, picture
    /// size and quality. Colours, fog and music belong to the scene and stay.
    pub fn adopt(&mut self, from: &View) {
        *self = View {
            background_color: self.background_color,
            background_gradient: self.background_gradient,
            background_top: self.background_top,
            fog: self.fog,
            blur: self.blur,
            preview_width: self.preview_width,
            preview_height: self.preview_height,
            transparent_export: self.transparent_export,
            show_floor: self.show_floor,
            audio_file: std::mem::take(&mut self.audio_file),
            ..from.clone()
        };
    }

    /// Only the part that [`View::adopt`] takes over.
    pub fn habits(&self) -> View {
        let mut v = View::default();
        v.adopt(self);
        v
    }
}
impl Default for View {
    fn default() -> Self {
        Self {
            mode: ViewMode::Mono,
            anaglyph: AnaglyphKind::Color,
            eye_separation: 0.5,
            stereo_window: 0.0,
            stereo_offaxis: true,
            stereo_border_enabled: false,
            stereo_border_thickness: 1.0,
            stereo_outline_enabled: false,
            stereo_outline_thickness: 0.5,
            stereo_crop_enabled: true,
            background_color: [17, 19, 23],
            background_gradient: false,
            background_top: [40, 48, 66],
            fog: 0.0,
            blur: Blur::default(),
            preview_quality: 100.0,
            render_quality: 100.0,
            supersample: true,
            export_preset: "Custom".into(),
            preview_width: 480.0,
            preview_height: 270.0,
            render_width: 1920.0,
            render_height: 1080.0,
            transparent_export: false,
            show_floor: true,
            audio_file: String::new(),
            sequence_pattern: "frame_{frame:04d}.png".into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyframeConfig {
    pub transform: Transform,
    /// The same for each entry of [`Project::objects`].
    pub objects: Vec<Transform>,
    pub camera_motion: CameraMotion,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyframe {
    /// Segment length in seconds.
    pub duration: f32,
    pub easing: Easing,
    pub config: KeyframeConfig,
}
impl Default for Keyframe {
    fn default() -> Self {
        Self { duration: 1.0, easing: Easing::Linear, config: KeyframeConfig::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyframes {
    pub items: Vec<Keyframe>,
}
impl Default for Keyframes {
    fn default() -> Self {
        Self { items: vec![Keyframe::default()] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub project: ProjectInfo,
    pub shape: Shape,
    pub material: Material,
    pub transform: Transform,
    /// The main form only carries other objects and is not drawn.
    pub hide_main: bool,
    /// The main form was deleted. It stays hidden and is not listed anywhere.
    pub no_main: bool,
    pub objects: Vec<Object>,
    pub animation: Animation,
    pub camera: Camera,
    pub view: View,
    pub music: Music,
    pub keyframes: Keyframes,
    /// In a scene frozen by [`Project::hold`], the [`Project::ties_of`] its objects.
    #[serde(skip)]
    pub held: Vec<Ties>,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            project: ProjectInfo::default(),
            shape: Shape::default(),
            material: Material::default(),
            transform: Transform::base_default(),
            hide_main: false,
            no_main: false,
            objects: vec![],
            animation: Animation::default(),
            camera: Camera::default(),
            view: View::default(),
            music: Music::default(),
            keyframes: Keyframes::default(),
            held: vec![],
        }
    }
}

/// What an object that does not follow its parent goes by instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Ties {
    /// The state its parents are in for it.
    pub seen: crate::timeline::Pose,
    /// The state when it started to let go, whose first copy sets its size.
    pub start: crate::timeline::Pose,
}

/// Overlay `src` on `dst`, keeping `dst` wherever `src` has the wrong JSON type.
fn merge(dst: &mut Value, src: &Value) {
    match (dst, src) {
        (Value::Object(d), Value::Object(s)) => {
            for (k, v) in s {
                match d.get_mut(k) {
                    Some(slot) => merge(slot, v),
                    None => {
                        d.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        // A setting that is not set by default.
        (d @ Value::Null, s @ Value::Object(_)) => *d = s.clone(),
        (d, s) if std::mem::discriminant(&*d) == std::mem::discriminant(s) => *d = s.clone(),
        _ => {}
    }
}

impl Project {
    /// Defaults for files written before schema 3: features that did not exist
    /// then stay off so the scene looks the way its author left it.
    fn legacy_default() -> Self {
        let mut p = Self::default();
        p.shape.smooth = false;
        p.animation.smooth_iterations = false;
        p.view.stereo_offaxis = false;
        p
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut src: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
        if !src.is_object() {
            return Err("not an IFS Animator project".into());
        }
        let known = ["shape", "material", "transform", "keyframes", "view", "camera"];
        if !known.iter().any(|k| src.get(k).is_some()) {
            return Err("not an IFS Animator project (no scene sections found)".into());
        }
        let version = src.pointer("/project/schema_version").and_then(Value::as_u64).unwrap_or(1) as u32;
        if version > SCHEMA_VERSION {
            return Err(format!("this project was saved by a newer version (schema {version})"));
        }
        // The Qt geometry module could build fractal shapes that are now a
        // base shape plus a structure.
        let legacy_structure = match src.pointer("/shape/type").and_then(Value::as_str).map(str::to_lowercase).as_deref() {
            Some("sierpinski tetrahedron") => Some(("Tetrahedron", StructureKind::Sierpinski, 2)),
            Some("menger") => Some(("Cube", StructureKind::Menger, 1)),
            Some("jerusalem cube") => Some(("Cube", StructureKind::Jerusalem, 1)),
            Some("amazing box") => Some(("Cube", StructureKind::AmazingBox, 1)),
            Some("mirror fold") => Some(("Octahedron", StructureKind::Octa, 2)),
            Some("polyfold") => Some(("Cube", StructureKind::Vicsek, 1)),
            _ => None,
        };
        if let Some((base, _, _)) = legacy_structure {
            src["shape"]["type"] = Value::from(base);
        }
        // Very old files stored the segment length under "frame".
        if let Some(items) = src.pointer_mut("/keyframes/items").and_then(Value::as_array_mut) {
            for item in items.iter_mut().filter_map(Value::as_object_mut) {
                if !item.contains_key("duration")
                    && let Some(frame) = item.get("frame").cloned()
                {
                    item.insert("duration".into(), frame);
                }
                // For a short time these were a single name.
                let steps = item.get_mut("config").and_then(Value::as_object_mut).into_iter().flat_map(|c| c.values_mut());
                for step in steps.flat_map(|s| if s.is_array() { s.as_array_mut().into_iter().flatten().collect() } else { vec![s] }) {
                    for key in ["enters", "leaves"] {
                        if let Some(name) = step.get(key).and_then(Value::as_str) {
                            step[key] = Value::from_iter([("grow", ["Grow", "Shrink"].contains(&name))]);
                        }
                    }
                }
            }
        }
        let base = if version < 3 { Self::legacy_default() } else { Self::default() };
        let mut merged = serde_json::to_value(base).expect("project serialises");
        merge(&mut merged, &src);
        let mut p: Project = serde_json::from_value(merged).map_err(|e| format!("unsupported value: {e}"))?;
        if let Some((_, structure, depth)) = legacy_structure {
            p.shape.structure = structure;
            p.shape.structure_depth = depth;
        }
        // The Qt compositor applied half the window shift to anaglyphs.
        if version < 3 && p.view.mode == ViewMode::Anaglyph {
            p.view.stereo_window *= 0.5;
        }
        p.project = ProjectInfo::default();
        p.sanitize();
        Ok(p)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut p = Self::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        // Imported meshes are stored relative to the project when possible. From
        // here on they are found from any folder.
        let dir = folder_of(path);
        for file in p.models_mut() {
            if !file.is_empty() && Path::new(&*file).is_relative() {
                *file = dir.join(&*file).to_string_lossy().into_owned();
            }
        }
        p.find_song(&dir);
        Ok(p)
    }

    /// A song without a folder, or one that has moved along with the project.
    pub fn find_song(&mut self, dir: &Path) {
        let song = self.view.audio_file.clone();
        // By hand, as Linux does not see the folders in a path from Windows.
        let name = song.rsplit(['/', '\\']).next().unwrap_or("");
        let gone = !Path::new(&song).is_absolute() || !Path::new(&song).is_file();
        if !name.is_empty()
            && gone
            && let Some(found) = [song.as_str(), name].into_iter().map(|n| dir.join(n)).find(|p| p.is_file())
        {
            self.view.audio_file = found.to_string_lossy().into_owned();
        }
    }

    // ---- Objects. Number 0 is the main form, n is `objects[n - 1]`. ----

    pub fn shape_of(&self, object: usize) -> &Shape {
        if object == 0 { &self.shape } else { &self.objects[object - 1].shape }
    }

    pub fn shape_mut(&mut self, object: usize) -> &mut Shape {
        if object == 0 { &mut self.shape } else { &mut self.objects[object - 1].shape }
    }

    pub fn shapes_mut(&mut self) -> impl Iterator<Item = &mut Shape> {
        std::iter::once(&mut self.shape).chain(self.objects.iter_mut().map(|o| &mut o.shape))
    }

    /// The files of imported models, also of those inside a kaleidoscope.
    pub(crate) fn models_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.shapes_mut().flat_map(|s| {
            let inside = s.guest.iter_mut().flat_map(|g| &mut g.order.things).map(|t| &mut t.shape.mesh_path);
            std::iter::once(&mut s.mesh_path).chain(inside)
        })
    }

    pub fn is_visible(&self, object: usize) -> bool {
        if object == 0 { !self.hide_main } else { self.objects[object - 1].visible }
    }

    pub fn parent_of(&self, object: usize) -> Option<usize> {
        object.checked_sub(1).and_then(|i| self.objects[i].parent)
    }

    /// Generations between an object and its oldest ancestor.
    pub fn level_of(&self, object: usize) -> usize {
        std::iter::successors(self.parent_of(object), |p| self.parent_of(*p)).count()
    }

    /// Whether a form itself ever comes apart.
    pub fn scatters(&self, object: usize) -> bool {
        let start = if object == 0 { &self.transform } else { &self.objects[object - 1].transform };
        let burst = self.shape_of(object).dance.scatter.amount > 0.0 && !self.view.audio_file.is_empty();
        burst || start.scatter > 0.0 || self.steps(object).any(|t| t.scatter != 0.0) || self.stays(object).any(|(a, b)| a.iter().chain(&b).any(|p| p.dust.is_some()))
    }

    /// Whether anything fades in or out. Dust does so at its end.
    pub fn fades(&self) -> bool {
        (0..=self.objects.len()).flat_map(|n| self.stays(n)).flat_map(|(a, b)| [a, b]).flatten().any(|p| p.fade || p.dust.is_some())
    }

    /// The form whose settings an object comes apart by: its own, or those of
    /// what it grows on and moves with.
    pub fn scattered_by(&self, object: usize) -> Option<usize> {
        if self.scatters(object) {
            return Some(object);
        }
        let on = self.parent_of(object)?;
        if self.objects[object - 1].takes_moves { self.scattered_by(on) } else { None }
    }

    /// How far an object is along its path at the start, then what every move adds.
    pub fn travels_mut(&mut self, object: usize) -> impl Iterator<Item = &mut f32> {
        let start = if object == 0 { &mut self.transform } else { &mut self.objects[object - 1].transform };
        let steps = self.keyframes.items.iter_mut().filter_map(move |k| if object == 0 { Some(&mut k.config.transform) } else { k.config.objects.get_mut(object - 1) });
        std::iter::once(start).chain(steps).map(|t| &mut t.travel)
    }

    /// The shapes and texts an object goes through, one for every move that
    /// changes them.
    pub fn forms_of(&self, object: usize) -> Vec<Stage> {
        self.forms_before(object, self.keyframes.items.len())
    }

    /// The same up to where a move begins.
    pub fn forms_before(&self, object: usize, index: usize) -> Vec<Stage> {
        let shape = self.shape_of(object);
        let mut all = vec![Stage { kind: shape.kind, says: Words::new(&shape.text.says) }];
        for k in &self.keyframes.items[..index] {
            let step = if object == 0 { Some(&k.config.transform) } else { k.config.objects.get(object - 1) };
            if let Some(t) = step.filter(|t| t.changes_form()) {
                let last = all[all.len() - 1];
                all.push(Stage { kind: t.becomes.unwrap_or(last.kind), says: if t.says.is_empty() { last.says } else { t.says } });
            }
        }
        all
    }

    /// Whether an object shows its text at any time.
    pub fn writes(&self, object: usize) -> bool {
        self.shape_of(object).structure == StructureKind::Writing || self.shape_of(object).fractals.iter().any(|f| f.structure == StructureKind::Writing) || self.forms_of(object).iter().any(|s| s.kind == ShapeKind::Text)
    }

    /// Exchange an object's shape and motion with the main form's, so anything
    /// that edits the main form can edit any object. Call again to undo.
    pub fn swap_with_main(&mut self, object: usize) {
        let Some(i) = object.checked_sub(1) else { return };
        let o = &mut self.objects[i];
        std::mem::swap(&mut self.shape, &mut o.shape);
        std::mem::swap(&mut self.transform, &mut o.transform);
        for k in &mut self.keyframes.items {
            std::mem::swap(&mut k.config.transform, &mut k.config.objects[i]);
        }
    }

    /// Falling pieces and planets with one seed share a clock and a place. After
    /// the main form was edited, pass what it was before to bring the rest along.
    pub fn keep_together(&mut self, before: &Shape) {
        let s = self.shape.clone();
        if s.structure != before.structure || !crate::equations::moves(s.structure) {
            return;
        }
        let size = |s: &Shape| s.size_x.max(s.size_y).max(s.size_z);
        let grown = size(&s) / size(before);
        let clock = |to: &mut Transform, from: &Transform| (to.morph, to.spread) = (from.morph, from.spread);
        for (i, o) in self.objects.iter_mut().enumerate() {
            let r = &mut o.shape;
            if r.structure != before.structure || r.chance.seed != before.chance.seed {
                continue;
            }
            r.chance.seed = s.chance.seed;
            (r.structure_depth, r.fold_mode, r.fold_count) = (s.structure_depth, s.fold_mode, s.fold_count);
            if (grown - 1.0).abs() > 1e-5 {
                [&mut r.size_x, &mut r.size_y, &mut r.size_z].into_iter().for_each(|v| *v *= grown);
            }
            clock(&mut o.transform, &self.transform);
            for k in &mut self.keyframes.items {
                clock(&mut k.config.objects[i], &k.config.transform);
            }
        }
    }

    /// Let the main form join objects that already have its moving structure.
    pub fn join(&mut self) {
        let kind = self.shape.structure;
        let Some(i) = self.objects.iter().position(|o| crate::equations::moves(kind) && o.shape.structure == kind) else { return };
        let r = &self.objects[i].shape;
        let size = r.size_x.max(r.size_y).max(r.size_z);
        let s = &mut self.shape;
        s.chance.seed = r.chance.seed;
        (s.structure_depth, s.fold_mode, s.fold_count, s.size_x, s.size_y, s.size_z) = (r.structure_depth, r.fold_mode, r.fold_count, size, size, size);
        (self.transform.morph, self.transform.spread) = (self.objects[i].transform.morph, self.objects[i].transform.spread);
        for k in &mut self.keyframes.items {
            (k.config.transform.morph, k.config.transform.spread) = (k.config.objects[i].morph, k.config.objects[i].spread);
        }
    }

    /// Freeze the scene at a pose, dropping the animation.
    pub fn hold(&mut self, pose: &crate::timeline::Pose) {
        self.held = (1..=self.objects.len()).map(|n| self.ties_of(n, pose.frame)).collect();
        for n in 0..=self.objects.len() {
            let now = self.forms_of(n);
            let now = now[(pose.of(n).form.round().max(0.0) as usize).min(now.len() - 1)];
            let shape = self.shape_mut(n);
            (shape.kind, shape.text.says) = (now.kind, now.says.text().into());
        }
        for n in 0..=self.objects.len() {
            let (shape, t) = self.as_built(n, pose.of(n));
            *self.shape_mut(n) = shape;
            *self.start_mut(n) = t;
        }
        // From now on this is the first frame.
        let second = pose.frame / self.animation.fps;
        self.shapes_mut().filter_map(|s| s.guest.as_mut()).for_each(|g| g.start -= second);
        self.keyframes = Keyframes::default();
        // Nothing moves any more.
        self.view.audio_file.clear();
        self.shapes_mut().for_each(|s| s.tail = Tail::default());
        self.sanitize();
    }

    /// Add an object and return its number.
    pub fn add_object(&mut self, object: Object) -> usize {
        self.objects.push(object);
        self.sanitize();
        self.objects.len()
    }

    /// Grow a copy of an object on itself. It follows the same animation until
    /// edited, and its copies are cut if the scene would become too heavy.
    pub fn nest(&mut self, on: usize, limit: usize) -> usize {
        let transform = if on == 0 { self.transform } else { self.objects[on - 1].transform };
        let base = if on == 0 { Object::default() } else { self.objects[on - 1].clone() };
        let object = Object {
            parent: Some(on),
            visible: true,
            // It follows the object, whatever that one follows.
            takes_turn: true,
            takes_size: true,
            takes_moves: true,
            position: [0.0; 3],
            size: if base.parent.is_some() { base.size } else { Object::default().size },
            shape: Shape { path: Route::default(), paths: vec![], magnet: Magnet::default(), ..self.shape_of(on).clone() },
            transform: transform.for_level(),
            ..base
        };
        let n = self.add_object(object);
        for k in &mut self.keyframes.items {
            let step = if on == 0 { k.config.transform } else { k.config.objects[on - 1] };
            k.config.objects[n - 1] = step.for_level();
        }
        loop {
            // Count at every pose, as copies may only be added by a later move.
            let most = crate::timeline::states(self).map(|pose| crate::ifs::requested_copies(self, &pose).iter().sum::<usize>());
            if most.max().unwrap_or(0) <= limit {
                return n;
            }
            let mut fewer = false;
            for q in self.keyframes.items.iter_mut().filter_map(|k| k.config.objects[n - 1].pattern.as_mut()).filter(|q| q.iterations > 8.0) {
                (q.iterations, fewer) = ((q.iterations * 0.8).floor(), true);
            }
            let o = &mut self.objects[n - 1];
            if fewer && o.transform.iterations <= 8.0 {
                continue;
            }
            if o.transform.iterations > 8.0 {
                o.transform.iterations = (o.transform.iterations * 0.8).floor();
            } else if o.every < 12 {
                o.every += 1;
            } else {
                return n;
            }
        }
    }

    /// Whether an object takes everything over from the one it grows on.
    pub fn follows(&self, object: usize) -> bool {
        let o = object.checked_sub(1).map(|i| &self.objects[i]);
        o.is_none_or(|o| o.parent.is_none() || (o.takes_turn && o.takes_size && o.takes_moves))
    }

    /// Whether what is drawn depends on more than the pose: on what came before.
    pub fn needs_history(&self) -> bool {
        (0..=self.objects.len()).any(|n| !self.follows(n) || self.waves(n) || self.trails(n, |_| true))
    }

    /// Whether the copies of an object move one after another.
    pub fn waves(&self, object: usize) -> bool {
        let moves = |k: &Keyframe| if object == 0 { k.config.transform != Transform::default() } else { k.config.objects.get(object - 1).is_some_and(|t| *t != Transform::default()) };
        let ever = self.shape_of(object).wave.order != WaveOrder::None || self.steps(object).any(|s| s.wave.is_some_and(|w| w.order != WaveOrder::None));
        ever && self.keyframes.items.iter().any(moves) || self.ripples(object)
    }

    /// Whether the music runs through the copies of an object one by one.
    pub fn ripples(&self, object: usize) -> bool {
        let d = &self.shape_of(object).dance;
        d.ripple > 0.0 && d.is_on() && !self.view.audio_file.is_empty()
    }

    /// Whether anything follows the music.
    pub fn dances(&self) -> bool {
        let m = &self.music;
        !self.view.audio_file.is_empty() && (m.glow.amount != 0.0 || m.zoom.amount != 0.0 || (0..=self.objects.len()).any(|n| self.shape_of(n).dance.is_on()))
    }

    /// Frozen in time by [`Project::hold`]?
    fn is_held(&self, object: usize) -> Option<&Ties> {
        self.held.get(object - 1)
    }

    /// What an object goes by where it does not follow its parent. The parents
    /// slow down for it while it lets go, then stand still, and catch up again
    /// if it takes hold later.
    pub fn ties_of(&self, object: usize, frame: f32) -> Ties {
        self.ties_by(object, frame, &crate::timeline::Clock::default())
    }

    /// The same for one that starts its moves later.
    pub fn ties_by(&self, object: usize, frame: f32, clock: &crate::timeline::Clock) -> Ties {
        use crate::timeline::{pose_between, segment_start};
        if let Some(held) = self.is_held(object) {
            return held.clone();
        }
        let (lets_go, returns) = self.grip_of(object);
        // Not before everything it grows on has come.
        let line = std::iter::successors(Some(object), |n| self.parent_of(*n));
        let arrives = line.filter_map(|n| self.stay_of(n).0).max();
        let first = segment_start(self, lets_go.max(arrives).unwrap_or(0)) as f32;
        let start = pose_between(self, first);
        let mut left = 0.0;
        let mut seen = match lets_go {
            Some(k) => {
                let ((from, long), t) = (clock.window(self, k), clock.progress(self, k, frame));
                if frame <= from {
                    left = 1.0;
                    frame
                } else {
                    from + long * (t - t * t * 0.5)
                }
            }
            None if self.objects[object - 1].transform.grip > 0.5 => {
                left = 1.0;
                frame
            }
            None => first,
        };
        if let Some(m) = returns
            && frame > clock.window(self, m).0
        {
            let t = clock.progress(self, m, frame);
            let t = t * t * (3.0 - 2.0 * t);
            let (from, long) = clock.window(self, m);
            let end = from + long;
            seen = if t < 1.0 { seen + (end - seen) * t } else { frame };
            left = t;
        }
        let mut seen = pose_between(self, seen);
        // A parent that has gone since is still there for this object.
        if left < 1.0 {
            let now = pose_between(self, frame);
            for n in 0..=self.objects.len() {
                let (then, now) = (seen.of_mut(n), now.of(n));
                then.absent = now.absent * left;
                then.passing = if left > 0.5 { now.passing } else { Passing::default() };
            }
        }
        let mut start = start;
        (0..=self.objects.len()).for_each(|n| (start.of_mut(n).absent, start.of_mut(n).passing) = (0.0, Passing::default()));
        Ties { seen, start }
    }

    /// The moves during which an object lets go of its parent and takes hold again.
    pub fn grip_of(&self, object: usize) -> (Option<usize>, Option<usize>) {
        let i = object - 1;
        let step = |k: &Keyframe| k.config.objects.get(i).map_or(0.0, |t| t.grip);
        let items = &self.keyframes.items;
        let lets_go = if self.objects[i].transform.grip > 0.5 { items.iter().position(|k| step(k) < 0.0) } else { None };
        let held = self.objects[i].transform.grip > 0.5 && lets_go.is_none();
        let from = lets_go.map_or(0, |l| l + 1);
        let returns = if held { None } else { items[from..].iter().position(|k| step(k) > 0.0).map(|r| r + from) };
        (lets_go, returns)
    }

    /// Let an object go slowly during one move, or be free from the start, and
    /// take hold again during a later one.
    pub fn set_grip(&mut self, object: usize, lets_go: Option<usize>, returns: Option<usize>) {
        self.sanitize();
        let i = object - 1;
        let returns = returns.filter(|r| lets_go.is_none_or(|l| *r > l));
        self.objects[i].transform.grip = if lets_go.is_some() { 1.0 } else { 0.0 };
        for (n, k) in self.keyframes.items.iter_mut().enumerate() {
            k.config.objects[i].grip = if lets_go == Some(n) { -1.0 } else if returns == Some(n) { 1.0 } else { 0.0 };
        }
    }

    /// The state of an object at the start, and what a move does to it.
    pub fn start_of(&self, object: usize) -> &Transform {
        if object == 0 { &self.transform } else { &self.objects[object - 1].transform }
    }

    pub fn start_mut(&mut self, object: usize) -> &mut Transform {
        if object == 0 { &mut self.transform } else { &mut self.objects[object - 1].transform }
    }

    pub fn step_of(&self, object: usize, index: usize) -> &Transform {
        let c = &self.keyframes.items[index].config;
        if object == 0 { &c.transform } else { c.objects.get(object - 1).unwrap_or(&Transform::STILL) }
    }

    pub fn step_mut(&mut self, object: usize, index: usize) -> &mut Transform {
        let c = &mut self.keyframes.items[index].config;
        if object == 0 { &mut c.transform } else { &mut c.objects[object - 1] }
    }

    /// The entry and the exit that take place in every move.
    pub fn stays(&self, object: usize) -> impl Iterator<Item = (Option<Passage>, Option<Passage>)> {
        let mut absent = self.start_of(object).absent;
        self.steps(object).map(move |t| {
            let now = t.passages(absent);
            absent = t.absent_after(absent);
            now
        })
    }

    /// The same in one move.
    pub fn passages(&self, object: usize, index: usize) -> (Option<Passage>, Option<Passage>) {
        self.stays(object).nth(index).unwrap_or_default()
    }

    /// Whether a move has an entry or an exit that waits, see [`Transform::passages`].
    pub fn waits(&self, object: usize, index: usize) -> (bool, bool) {
        let (t, now) = (self.step_of(object, index), self.passages(object, index));
        (!t.hidden && t.enters.is_some() && now.0.is_none(), !t.hidden && t.leaves.is_some() && now.1.is_none())
    }

    /// Take away what waits in a move.
    pub fn drop_waiting(&mut self, object: usize, index: usize) {
        if self.step_of(object, index).hidden {
            return;
        }
        let (enters, leaves) = self.passages(object, index);
        let t = self.step_mut(object, index);
        (t.enters, t.leaves) = (enters, leaves);
    }

    /// Objects once came and went by a number alone.
    fn settle_stay(&mut self, object: usize) {
        let mut absent = self.start_of(object).absent;
        for i in 0..self.keyframes.items.len() {
            let t = self.step_mut(object, i);
            let (enters, leaves) = t.passages(absent);
            let away = absent > GONE;
            if t.hidden {
                // Nothing comes or goes behind a closed eye.
            } else if enters.is_none() && away && t.absent < -0.999 {
                t.enters = Some(Passage::GROW);
            } else if leaves.is_none() && (!away || enters.is_some()) && t.absent > 0.999 {
                t.leaves = Some(Passage::GROW);
            }
            if t.passages(absent) != (None, None) {
                t.absent = 0.0;
            }
            absent = t.absent_after(absent);
        }
    }

    /// Whether an object itself is there when a move begins, or at the start.
    pub fn there_before(&self, object: usize, index: usize) -> bool {
        self.steps(object).take(index).fold(self.start_of(object).absent, |absent, t| t.absent_after(absent)) <= GONE
    }

    /// Whether the eye of an object is open in a move, or at the start.
    pub fn eye(&self, object: usize, index: Option<usize>) -> bool {
        let step = index.map(|i| self.step_of(object, i));
        !step.is_some_and(|t| t.hidden) && (step.is_some_and(|t| t.enters.is_some() || t.absent < 0.0) || self.there_before(object, index.unwrap_or(0)))
    }

    /// What it grows on that is not there in a move and hides it too.
    pub fn hidden_by(&self, object: usize, index: Option<usize>) -> Option<usize> {
        let on = self.parent_of(object).filter(|_| self.follows(object))?;
        if self.eye(on, index) { self.hidden_by(on, index) } else { Some(on) }
    }

    /// Bring an object into a move, or take it away from there on, until a later
    /// move brings it back. Entries and exits stay, so that it can be undone.
    pub fn set_eye(&mut self, object: usize, index: Option<usize>, open: bool) {
        self.sanitize();
        if self.eye(object, index) == open {
            return;
        }
        if open {
            if let Some(i) = index {
                self.step_mut(object, i).hidden = false;
            }
            match index {
                _ if self.eye(object, index) => {}
                None | Some(0) => {
                    let t = self.start_mut(object);
                    (t.absent, t.absent_before) = (t.absent_before, 0.0);
                }
                Some(i) => self.step_mut(object, i).enters = Some(Passage::CUT),
            }
        } else {
            let plain = self.start_of(object).absent == 0.0;
            match index {
                None => {
                    let t = self.start_mut(object);
                    (t.absent_before, t.absent) = (t.absent, 1.0);
                }
                // What opening it would add again is not worth keeping.
                Some(0) if plain && self.step_of(object, 0).enters.is_none() => self.start_mut(object).absent = 1.0,
                Some(i) if i > 0 && self.passages(object, i).0 == Some(Passage::CUT) => self.step_mut(object, i).enters = None,
                Some(i) => self.step_mut(object, i).hidden = true,
            }
        }
        self.sanitize();
    }

    /// Whether an entry can be chosen: only where it was not there just before.
    /// What is there from the start may come in during the first move instead.
    pub fn can_enter(&self, object: usize, index: usize) -> bool {
        index == 0 && self.eye(object, Some(0)) || !self.there_before(object, index)
    }

    /// The entry of a move as its controls show it. What is there from the start
    /// comes in at once, as much of it as there is.
    pub fn entry_of(&self, object: usize, index: usize) -> Passage {
        let less = Some(self.start_of(object).absent).filter(|a| index == 0 && *a <= GONE).unwrap_or(0.0);
        self.step_of(object, index).enters.unwrap_or(Passage { less, ..Passage::CUT })
    }

    pub fn set_entry(&mut self, object: usize, index: usize, entry: Passage) {
        if !self.can_enter(object, index) {
            return;
        }
        let from_start = index == 0 && entry.is_cut();
        if index == 0 {
            let t = self.start_mut(object);
            (t.absent, t.absent_before) = (if from_start { entry.less } else { 1.0 }, 0.0);
        }
        let t = self.step_mut(object, index);
        (t.enters, t.hidden) = ((!from_start).then_some(entry), false);
        self.sanitize();
    }

    pub fn set_exit(&mut self, object: usize, index: usize, exit: Option<Passage>) {
        self.step_mut(object, index).leaves = exit;
        self.sanitize();
    }

    /// The moves during which an object first comes in and then goes, if any.
    pub fn stay_of(&self, object: usize) -> (Option<usize>, Option<usize>) {
        let arrives = if self.start_of(object).absent > GONE { self.stays(object).position(|s| s.0.is_some()) } else { None };
        let leaves = self.stays(object).position(|s| s.1.is_some());
        (arrives, leaves)
    }

    /// Let an object come in during one move and go during a later one, in the
    /// ways it has or else by its size. Without a move to go in it stays.
    pub fn set_stay(&mut self, object: usize, arrives: Option<usize>, leaves: Option<usize>) {
        self.sanitize();
        let was = self.stay_of(object);
        let entry = was.0.and_then(|i| self.step_of(object, i).enters).unwrap_or(Passage::GROW);
        let exit = was.1.and_then(|i| self.step_of(object, i).leaves).unwrap_or(Passage::GROW);
        // Later comings and goings stay as they are.
        let last = leaves.map_or(usize::MAX, |l| l.max(arrives.unwrap_or(0)).max(was.1.unwrap_or(0)));
        let leaves = leaves.filter(|l| arrives.is_none_or(|a| *l > a));
        let t = self.start_mut(object);
        (t.absent, t.absent_before) = (if arrives.is_some() { 1.0 } else { 0.0 }, 0.0);
        for i in 0..self.keyframes.items.len() {
            let t = self.step_mut(object, i);
            if i <= last {
                (t.absent, t.enters, t.leaves) = (0.0, None, None);
                // Closed eyes after its arrival stay closed.
                t.hidden &= arrives.is_some_and(|a| i > a);
            }
            if arrives == Some(i) {
                t.enters = Some(entry);
            }
            if leaves == Some(i) {
                t.leaves = Some(exit);
            }
        }
    }

    /// Delete a move. Objects that came in during it come in with its neighbour.
    pub fn remove_move(&mut self, index: usize) {
        let grips: Vec<_> = (1..=self.objects.len()).map(|n| self.grip_of(n)).collect();
        let gone: Vec<_> = (0..=self.objects.len()).map(|n| self.passages(n, index)).collect();
        // What was hidden from this move on stays so.
        for n in 0..=self.objects.len() {
            if self.step_of(n, index).hidden && self.there_before(n, index) {
                match index.checked_sub(1) {
                    Some(before) => self.step_mut(n, before).leaves = Some(Passage::CUT),
                    None => self.start_mut(n).absent = 1.0,
                }
            }
        }
        self.keyframes.items.remove(index);
        let last = self.keyframes.items.len().saturating_sub(1);
        for (n, (enters, leaves)) in gone.into_iter().enumerate() {
            if enters.is_some() && leaves.is_none() && !self.keyframes.items.is_empty() {
                let next = self.step_mut(n, index.min(last));
                if next.enters.is_none() {
                    // That one may have made it larger or smaller from there.
                    let less = enters.map_or(0.0, |p| p.less) + if index > last { 0.0 } else { next.absent };
                    next.enters = enters.map(|p| Passage { less: less.max(0.0), ..p });
                    if less > GONE {
                        next.leaves = next.leaves.or(Some(Passage::GROW));
                    }
                }
            }
        }
        let earlier = |m: usize| if m > index { m - 1 } else { m };
        for (n, (lets_go, returns)) in grips.into_iter().enumerate() {
            if lets_go == Some(index) || returns == Some(index) {
                self.set_grip(n + 1, lets_go.map(|l| earlier(l).min(last)), returns.filter(|r| *r != index).map(earlier));
            }
        }
        self.sanitize();
    }

    /// The objects people see: all of them, without a deleted main form.
    pub fn listed(&self) -> std::ops::RangeInclusive<usize> {
        self.no_main as usize..=self.objects.len()
    }

    /// An object and everything growing on it, each directly followed by its own.
    pub fn family(&self, object: usize) -> Vec<usize> {
        let mut all = vec![object];
        for n in 1..=self.objects.len() {
            if self.parent_of(n) == Some(object) {
                all.extend(self.family(n));
            }
        }
        all
    }

    /// All objects in the order of the family tree.
    pub fn tree(&self) -> Vec<usize> {
        (0..=self.objects.len()).filter(|n| self.parent_of(*n).is_none()).flat_map(|n| self.family(n)).collect()
    }

    /// The levels an object grows on itself, outermost first: what grows on it
    /// with the same form, what grows on that, and so on.
    pub fn echoes(&self, object: usize) -> Vec<usize> {
        let form = |n: usize| {
            let s = self.shape_of(n);
            (s.kind, s.structure, s.fold_mode, &s.mesh_path, s.guest.as_ref().map(|g| (&g.order, g.code)))
        };
        let next = |on: usize| (1..=self.objects.len()).find(|n| self.parent_of(*n) == Some(on) && form(*n) == form(on));
        std::iter::successors(next(object), |n| next(*n)).collect()
    }

    /// Put the objects in this order, which starts with the main form, and drop
    /// any that are left out. Returns the new number of each old one.
    fn reorder(&mut self, order: &[usize]) -> Vec<Option<usize>> {
        let mut new_number = vec![None; self.objects.len() + 1];
        for (new, old) in order.iter().enumerate() {
            new_number[*old] = Some(new);
        }
        for k in &mut self.keyframes.items {
            let steps = &mut k.config.objects;
            steps.resize(self.objects.len(), Transform::default());
            *steps = order[1..].iter().map(|n| steps[n - 1]).collect();
        }
        self.objects = order[1..].iter().map(|n| self.objects[n - 1].clone()).collect();
        for o in &mut self.objects {
            o.parent = o.parent.and_then(|p| new_number[p]);
        }
        self.sanitize();
        new_number
    }

    /// Bring every object directly behind the one it grows on.
    pub fn arrange(&mut self) -> Vec<Option<usize>> {
        self.reorder(&self.tree())
    }

    /// Let an object, with all that grows on it, grow on another one or stand
    /// alone. `None` if it would grow on itself.
    pub fn regrow(&mut self, object: usize, on: Option<usize>) -> Option<Vec<Option<usize>>> {
        if object == 0 || on.is_some_and(|p| self.family(object).contains(&p)) {
            return None;
        }
        self.objects[object - 1].parent = on;
        Some(self.arrange())
    }

    /// Whether anything would be left without this object.
    pub fn can_remove(&self, object: usize) -> bool {
        self.family(object).len() < self.listed().count()
    }

    /// Remove an object and everything growing on it. The last one stays.
    pub fn remove_object(&mut self, object: usize) -> Vec<Option<usize>> {
        let gone = if self.can_remove(object) { self.family(object) } else { vec![] };
        if gone.contains(&0) {
            // Its hue reaches the whole scene, so that part of it lives on.
            let only_hue = |t: &Transform| Transform { hue: t.hue, ..Transform::default() };
            (self.hide_main, self.no_main) = (true, true);
            self.shape = Shape::default();
            self.transform = Transform { iterations: 1.0, ..only_hue(&self.transform) };
            for k in &mut self.keyframes.items {
                k.config.transform = only_hue(&k.config.transform);
            }
        }
        let order: Vec<usize> = (0..=self.objects.len()).filter(|n| *n == 0 || !gone.contains(n)).collect();
        let mut new_number = self.reorder(&order);
        if self.no_main {
            new_number[0] = None;
        }
        new_number
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("project serialises")
    }

    /// Write through a temporary file so a crash never truncates a project.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut copy = self.clone();
        let folder = folder_of(path);
        let shorter = |file: &mut String| {
            // A file that is not there may be meant relative to the project.
            if !file.is_empty()
                && let Ok(full) = std::path::absolute(&*file)
                && (Path::new(&*file).is_absolute() || full.exists())
            {
                *file = full.strip_prefix(&folder).unwrap_or(&full).to_string_lossy().into_owned();
            }
        };
        copy.models_mut().for_each(&shorter);
        shorter(&mut copy.view.audio_file);
        crate::store::write(path, copy.to_json().as_bytes())
    }

    /// Clamp everything to ranges the renderer can handle.
    pub fn sanitize(&mut self) {
        fn c(v: &mut f32, lo: f32, hi: f32) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { lo.max(0.0).min(hi) };
        }
        fn effects(tail: Option<&mut Tail>, wave: Option<&mut Wave>, magnet: Option<&mut Magnet>, surface: Option<&mut Surface>) {
            if let Some(t) = tail {
                c(&mut t.seconds, 0.05, 60.0);
                c(&mut t.width, 0.05, 10.0);
                c(&mut t.shine, 0.0, 4.0);
                c(&mut t.light, 0.0, 10.0);
            }
            if let Some(w) = wave {
                c(&mut w.spread, 0.0, 0.95);
                c(&mut w.seconds, 0.0, 60.0);
            }
            if let Some(m) = magnet {
                c(&mut m.strength, -1.0, 1.0);
                c(&mut m.reach, 0.05, 500.0);
            }
            if let Some(s) = surface {
                c(&mut s.clear, 0.0, 1.0);
                c(&mut s.tint, 0.0, 1.0);
                c(&mut s.bend, 1.0, 3.0);
                c(&mut s.rainbow, 0.0, 1.0);
            }
        }
        fn fractal(f: &mut Fractal) {
            f.structure_depth = f.structure_depth.clamp(1, 12);
            f.julia_c.iter_mut().for_each(|v| c(v, -2.0, 2.0));
            let r = &mut f.chance;
            r.shares = r.shares.clamp(1, 24);
            r.share = r.share.clamp(0, r.shares - 1);
            c(&mut r.size, 0.05, 10.0);
            c(&mut r.trail, 1.0, 360.0);
            f.maps.truncate(32);
            for m in &mut f.maps {
                c(&mut m.scale, -2.0, 2.0);
                m.rotation.iter_mut().for_each(|v| c(v, -3600.0, 3600.0));
                m.offset.iter_mut().for_each(|v| c(v, -20.0, 20.0));
            }
        }
        self.objects.truncate(MAX_OBJECTS);
        c(&mut self.music.start, 0.0, 3600.0);
        for step in [&mut self.music.glow, &mut self.music.zoom] {
            c(&mut step.amount, -5.0, 5.0);
            c(&mut step.fade, 0.02, 5.0);
        }
        if self.no_main {
            // Something has to be there.
            self.no_main = !self.objects.is_empty();
            self.hide_main = self.no_main;
        }
        for s in self.shapes_mut() {
            for v in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
                c(v, 0.01, 50.0);
            }
            c(&mut s.vertices, 12.0, 20000.0);
            c(&mut s.faces, 12.0, 20000.0);
            s.fold_count = s.fold_count.clamp(2, 64);
            c(&mut s.warp_radius, 0.05, 500.0);
            let p = &mut s.petal;
            c(&mut p.tip, -1.0, 1.0);
            c(&mut p.widest, 0.15, 0.9);
            c(&mut p.foot, 0.0, 1.0);
            c(&mut p.cup, -1.5, 1.5);
            c(&mut p.curl, -270.0, 270.0);
            c(&mut p.ruffle, 0.0, 1.0);
            c(&mut p.waves, 1.0, 16.0);
            c(&mut p.thickness, 0.002, 0.3);
            c(&mut p.marking_size, 0.0, 1.0);
            let l = &mut s.text;
            if let Some((end, _)) = l.says.char_indices().nth(crate::letters::LONGEST) {
                l.says.truncate(end);
            }
            c(&mut l.thick, 0.01, 5.0);
            c(&mut l.round, 0.0, 1.0);
            c(&mut l.gap, -1.0, 5.0);
            c(&mut l.lines, 0.2, 5.0);
            let mut first = Fractal::of(s);
            for f in std::iter::once(&mut first).chain(&mut s.fractals) {
                fractal(f);
            }
            first.onto(s);
            c(&mut s.shine, 0.0, 4.0);
            if let Some(g) = &mut s.guest {
                c(&mut g.start, -3600.0, 3600.0);
                c(&mut g.speed, 0.0, 20.0);
            }
            effects(Some(&mut s.tail), Some(&mut s.wave), Some(&mut s.magnet), Some(&mut s.surface));
            c(&mut s.dance.ripple, 0.0, 10.0);
            for step in s.dance.steps_mut() {
                c(&mut step.amount, -5.0, 5.0);
                c(&mut step.fade, 0.02, 5.0);
            }
            for r in std::iter::once(&mut s.path).chain(&mut s.paths) {
                c(&mut r.gap, 0.0, 0.5);
                r.points.truncate(200);
                r.points.iter_mut().flatten().for_each(|v| c(v, -500.0, 500.0));
            }
        }
        for (i, o) in self.objects.iter_mut().enumerate() {
            // Object i + 1 may only grow on an earlier one.
            o.parent = o.parent.map(|p| p.min(i));
            o.side_count = o.side_count.clamp(2, 32);
            o.every = o.every.clamp(1, 100);
            c(&mut o.size, 0.005, 20.0);
            c(&mut o.distance, -20.0, 20.0);
            o.turn.iter_mut().for_each(|v| c(v, -3600.0, 3600.0));
            o.position.iter_mut().for_each(|v| c(v, -500.0, 500.0));
        }

        let m = &mut self.material;
        c(&mut m.wire_thickness, 0.01, 2.0);
        c(&mut m.alpha, 1.0, 100.0);
        c(&mut m.gradient_speed, 0.05, 10.0);
        c(&mut m.gradient_cycles, -20.0, 20.0);
        c(&mut m.ambient, 0.0, 2.0);
        c(&mut m.diffuse, 0.0, 4.0);
        c(&mut m.specular, 0.0, 4.0);
        c(&mut m.gloss, 0.0, 1.0);
        c(&mut m.rim, 0.0, 4.0);
        c(&mut m.glow, 0.0, 2.0);
        c(&mut m.surroundings, 0.0, 3.0);
        c(&mut m.shadows.strength, 0.0, 1.0);
        c(&mut m.shadows.softness, 0.0, 1.0);
        c(&mut m.shadows.corners, 0.0, 1.0);
        c(&mut m.ground.height, -500.0, 500.0);
        c(&mut m.ground.size, 0.1, 1000.0);
        m.lights.truncate(4);
        while m.lights.len() < 4 {
            m.lights.push(default_lights()[m.lights.len()]);
        }
        for l in &mut m.lights {
            l.position.iter_mut().for_each(|v| c(v, -500.0, 500.0));
        }

        fn transform(t: &mut Transform, step: bool) {
            // A move can undo whatever another can do.
            let most = if step { Transform::MOST } else { 5.0 };
            for v in [&mut t.scale_x, &mut t.scale_y, &mut t.scale_z] {
                c(v, -most, most);
            }
            for v in [&mut t.rotate_x, &mut t.rotate_y, &mut t.rotate_z, &mut t.twist, &mut t.hue, &mut t.morph, &mut t.raise, &mut t.raise_step, &mut t.turn_x, &mut t.turn_y, &mut t.turn_z] {
                c(v, -36000.0, 36000.0);
            }
            for v in [&mut t.add_x, &mut t.add_y, &mut t.add_z] {
                c(v, -100.0, 100.0);
            }
            c(&mut t.spread, -most.max(10.0), most.max(10.0));
            c(&mut t.warp, -20.0, 20.0);
            let max = MAX_ITERATIONS as f32;
            c(&mut t.iterations, if step { -max } else { 1.0 }, max);
            c(&mut t.absent, if step { -1.0 } else { 0.0 }, 1.0);
            // Only what is gone has something to come back to.
            c(&mut t.absent_before, 0.0, if step || t.absent <= GONE { 0.0 } else { GONE });
            c(&mut t.grip, if step { -1.0 } else { 0.0 }, 1.0);
            c(&mut t.scatter, if step { -1.0 } else { 0.0 }, 1.0);
            if let Some(f) = &mut t.flies {
                c(&mut f.reach, 0.05, 10.0);
                c(&mut f.grain, 0.05, 5.0);
            }
            (t.flew, t.veered) = (None, 0.0);
            t.now = t.now.filter(|n| n.fixed);
            if let Some(p) = &mut t.pattern {
                let mut all = p.onto(&Transform::default());
                transform(&mut all, false);
                *p = Pattern::of(&all, p.rule);
            }
            if let Some(s) = &mut t.symmetry {
                s.fold_count = s.fold_count.clamp(2, 64);
            }
            if let Some(b) = &mut t.bend {
                c(&mut b.strength, -20.0, 20.0);
                c(&mut b.warp_radius, 0.05, 500.0);
            }
            effects(t.tail.as_mut(), t.wave.as_mut(), t.magnet.as_mut(), t.surface.as_mut());
            t.passing = Passing::default();
            for p in [&mut t.enters, &mut t.leaves].into_iter().flatten() {
                c(&mut p.turn, -3600.0, 3600.0);
                c(&mut p.far, 0.0, 20.0);
                c(&mut p.part, 0.01, 1.0);
                // More would mean that it never came.
                c(&mut p.less, 0.0, GONE);
                if let Some(f) = &mut p.dust {
                    c(&mut f.reach, 0.05, 10.0);
                    c(&mut f.grain, 0.05, 5.0);
                }
            }
            c(&mut t.rest, if step { -1.0 } else { 0.0 }, 1.0);
            c(&mut t.travel, -100.0, 100.0);
            t.form = 0.0;
            if !step {
                (t.enters, t.leaves, t.hidden) = (None, None, false);
                (t.tail, t.wave, t.magnet, t.surface, t.path) = (None, None, None, None, None);
                (t.pattern, t.fractal, t.symmetry, t.bend, t.change) = (None, None, None, None, Change::Grow);
                (t.becomes, t.says) = (None, Words::NONE);
            } else if let Some((end, _)) = t.says.text().char_indices().nth(crate::letters::LONGEST) {
                t.says = Words::new(&t.says.text()[..end]);
            }
        }
        transform(&mut self.transform, false);
        self.objects.iter_mut().for_each(|o| transform(&mut o.transform, false));
        for k in &mut self.keyframes.items {
            c(&mut k.duration, 0.05, 600.0);
            transform(&mut k.config.transform, true);
            k.config.objects.resize(self.objects.len(), Transform::default());
            k.config.objects.iter_mut().for_each(|t| transform(t, true));
            let m = &mut k.config.camera_motion;
            for v in [&mut m.zoom_delta, &mut m.pan_x, &mut m.pan_y, &mut m.pan_z, &mut m.fov_delta] {
                c(v, -1000.0, 1000.0);
            }
            c(&mut m.pitch_delta, -3600.0, 3600.0);
            c(&mut m.yaw_turns, -100.0, 100.0);
        }
        if self.keyframes.items.is_empty() {
            let still = KeyframeConfig { objects: vec![Transform::default(); self.objects.len()], ..KeyframeConfig::default() };
            self.keyframes.items.push(Keyframe { config: still, ..Keyframe::default() });
        }
        for n in 0..=self.objects.len() {
            self.settle_stay(n);
            self.tidy_paths(n);
            self.tidy_fractals(n);
        }

        let cam = &mut self.camera;
        for v in [&mut cam.center_x, &mut cam.center_y, &mut cam.center_z] {
            c(v, -500.0, 500.0);
        }
        c(&mut cam.distance, 0.05, 1000.0);
        c(&mut cam.elevation, -3600.0, 3600.0);
        c(&mut cam.azimuth, -36000.0, 36000.0);
        c(&mut cam.fov, 5.0, 150.0);
        c(&mut self.animation.fps, 1.0, 240.0);
        c(&mut self.animation.current_frame, 0.0, 1e6);

        let v = &mut self.view;
        c(&mut v.eye_separation, 0.0, 10.0);
        c(&mut v.stereo_window, -20.0, 20.0);
        c(&mut v.stereo_border_thickness, 0.1, 10.0);
        c(&mut v.stereo_outline_thickness, 0.1, 10.0);
        c(&mut v.fog, 0.0, 1.0);
        c(&mut v.blur.motion, 0.0, 1.0);
        c(&mut v.blur.lens, 0.0, 1.0);
        c(&mut v.blur.focus, 0.05, 20.0);
        v.blur.samples = v.blur.samples.clamp(4, 512);
        c(&mut v.preview_quality, 5.0, 300.0);
        c(&mut v.render_quality, 5.0, 300.0);
        c(&mut v.render_width, 16.0, 8192.0);
        c(&mut v.render_height, 16.0, 8192.0);
    }
}

/// The full name of the folder a file is in.
fn folder_of(path: &Path) -> std::path::PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.into());
    full.parent().unwrap_or(&full).to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planets_and_their_trails_stay_together() {
        let mut p = crate::worlds::planetarium(3, Default::default(), Default::default(), None);
        for n in [0, 2, 4] {
            p.swap_with_main(n);
            let before = p.shape.clone();
            p.shape.chance.seed ^= 5;
            p.shape.structure_depth = 4 + n as i32;
            p.transform.morph += 30.0;
            p.keyframes.items[0].config.transform.morph = 100.0 + n as f32;
            p.keep_together(&before);
            p.swap_with_main(n);
            let first = p.shape.chance.seed;
            assert!(p.objects.iter().all(|o| o.shape.chance.seed == first && o.shape.structure_depth == 4 + n as i32 && o.transform.morph == p.transform.morph));
            assert!(p.keyframes.items[0].config.objects.iter().all(|t| t.morph == 100.0 + n as f32));
        }
        let n = p.add_object(Object { parent: None, ..Object::default() });
        p.swap_with_main(n);
        p.shape.structure = StructureKind::Orbits;
        p.join();
        assert_eq!(p.shape.chance.seed, p.objects[0].shape.chance.seed);
        assert_eq!(p.keyframes.items[0].config.transform.morph, 104.0);
    }

    #[test]
    fn files_are_found_wherever_the_project_goes() {
        let root = std::env::temp_dir().join(format!("ifs-links-{}", std::process::id()));
        for d in ["src/songs", "dest"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let (mesh, song) = (root.join("src").join("model.obj"), root.join("src").join("songs").join("a.wav"));
        std::fs::write(&mesh, "v 0 0 0").unwrap();
        std::fs::write(&song, "").unwrap();
        std::fs::write(root.join("src/in.ifs"), r#"{"shape":{"type":"Imported Mesh","mesh_path":"model.obj"},"view":{"audio_file":"songs/a.wav"}}"#).unwrap();
        // Saved elsewhere, next to its files, and then all moved together.
        for to in ["dest/out.ifs", "src/again.ifs"] {
            Project::load(&root.join("src/in.ifs")).unwrap().save(&root.join(to)).unwrap();
            let p = Project::load(&root.join(to)).unwrap();
            for (found, file) in [(&p.shape.mesh_path, &mesh), (&p.view.audio_file, &song)] {
                assert_eq!(std::fs::canonicalize(found).unwrap(), std::fs::canonicalize(file).unwrap(), "{to}");
            }
        }
        let moved = root.join("moved");
        std::fs::rename(root.join("src"), &moved).unwrap();
        let p = Project::load(&moved.join("again.ifs")).unwrap();
        assert!(Path::new(&p.shape.mesh_path).exists() && Path::new(&p.view.audio_file).exists(), "{} {}", p.shape.mesh_path, p.view.audio_file);
        // Alone with its song, on a computer that may not be a Windows one.
        let mut p = Project::default();
        p.view.audio_file = r"Z:\gone\a.wav".into();
        p.find_song(&moved.join("songs"));
        assert!(Path::new(&p.view.audio_file).exists(), "{}", p.view.audio_file);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn round_trips() {
        let mut p = Project::default();
        p.shape.structure = StructureKind::Custom;
        p.shape.maps = vec![IfsMap::default(); 3];
        p.material.glow = 0.4;
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn opens_qt_projects_without_changing_their_look() {
        // Trimmed copy of what QT/main.py writes at schema 2.
        let json = r#"{
          "project": {"app": "IFS Animator", "schema_version": 2},
          "shape": {"type": "Torus", "fold_mode": "PolyFold", "fold_count": 5, "size_x": 2.0, "vertices": 96, "faces": 144},
          "material": {"hollow": false, "alpha": 100, "color": [212, 175, 55]},
          "transform": {"scale_x": 0.92, "iterations": 18},
          "view": {"mode": "Anaglyph", "stereo_window": 4.0, "audio_file": null},
          "keyframes": {"items": [{"duration": 4.0, "easing": "Ease In Out",
             "config": {"transform": {"rotate_z": 18.0}, "camera": {"distance": 12.0},
                        "camera_motion": {"zoom_delta": -2.0, "yaw_turns": 0.5}}}]}
        }"#;
        let p = Project::from_json(json).unwrap();
        assert_eq!(p.shape.kind, ShapeKind::Torus);
        assert_eq!(p.shape.fold_mode, FoldMode::PolyFold);
        assert_eq!(p.transform.iterations, 18.0);
        assert_eq!(p.transform.scale_y, 0.9);
        assert_eq!(p.keyframes.items[0].easing, Easing::InOut);
        assert_eq!(p.keyframes.items[0].config.transform.scale_x, 1.0);
        assert_eq!(p.keyframes.items[0].config.camera_motion.yaw_turns, 0.5);
        assert!(!p.shape.smooth && !p.view.stereo_offaxis && !p.animation.smooth_iterations);
        assert_eq!(p.view.stereo_window, 2.0);
        assert_eq!(p.project.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn maps_hidden_qt_shapes_and_rejects_strangers() {
        let p = Project::from_json(r#"{"shape": {"type": "Menger"}}"#).unwrap();
        assert_eq!((p.shape.kind, p.shape.structure), (ShapeKind::Cube, StructureKind::Menger));
        assert!(Project::from_json("[1]").is_err());
        assert!(Project::from_json(r#"{"name": "package"}"#).is_err());
        assert!(Project::from_json(r#"{"project": {"schema_version": 99}, "shape": {}}"#).is_err());
    }

    #[test]
    fn comings_and_goings_outlive_other_edits() {
        let own = Passage { turn: 90.0, part: 0.3, easing: Some(Easing::In), dust: Some(Scatter::default()), ..Passage::GROW };
        // A parent, what grows on it, and one that stands alone.
        for n in 0..3 {
            let mut p = Project::default();
            p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
            p.keyframes.items = vec![Keyframe::default(); 5];
            p.sanitize();
            p.set_exit(n, 1, Some(own));
            p.set_entry(n, 3, own);
            let whole = p.clone();
            let eyes = |p: &Project| (0..5).map(|i| p.eye(n, Some(i)) as u32).collect::<Vec<_>>();
            assert_eq!(eyes(&p), [1, 1, 0, 1, 1]);
            // An exit taken away and put back.
            p.set_exit(n, 1, None);
            assert_eq!((eyes(&p), p.waits(n, 3), p.step_of(n, 3).enters), (vec![1; 5], (true, false), Some(own)));
            let kept = Project::from_json(&p.to_json()).unwrap();
            assert_eq!(kept.step_of(n, 3).enters, Some(own));
            p.set_exit(n, 1, Some(own));
            assert_eq!(p, whole);
            // Any two moves changed round and back.
            for i in 0..4 {
                for _ in 0..2 {
                    p.keyframes.items.swap(i, i + 1);
                    p.sanitize();
                }
                assert_eq!(p, whole, "{i}");
            }
            // An eye closed and opened again.
            p.set_eye(n, Some(1), false);
            assert_eq!((eyes(&p), p.waits(n, 1)), (vec![1, 0, 0, 1, 1], (false, false)));
            p.set_eye(n, Some(1), true);
            assert_eq!(p, whole);
            // What only waits can be dropped.
            p.set_exit(n, 1, None);
            p.drop_waiting(n, 3);
            assert_eq!(p.step_of(n, 3).enters, None);
            // Another time to leave keeps the way, and what comes later.
            p = whole;
            p.set_stay(n, None, Some(0));
            assert_eq!((p.step_of(n, 0).leaves, p.step_of(n, 1).leaves, p.step_of(n, 3).enters), (Some(own), None, Some(own)));
        }
    }

    #[test]
    fn an_eye_closed_and_opened_changes_nothing() {
        let own = Passage { turn: 90.0, part: 0.3, ..Passage::GROW };
        let kinds = [(None, None), (Some(Passage::CUT), None), (Some(own), None), (None, Some(own)), (None, Some(Passage::CUT)), (Some(own), Some(own)), (Some(Passage::CUT), Some(own))];
        let mut p = Project::default();
        p.objects = vec![Object::default()];
        p.keyframes.items = vec![Keyframe { duration: 0.1, ..Keyframe::default() }; 4];
        p.sanitize();
        let eyes = |p: &Project| [0, 1, 2, 3].map(|i| p.eye(1, Some(i)));
        // Every mix of comings and goings there is.
        for mix in 0..2 * kinds.len().pow(4) {
            let mut k = mix / 2;
            p.start_mut(1).absent = (mix % 2) as f32;
            for i in 0..4 {
                let t = p.step_mut(1, i);
                (t.enters, t.leaves) = kinds[k % kinds.len()];
                k /= kinds.len();
            }
            for i in 0..4 {
                let (mut q, open) = (p.clone(), p.eye(1, Some(i)));
                q.set_eye(1, Some(i), !open);
                assert_eq!(q.eye(1, Some(i)), !open, "{mix} {i}");
                assert!(open || eyes(&q)[..i] == eyes(&p)[..i]);
                q.set_eye(1, Some(i), open);
                assert_eq!(q, p, "{mix} {i}");
            }
        }
        // Also when other moves change meanwhile, and after saving.
        p.start_mut(1).absent = 0.0;
        for (i, k) in [(None, None), (None, Some(own)), (None, None), (Some(own), None)].into_iter().enumerate() {
            (p.step_mut(1, i).enters, p.step_mut(1, i).leaves) = k;
        }
        let mut q = p.clone();
        q.set_exit(1, 1, None);
        q.set_eye(1, Some(3), false);
        q = Project::from_json(&q.to_json()).unwrap();
        assert_eq!((eyes(&q), q.waits(1, 3)), ([true, true, true, false], (false, false)));
        q.set_eye(1, Some(3), true);
        q.set_exit(1, 1, Some(own));
        assert_eq!(q.keyframes, p.keyframes);
        // Hidden in every picture, and still so when the move is deleted.
        q = p.clone();
        q.set_eye(1, Some(1), false);
        let away = |f: u32| crate::timeline::pose_at(&q, f).of(1).absent;
        let from = [1, 3].map(|i| crate::timeline::segment_start(&q, i));
        assert!(away(from[0] - 1) == 0.0 && (from[0]..from[1]).all(|f| away(f) == 1.0));
        assert_eq!(eyes(&q), [true, false, false, true]);
        q.remove_move(1);
        assert_eq!([0, 1, 2].map(|i| q.eye(1, Some(i))), [true, false, true]);
    }

    #[test]
    fn objects_come_and_go_with_the_moves() {
        use crate::ifs::requested_copies;
        use crate::timeline::{pose_at, state_before};
        // One sphere, a move that makes it a spiral, then a move that grows it on itself.
        let mut p = Project::default();
        p.animation.fps = 10.0;
        p.transform.iterations = 1.0;
        p.keyframes.items = vec![Keyframe::default(); 3];
        p.keyframes.items[0].config.transform = Transform { iterations: 9.0, add_x: 1.0, rotate_z: 20.0, ..Transform::default() };
        let n = p.nest(0, 40_000);
        assert_eq!(p.stay_of(n), (None, None));
        p.set_stay(n, Some(1), None);
        let copies = |p: &Project, i| requested_copies(p, &state_before(p, i))[n];
        assert_eq!([0, 1, 2, 3].map(|i| copies(&p, i)), [0, 0, 600, 600]);
        let half = pose_at(&p, 15).objects[n - 1].absent;
        assert!((half - 0.5).abs() < 1e-4, "{half}");
        // Its copies start tiny and end at full size.
        let size = |p: &Project, frame| {
            let built = crate::ifs::build(p, &pose_at(p, frame), &[1, 1]);
            built.groups.iter().find(|g| g.object == n).filter(|g| g.end > g.start).map_or(0.0, |g| built.list[g.start].rows[0][0].hypot(built.list[g.start].rows[1][0]).hypot(built.list[g.start].rows[2][0]))
        };
        let (none, some, all) = (size(&p, 9), size(&p, 15), size(&p, 25));
        assert!(none == 0.0 && (some / all - 0.5).abs() < 1e-3, "{none} {some} {all}");

        p.set_stay(n, Some(0), Some(2));
        assert_eq!((p.stay_of(n), copies(&p, 1) > 0, copies(&p, 3)), ((Some(0), Some(2)), true, 0));
        // Deleting the move of arrival must not lose the object.
        p.remove_move(0);
        assert_eq!(p.stay_of(n), (Some(0), Some(1)));
        p.remove_move(1);
        assert_eq!(p.stay_of(n), (Some(0), None));
        // Gone and back again, as often as one likes.
        p.keyframes.items = vec![Keyframe::default(); 6];
        p.sanitize();
        p.set_stay(n, None, None);
        let eyes = |p: &Project| (0..p.keyframes.items.len()).map(|i| p.eye(n, Some(i)) as u32).collect::<Vec<_>>();
        p.set_eye(n, Some(2), false);
        assert_eq!((eyes(&p), p.step_of(n, 2).hidden), (vec![1, 1, 0, 0, 0, 0], true));
        p.set_eye(n, Some(4), true);
        assert_eq!((eyes(&p), p.step_of(n, 4).enters), (vec![1, 1, 0, 0, 1, 1], Some(Passage::CUT)));
        // There in every picture of a move with an open eye, and in no other.
        for i in 0..6 {
            for f in [0, 5, 9] {
                let there = pose_at(&p, i * 10 + f).of(n).absent == 0.0;
                assert_eq!(there, eyes(&p)[i as usize] == 1, "move {i} frame {f}");
            }
        }
        // Closed from the first move on, and open again as if nothing had been.
        let whole = p.clone();
        p.set_eye(n, Some(0), false);
        assert_eq!((eyes(&p), p.eye(n, None)), (vec![0, 0, 0, 0, 1, 1], false));
        p.set_eye(n, Some(0), true);
        assert_eq!(p, whole);
        // Coming and going within one move, each in half of it.
        p.set_entry(n, 4, Passage::GROW);
        p.set_exit(n, 4, Some(Passage::GROW));
        let absent = [40, 42, 45, 48].map(|f| (pose_at(&p, f).of(n).absent * 10.0).round());
        assert_eq!((absent, eyes(&p)), ([10.0, 6.0, 0.0, 6.0], vec![1, 1, 0, 0, 1, 0]));
        assert!(!p.can_enter(n, 1) && p.can_enter(n, 0) && p.can_enter(n, 3));
        // A closed parent hides what grows on it, whose own eye stays open.
        p.set_stay(n, None, None);
        p.set_eye(0, Some(3), false);
        assert_eq!((p.eye(n, Some(3)), p.hidden_by(n, Some(3)), p.hidden_by(n, Some(2))), (true, Some(0), None));
        assert_eq!([0, 1].map(|o| requested_copies(&p, &pose_at(&p, 35))[o]), [0, 0]);
        assert!(crate::ifs::build(&p, &pose_at(&p, 35), &[1, 1]).list.is_empty());
        p.set_eye(0, Some(3), true);
        p.keyframes.items.truncate(1);
        // Leaving before arriving makes no sense and is dropped.
        p.set_stay(n, Some(0), Some(0));
        assert_eq!(p.stay_of(n), (Some(0), None));
        // The main form comes and goes like any other.
        p.swap_with_main(n);
        assert_eq!([0, 9].map(|f| requested_copies(&p, &pose_at(&p, f))[0]), [0, 1]);
    }

    #[test]
    fn viewing_habits_carry_over_but_the_scene_keeps_its_look() {
        let mine = View { mode: ViewMode::HalfSbs, eye_separation: 0.8, render_width: 2560.0, background_color: [1, 2, 3], fog: 0.5, audio_file: "mine.mp3".into(), ..View::default() };
        let mut scene = View { background_color: [9, 9, 9], fog: 0.2, audio_file: "scene.mp3".into(), show_floor: false, ..View::default() };
        scene.adopt(&mine);
        assert_eq!((scene.mode, scene.eye_separation, scene.render_width), (ViewMode::HalfSbs, 0.8, 2560.0));
        assert_eq!((scene.background_color, scene.fog, scene.audio_file.as_str(), scene.show_floor), ([9, 9, 9], 0.2, "scene.mp3", false));
        assert_eq!(scene.habits(), mine.habits());
        assert_ne!(mine.habits(), View::default().habits());
    }

    #[test]
    fn a_return_goes_on_to_the_next_move() {
        // Gone in the first move, back by a part in the second, which is deleted.
        let after = |next: Transform, tail: usize| {
            let mut p = Project::default();
            p.keyframes.items = vec![Keyframe::default(); 2 + tail];
            p.sanitize();
            p.step_mut(0, 0).leaves = Some(Passage::CUT);
            p.step_mut(0, 1).enters = Some(Passage { less: 0.4, ..Passage::GROW });
            if tail > 0 {
                *p.step_mut(0, 2) = next;
            }
            p.sanitize();
            let before = (crate::timeline::states(&p).last().unwrap().transform.absent * 100.0).round();
            p.remove_move(1);
            (before, (crate::timeline::states(&p).last().unwrap().transform.absent * 100.0).round())
        };
        let still = Transform::default();
        assert_eq!(after(still, 1), (40.0, 40.0));
        // What the next move does to it counts as before.
        assert_eq!(after(Transform { absent: -0.3, ..still }, 1), (10.0, 10.0));
        assert_eq!(after(Transform { absent: 0.3, ..still }, 2), (70.0, 70.0));
        assert_eq!(after(Transform { absent: 0.8, ..still }, 1), (100.0, 100.0));
        assert_eq!(after(Transform { leaves: Some(Passage::GROW), ..still }, 1), (100.0, 100.0));
        assert_eq!(after(Transform { hidden: true, ..still }, 1), (100.0, 100.0));
        // One that waited for its turn takes over, and after the last move nothing can.
        assert_eq!(after(Transform { enters: Some(Passage::CUT), ..still }, 1), (40.0, 0.0));
        assert_eq!(after(still, 0), (40.0, 100.0));
    }

    #[test]
    fn the_eye_at_the_start_keeps_how_much_was_there() {
        for n in 0..3 {
            for less in [0.0, 0.4, 0.501, 0.8, GONE] {
                let mut p = Project::default();
                p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                p.start_mut(n).absent = less;
                p.sanitize();
                let was = p.clone();
                assert!(p.eye(n, None) && crate::ifs::requested_copies(&p, &crate::timeline::pose_at(&p, 0))[n] > 0, "{n} {less}");
                p.set_eye(n, None, false);
                p = Project::from_json(&p.to_json()).unwrap();
                assert!(!p.eye(n, None) && crate::ifs::requested_copies(&p, &crate::timeline::pose_at(&p, 0))[n] == 0, "{n} {less}");
                p.set_eye(n, None, true);
                assert!(p == was, "{n} {less}");
            }
        }
    }

    /// What is there from the start, however little of it, does not arrive later.
    #[test]
    fn what_returns_was_there_before() {
        for less in [0.0, 0.5, 0.501, 0.8, GONE, 1.0] {
            let mut p = Project::default();
            p.objects = vec![Object::default()];
            p.keyframes.items = vec![Keyframe::default(); 4];
            p.sanitize();
            p.start_mut(1).absent = less;
            p.step_mut(1, 1).leaves = Some(Passage::GROW);
            p.step_mut(1, 3).enters = Some(Passage::GROW);
            assert_eq!(p.stay_of(1).0, (less > GONE).then_some(3), "{less}");
        }
    }

    #[test]
    fn another_entry_keeps_how_much_comes_in() {
        for n in 0..3 {
            for less in [0.0, 0.4, 0.8, GONE] {
                for index in 0..2 {
                    let mut p = Project::default();
                    p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                    p.keyframes.items = vec![Keyframe::default(); 3];
                    p.sanitize();
                    p.start_mut(n).absent = 1.0;
                    p.set_entry(n, index, Passage { less, ..Passage::GROW });
                    // To Just show and on to another one, as the editor does it.
                    for what in [0, 2, 0, 1] {
                        let mut entry = p.entry_of(n, index);
                        entry.set(what, true);
                        p.set_entry(n, index, entry);
                        p = Project::from_json(&p.to_json()).unwrap();
                        assert!(p.entry_of(n, index).does(what) && p.eye(n, Some(index)));
                        let end = crate::timeline::state_before(&p, index + 1).of(n).absent;
                        assert!((end - less).abs() < 1e-6, "{n} {index} {what}: {less} {end}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_new_level_comes_and_goes_with_its_object() {
        use crate::{ifs::requested_copies, timeline::state_before};
        // The main form, one that grows on it and one that stands alone.
        for on in 0..3 {
            // Whether the object has a level before it is hidden, and how deep the new one is.
            let scene = |first: bool, depth: usize, own: Option<Passage>| {
                let mut p = Project::default();
                p.transform.iterations = 3.0;
                p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                p.keyframes.items = vec![Keyframe::default(); 5];
                p.sanitize();
                let hide = |p: &mut Project| {
                    p.step_mut(on, 1).enters = own;
                    p.set_eye(on, Some(1), false);
                    p.set_entry(on, 3, Passage::GROW);
                };
                let grow = |p: &mut Project| (0..depth).fold(on, |n, _| p.nest(n, 10_000));
                let n = if first { let n = grow(&mut p); hide(&mut p); n } else { hide(&mut p); grow(&mut p) };
                p.sanitize();
                let p = Project::from_json(&p.to_json()).unwrap();
                let counts = (0..6).map(|i| requested_copies(&p, &state_before(&p, i))).collect::<Vec<_>>();
                (p, n, counts)
            };
            for (depth, own) in [(1, None), (2, None), (1, Some(Passage::GROW))] {
                let ((mut p, n, late), (_, _, early)) = (scene(false, depth, own), scene(true, depth, own));
                assert_eq!(late, early, "{on} {depth}");
                assert_eq!([0, 1, 2, 3, 4, 5].map(|i| late[i][n] > 0), [true, true, false, false, true, true], "{on} {depth}");
                // Its own eye still counts for itself alone.
                p.set_eye(n, Some(4), false);
                let end = requested_copies(&p, &state_before(&p, 5));
                assert!(end[n] == 0 && end[on] > 0, "{on} {depth}");
            }
        }
    }

    #[test]
    fn objects_nest_swap_and_leave_cleanly() {
        let mut p = crate::presets::starter("Nautilus").unwrap();
        let a = p.nest(0, 40_000);
        let b = p.nest(a, 40_000);
        let alone = p.add_object(Object { parent: None, ..Object::default() });
        let c = p.nest(alone, 40_000);
        assert_eq!([0, a, b, alone, c].map(|n| p.level_of(n)), [0, 1, 2, 0, 1]);
        assert_eq!(p.keyframes.items[0].config.objects[b - 1].rotate_z, 8.0);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);

        let before = p.clone();
        p.objects[1].shape.kind = ShapeKind::Gem;
        p.swap_with_main(b);
        assert_eq!((p.shape.kind, p.objects[1].shape.kind), (ShapeKind::Gem, ShapeKind::Sphere));
        p.shape.kind = ShapeKind::Sphere;
        p.swap_with_main(b);
        assert_eq!(p, before);

        p.remove_object(a);
        assert_eq!(p.objects.len(), 2);
        assert_eq!((p.objects[0].parent, p.objects[1].parent), (None, Some(1)));
        assert!(p.keyframes.items.iter().all(|k| k.config.objects.len() == 2));
        // Reading them back in the order of the tree changes nothing here.
        let same = p.clone();
        p.arrange();
        assert_eq!(p, same);
        // A file that names a later or missing parent is repaired.
        p.objects[0].parent = Some(9);
        p.sanitize();
        assert_eq!(p.objects[0].parent, Some(0));
    }

    /// Object names, parents and motions in list order, by the marks of `marked`.
    fn marks(p: &Project) -> Vec<(f32, Option<f32>, f32)> {
        let mark = |n: usize| if n == 0 { 0.0 } else { p.objects[n - 1].side_count as f32 };
        (1..=p.objects.len()).map(|n| (mark(n), p.parent_of(n).map(mark), p.keyframes.items[1].config.objects[n - 1].add_x)).collect()
    }

    /// Objects added as 2..: on the main form, alone, on 2, on 3, on 2.
    fn marked() -> Project {
        let mut p = Project::default();
        p.keyframes.items = vec![Keyframe::default(); 2];
        for (i, parent) in [Some(0), None, Some(1), Some(2), Some(1)].into_iter().enumerate() {
            let n = p.add_object(Object { parent, side_count: i as i32 + 2, ..Object::default() });
            p.keyframes.items[1].config.objects[n - 1].add_x = i as f32 + 2.0;
        }
        p
    }

    #[test]
    fn grown_objects_sit_behind_their_parent_with_their_motion() {
        let mut p = marked();
        let copies = |p: &Project| {
            let mut c = crate::ifs::requested_copies(p, &crate::timeline::state_before(p, 2));
            c.sort();
            c
        };
        let before = copies(&p);
        assert_eq!(p.arrange(), [0, 1, 4, 2, 5, 3].map(Some));
        assert_eq!(marks(&p), [(2.0, Some(0.0), 2.0), (4.0, Some(2.0), 4.0), (6.0, Some(2.0), 6.0), (3.0, None, 3.0), (5.0, Some(3.0), 5.0)]);
        assert_eq!(copies(&p), before);
        assert_eq!((p.family(1), p.tree()), (vec![1, 2, 3], (0..=5).collect()));
        // A family moves together, but never onto itself.
        assert!(p.regrow(1, Some(3)).is_none() && p.regrow(4, Some(4)).is_none());
        p.regrow(1, Some(5)).unwrap();
        assert_eq!(marks(&p), [(3.0, None, 3.0), (5.0, Some(3.0), 5.0), (2.0, Some(5.0), 2.0), (4.0, Some(2.0), 4.0), (6.0, Some(2.0), 6.0)]);
        // Taking one away takes what grows on it, and nothing else.
        p.remove_object(3);
        assert_eq!(marks(&p), [(3.0, None, 3.0), (5.0, Some(3.0), 5.0)]);
    }

    #[test]
    fn the_main_form_can_go_but_not_the_last_object() {
        let mut p = marked();
        p.transform.hue = 40.0;
        assert_eq!(p.remove_object(0), [None, None, Some(1), None, Some(2), None]);
        assert_eq!(marks(&p), [(3.0, None, 3.0), (5.0, Some(3.0), 5.0)]);
        assert!(p.no_main && !p.is_visible(0) && p.transform.hue == 40.0);
        assert_eq!((p.listed().collect::<Vec<_>>(), p.can_remove(1), p.can_remove(2)), (vec![1, 2], false, true));
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        p.remove_object(1);
        assert_eq!(p.objects.len(), 2);
        // Alone, the main form stays too.
        let mut p = Project::default();
        p.remove_object(0);
        assert_eq!(p, Project::default());
    }

    #[test]
    fn levels_are_counted_along_the_same_form() {
        let mut p = crate::presets::starter("Nautilus").unwrap();
        for level in 0..3 {
            assert_eq!(p.echoes(0).len(), level);
            let deepest = p.echoes(0).last().copied().unwrap_or(0);
            p.nest(deepest, 40_000);
        }
        p.add_object(Object { shape: Shape { kind: ShapeKind::Cone, ..Shape::default() }, ..Object::default() });
        assert_eq!((p.echoes(0), p.echoes(2)), (vec![1, 2, 3], vec![3]));
    }

    #[test]
    fn hostile_numbers_are_clamped() {
        let p = Project::from_json(
            r#"{"shape": {"fold_count": 100000, "size_x": -4}, "transform": {"iterations": 1e9},
                "material": {"lights": []}, "keyframes": {"items": []}}"#,
        )
        .unwrap();
        assert_eq!(p.shape.fold_count, 64);
        assert_eq!(p.transform.iterations, MAX_ITERATIONS as f32);
        assert_eq!(p.material.lights.len(), 4);
        assert_eq!(p.keyframes.items.len(), 1);
        assert!(p.shape.size_x > 0.0);
    }
}
