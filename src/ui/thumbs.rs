//! Live thumbnails: small scenes drawn by the real renderer and cached until
//! whatever they depict changes.

use crate::project::*;
use crate::render::{Gpu, Options, Renderer};
use crate::timeline::Pose;
use eframe::{egui, egui_wgpu, wgpu};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

pub const WIDTH: u32 = 176;
pub const HEIGHT: u32 = 128;
const PER_FRAME: u32 = 4;

struct Entry {
    id: egui::TextureId,
    texture: wgpu::Texture,
    signature: u64,
    spinning: bool,
    outdated: bool,
}

pub struct Thumbs {
    renderer: Renderer,
    entries: HashMap<String, Entry>,
    budget: u32,
    /// The scene of the picture under the mouse.
    subject: Option<(String, u64, Project, Pose)>,
    /// While a control is being dragged, thumbnails wait.
    pub frozen: bool,
}

pub fn signature(value: &impl serde::Serialize) -> u64 {
    let mut h = DefaultHasher::new();
    serde_json::to_string(value).unwrap_or_default().hash(&mut h);
    h.finish()
}

/// Reduce a scene to something quick to draw and fit it in the picture.
pub fn miniature(mut p: Project) -> Project {
    let maps = crate::ifs::structure_maps(p.shape.structure, &p.shape.maps).len();
    p.shape.structure_depth = p.shape.structure_depth.min(match maps {
        0..=3 => 6,
        4..=6 => 4,
        _ => 2,
    });
    p.shapes_mut().for_each(|s| (s.faces, s.tail) = (s.faces.min(80.0), Tail::default()));
    p.shape.vertices = p.shape.vertices.min(96.0);
    p.transform.iterations = p.transform.iterations.min(80.0);
    p.sanitize();
    // Glowing and very clear looks would vanish on a pale picture.
    let m = &p.material;
    let backdrop = if m.additive || m.glow > 0.0 || m.alpha < 50.0 { &super::style::DARK } else { super::style::look() };
    p.view = View {
        show_floor: false,
        background_color: backdrop.picture,
        render_width: WIDTH as f32,
        render_height: HEIGHT as f32,
        ..View::default()
    };
    // Words are read from the front.
    let (elevation, azimuth) = if p.writes(0) { (10.0, -72.0) } else { (26.0, 38.0) };
    p.camera = crate::presets::frame(&p, &Camera { elevation, azimuth, fov: 30.0, ..Camera::default() });
    p
}

/// Brighter studio lighting so plain solids read clearly at small sizes.
pub fn studio(p: &mut Project) {
    let color = [104, 172, 250];
    p.material = Material { hollow: false, alpha: 100.0, color, ambient: 0.32, diffuse: 3.2, specular: 0.5, ..Material::default() };
    p.material.lights[0].position = [9.0, 2.0, 6.0];
    p.material.lights[1].position = [2.0, 9.0, 3.0];
    p.material.lights[2].enabled = false;
    if p.writes(0) {
        // In front of the words.
        p.material.lights[0].position = [-3.0, -9.0, 7.0];
        p.material.lights[1].position = [8.0, -6.0, 3.0];
    }
}

impl Thumbs {
    pub fn new(gpu: Arc<Gpu>) -> Self {
        let mut renderer = Renderer::new(gpu);
        renderer.hurried = true;
        Self { renderer, entries: HashMap::new(), budget: PER_FRAME, frozen: false, subject: None }
    }

    pub fn begin_frame(&mut self, frozen: bool) {
        self.budget = PER_FRAME;
        self.frozen = frozen;
    }

    /// Redraw the pictures whose key starts like this even while frozen.
    pub fn outdate(&mut self, start: &str) {
        self.entries.iter_mut().filter(|e| e.0.starts_with(start)).for_each(|e| e.1.outdated = true);
    }

    /// Texture for `key`, redrawn when `signature` changes or while hovered.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        state: &egui_wgpu::RenderState,
        key: &str,
        signature: u64,
        hovered: bool,
        make: impl FnOnce() -> (Project, Pose),
    ) -> Option<egui::TextureId> {
        if crate::graphics::leaves_out("thumbs") {
            return None;
        }
        let current = self.entries.get(key);
        let stale = current.is_none_or(|e| e.outdated || (e.signature != signature && !self.frozen) || e.spinning != hovered);
        if (stale || hovered) && self.budget == 0 {
            ctx.request_repaint();
        } else if stale || hovered {
            self.budget -= 1;
            // The hovered picture turns, so its scene is kept rather than remade.
            let same = |s: &(String, u64, Project, Pose)| s.0 == key && s.1 == signature;
            let subject = self.subject.take().filter(same).unwrap_or_else(|| {
                let (p, pose) = make();
                (key.to_owned(), signature, p, pose)
            });
            let (p, mut pose) = (&subject.2, subject.3.clone());
            if hovered {
                pose.camera.azimuth += (ctx.input(|i| i.time) * 70.0 % 360.0) as f32;
                ctx.request_repaint();
            }
            let o = Options { width: WIDTH, height: HEIGHT, quality: 100.0, supersample: true, transparent: false, draft: true };
            if let Ok(stats) = self.renderer.render(p, &pose, &o) {
                self.store(state, key, signature, hovered);
                if stats.preparing && let Some(e) = self.entries.get_mut(key) {
                    e.outdated = true;
                    ctx.request_repaint_after(std::time::Duration::from_millis(300));
                }
            }
            if hovered {
                self.subject = Some(subject);
            }
        }
        self.entries.get(key).map(|e| e.id)
    }

    fn store(&mut self, state: &egui_wgpu::RenderState, key: &str, signature: u64, spinning: bool) {
        let device = &self.renderer.gpu.device;
        let entry = self.entries.entry(key.to_owned()).or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("thumbnail"),
                size: wgpu::Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let id = state.renderer.write().register_native_texture(device, &view, wgpu::FilterMode::Linear);
            Entry { id, texture, signature, spinning, outdated: false }
        });
        (entry.signature, entry.spinning, entry.outdated) = (signature, spinning, false);
        if let Some(out) = self.renderer.output() {
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_texture(out.as_image_copy(), entry.texture.as_image_copy(), entry.texture.size());
            self.renderer.gpu.queue.submit([enc.finish()]);
        }
    }
}
