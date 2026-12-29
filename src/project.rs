//! The project document and its JSON format.
//!
//! The JSON layout is a superset of the one written by the original Qt/Python
//! application (schema versions 1 and 2), so those files open directly. New
//! fields that change how a scene looks default to "off" for old files.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 4;
/// Objects in a scene besides the main one.
pub const MAX_OBJECTS: usize = 11;
pub const MAX_ITERATIONS: i32 = 400;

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
    Custom = "Imported Mesh",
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
    /// Size of the pieces or planets, or width of the trails.
    pub size: f32,
    /// Length of the trails in degrees of morph.
    pub trail: f32,
    /// Trails that thin out behind, instead of being drawn from the start.
    pub fades: bool,
}
impl Default for Chance {
    fn default() -> Self {
        Self { seed: 1, share: 0, shares: 1, part: OrbitPart::Planets, size: 1.0, trail: 60.0, fades: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    #[serde(rename = "type")]
    pub kind: ShapeKind,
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
    pub chance: Chance,
    /// Light of its own, for suns and lamps.
    pub shine: f32,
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
            chance: Chance::default(),
            shine: 0.0,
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
    /// A move changes it by -1 to grow the object in and by 1 to take it away.
    pub absent: f32,
    /// Degrees each copy is lifted out of the flat plane about the centre, from
    /// 0 lying flat to 90 upright. With a PolyFold this opens and closes a flower.
    pub raise: f32,
    /// Extra lift from one copy to the next. No copy goes past upright.
    pub raise_step: f32,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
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
            raise: 0.0,
            raise_step: 0.0,
        }
    }
}
impl Transform {
    pub fn base_default() -> Self {
        Self { scale_x: 0.9, scale_y: 0.9, scale_z: 0.9, rotate_z: 1.0, iterations: 12.0, ..Self::default() }
    }

