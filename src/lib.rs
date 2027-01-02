//! IFS Animator core: project model, geometry, GPU renderer and exporters.
//! The desktop app (`ifs-animator`) and the command line renderer (`ifs-render`)
//! are both thin layers over this crate.

mod bvh;
mod glow;
pub mod effects;
pub mod equations;
pub mod export;
mod figures;
pub mod guest;
pub mod flower;
pub mod morph;
pub mod motion;
pub mod graphics;
pub mod ifs;
pub mod kept;
pub mod letters;
pub mod magnet;
pub mod mesh;
pub mod mesh_export;
pub mod music;
pub mod path;
pub mod presets;
pub mod project;
pub mod recipe;
pub mod render;
mod scatter;
mod tails;
pub mod store;
pub mod timeline;
#[cfg(feature = "editor")]
pub mod ui;
pub mod scenery;
pub mod worlds;
