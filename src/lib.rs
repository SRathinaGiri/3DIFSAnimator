//! IFS Animator core: project model, geometry, GPU renderer and exporters.
//! The desktop app (`ifs-animator`) and the command line renderer (`ifs-render`)
//! are both thin layers over this crate.

pub mod equations;
pub mod export;
mod figures;
pub mod flower;
pub mod motion;
pub mod ifs;
pub mod mesh;
pub mod mesh_export;
pub mod presets;
pub mod project;
pub mod recipe;
pub mod render;
pub mod timeline;
pub mod ui;
pub mod worlds;