    /// The state reached after applying `step` on top of `self`.
    pub fn then(&self, step: &Transform) -> Transform {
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
            absent: (self.absent + step.absent).clamp(0.0, 1.0),
            raise: self.raise + step.raise,
            raise_step: self.raise_step + step.raise_step,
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
            raise: l(self.raise, o.raise),
            raise_step: l(self.raise_step, o.raise_step),
        }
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
    /// Where an object without a parent stands.
    pub position: [f32; 3],
    pub own_colors: bool,
    pub colors: [Rgb; 3],
    pub shape: Shape,
    pub transform: Transform,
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
            position: [0.0; 3],
            own_colors: false,
            colors: [[54, 166, 255], [255, 191, 0], [255, 92, 138]],
            shape: Shape::default(),
            transform: Transform { iterations: 1.0, ..Transform::default() },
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
    pub objects: Vec<Object>,
    pub animation: Animation,
    pub camera: Camera,
    pub view: View,
    pub keyframes: Keyframes,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            project: ProjectInfo::default(),
            shape: Shape::default(),
            material: Material::default(),
            transform: Transform::base_default(),
            hide_main: false,
            objects: vec![],
            animation: Animation::default(),
            camera: Camera::default(),
            view: View::default(),
            keyframes: Keyframes::default(),
        }
    }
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
        // Imported meshes are stored relative to the project when possible.
        for s in p.shapes_mut() {
            if !s.mesh_path.is_empty()
                && Path::new(&s.mesh_path).is_relative()
                && let Some(dir) = path.parent()
            {
                s.mesh_path = dir.join(&s.mesh_path).to_string_lossy().into_owned();
            }
        }
        Ok(p)
    }

    // ---- Objects. Number 0 is the main form, n is `objects[n - 1]`. ----

    pub fn shape_of(&self, object: usize) -> &Shape {
        if object == 0 { &self.shape } else { &self.objects[object - 1].shape }
    }

    pub fn shapes_mut(&mut self) -> impl Iterator<Item = &mut Shape> {
        std::iter::once(&mut self.shape).chain(self.objects.iter_mut().map(|o| &mut o.shape))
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
        self.transform = pose.transform;
        for (o, t) in self.objects.iter_mut().zip(&pose.objects) {
            o.transform = *t;
        }
        self.keyframes = Keyframes::default();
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
            position: [0.0; 3],
            size: if base.parent.is_some() { base.size } else { Object::default().size },
            shape: self.shape_of(on).clone(),
            transform: Transform { hue: 0.0, absent: 0.0, ..transform },
            ..base
        };
        let n = self.add_object(object);
        for k in &mut self.keyframes.items {
            let step = if on == 0 { k.config.transform } else { k.config.objects[on - 1] };
            k.config.objects[n - 1] = Transform { hue: 0.0, absent: 0.0, ..step };
        }
        loop {
            // Count at every pose, as copies may only be added by a later move.
            let most = (0..=self.keyframes.items.len()).map(|i| {
                let pose = crate::timeline::state_before(self, i);
                crate::ifs::requested_copies(self, &pose).iter().sum::<usize>()
            });
            if most.max().unwrap_or(0) <= limit {
                return n;
            }
            let o = &mut self.objects[n - 1];
            if o.transform.iterations > 8.0 {
                o.transform.iterations = (o.transform.iterations * 0.8).floor();
            } else if o.every < 12 {
                o.every += 1;
            } else {
                return n;
            }
        }
    }

    /// The moves during which an object grows in and shrinks away, if any.
    pub fn stay_of(&self, object: usize) -> (Option<usize>, Option<usize>) {
        let i = object - 1;
        let step = |k: &Keyframe| k.config.objects.get(i).map_or(0.0, |t| t.absent);
        let items = &self.keyframes.items;
        let arrives = if self.objects[i].transform.absent > 0.5 { items.iter().position(|k| step(k) < 0.0) } else { None };
        let from = arrives.map_or(0, |a| a + 1);
        let leaves = items[from..].iter().position(|k| step(k) > 0.0).map(|l| l + from);
        (arrives, leaves)
    }

    /// Let an object grow in during one move and shrink away during a later one.
    pub fn set_stay(&mut self, object: usize, arrives: Option<usize>, leaves: Option<usize>) {
        self.sanitize();
        let i = object - 1;
        let leaves = leaves.filter(|l| arrives.is_none_or(|a| *l > a));
        self.objects[i].transform.absent = if arrives.is_some() { 1.0 } else { 0.0 };
        for (n, k) in self.keyframes.items.iter_mut().enumerate() {
            k.config.objects[i].absent = if arrives == Some(n) { -1.0 } else if leaves == Some(n) { 1.0 } else { 0.0 };
        }
    }

    /// Delete a move. Objects that arrived during it arrive in its neighbour.
    pub fn remove_move(&mut self, index: usize) {
        let stays: Vec<_> = (1..=self.objects.len()).map(|n| self.stay_of(n)).collect();
        self.keyframes.items.remove(index);
        let last = self.keyframes.items.len().saturating_sub(1);
        let earlier = |m: usize| if m > index { m - 1 } else { m };
        for (n, (arrives, leaves)) in stays.into_iter().enumerate() {
            if arrives == Some(index) || leaves == Some(index) {
                self.set_stay(n + 1, arrives.map(|a| earlier(a).min(last)), leaves.filter(|l| *l != index).map(earlier));
            }
        }
    }

    /// Remove an object and everything growing on it.
    pub fn remove_object(&mut self, object: usize) {
        if object == 0 {
            return;
        }
        let mut new_number = vec![Some(0)];
        for n in 1..=self.objects.len() {
            let keep = n != object && self.parent_of(n).is_none_or(|p| new_number[p].is_some());
            new_number.push(keep.then(|| new_number.iter().flatten().count()));
        }
        let mut n = 0;
        let mut kept = || {
            n += 1;
            new_number[n].is_some()
        };
        self.objects.retain(|_| kept());
        for o in &mut self.objects {
            o.parent = o.parent.and_then(|p| new_number[p]);
        }
        for k in &mut self.keyframes.items {
            let mut n = 0;
            k.config.objects.retain(|_| {
                n += 1;
                new_number[n].is_some()
            });
        }
        self.sanitize();
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("project serialises")
    }

    /// Write through a temporary file so a crash never truncates a project.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut copy = self.clone();
        for s in copy.shapes_mut() {
            if let Some(dir) = path.parent()
                && let Ok(rel) = Path::new(&s.mesh_path).strip_prefix(dir)
            {
                s.mesh_path = rel.to_string_lossy().into_owned();
            }
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, copy.to_json())
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Clamp everything to ranges the renderer can handle.
    pub fn sanitize(&mut self) {
        fn c(v: &mut f32, lo: f32, hi: f32) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { lo.max(0.0).min(hi) };
        }
        self.objects.truncate(MAX_OBJECTS);
        for s in self.shapes_mut() {
            for v in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
                c(v, 0.01, 50.0);
            }
            c(&mut s.vertices, 12.0, 20000.0);
            c(&mut s.faces, 12.0, 20000.0);
            s.fold_count = s.fold_count.clamp(2, 64);
            s.structure_depth = s.structure_depth.clamp(1, 12);
            s.julia_c.iter_mut().for_each(|v| c(v, -2.0, 2.0));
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
            let r = &mut s.chance;
            r.shares = r.shares.clamp(1, 24);
            r.share = r.share.clamp(0, r.shares - 1);
            c(&mut r.size, 0.05, 10.0);
            c(&mut r.trail, 1.0, 360.0);
            c(&mut s.shine, 0.0, 4.0);
            s.maps.truncate(32);
            for m in &mut s.maps {
                c(&mut m.scale, -2.0, 2.0);
                m.rotation.iter_mut().for_each(|v| c(v, -3600.0, 3600.0));
                m.offset.iter_mut().for_each(|v| c(v, -20.0, 20.0));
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
        m.lights.truncate(4);
        while m.lights.len() < 4 {
            m.lights.push(default_lights()[m.lights.len()]);
        }
        for l in &mut m.lights {
            l.position.iter_mut().for_each(|v| c(v, -500.0, 500.0));
        }

        fn transform(t: &mut Transform, step: bool) {
            for v in [&mut t.scale_x, &mut t.scale_y, &mut t.scale_z] {
                c(v, -5.0, 5.0);
            }
            for v in [&mut t.rotate_x, &mut t.rotate_y, &mut t.rotate_z, &mut t.twist, &mut t.hue, &mut t.morph, &mut t.raise, &mut t.raise_step] {
                c(v, -36000.0, 36000.0);
            }
            for v in [&mut t.add_x, &mut t.add_y, &mut t.add_z] {
                c(v, -100.0, 100.0);
            }
            c(&mut t.spread, -10.0, 10.0);
            c(&mut t.warp, -20.0, 20.0);
            let max = MAX_ITERATIONS as f32;
            c(&mut t.iterations, if step { -max } else { 1.0 }, max);
            c(&mut t.absent, if step { -1.0 } else { 0.0 }, 1.0);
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
        c(&mut v.preview_quality, 5.0, 300.0);
        c(&mut v.render_quality, 5.0, 300.0);
        c(&mut v.render_width, 16.0, 8192.0);
        c(&mut v.render_height, 16.0, 8192.0);
    }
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
        // Leaving before arriving makes no sense and is dropped.
        p.set_stay(n, Some(0), Some(0));
        assert_eq!(p.stay_of(n), (Some(0), None));
        // Editing the object in the main form's place shows it whole.
        p.swap_with_main(n);
        assert_eq!(requested_copies(&p, &pose_at(&p, 0))[0], 1);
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
        // A file that names a later or missing parent is repaired.
        p.objects[0].parent = Some(9);
        p.sanitize();
        assert_eq!(p.objects[0].parent, Some(0));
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
