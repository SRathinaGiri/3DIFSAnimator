//! GPU renderer shared by the live preview, thumbnails and every exporter.

use crate::ifs::{self, Instance, Instances};
use crate::mesh::{self, Mesh};
use crate::project::*;
use crate::timeline::Pose;
use eframe::wgpu;
use glam::{Mat4, Vec3, Vec4, vec3, vec4};
use rayon::prelude::*;
use std::sync::Arc;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const NEAR: f32 = 0.01;
const BLOOM_LEVELS: usize = 6;
/// Above this, translucent faces are drawn unsorted instead of back to front.
/// Above this many triangles each copy is drawn with fewer facets. With so many
/// copies each one is small, so the difference is hard to see.
const COMFORTABLE_TRIANGLES: usize = 4_000_000;
/// Each level halves the facets around a curved shape.
const DETAIL_LEVELS: usize = 5;
const MAX_SORTED_TRIANGLES: usize = 1_500_000;
/// Largest multisampled target, to keep exports within ordinary GPU memory.
const MAX_SCENE_PIXELS: u64 = 40_000_000;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SceneUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    forward: [f32; 4],
    raster: [f32; 4],
    surface: [f32; 4],
    extra: [f32; 4],
    wire: [f32; 4],
    lights: [[[f32; 4]; 2]; 4],
}

type Params = [[f32; 4]; 8];

#[derive(Clone, Copy, PartialEq)]
enum Blend {
    Opaque,
    Alpha,
    Add,
}

/// Device handles and immutable pipelines, shared between renderers.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    scene_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    solid: [wgpu::RenderPipeline; 3],
    sorted: wgpu::RenderPipeline,
    edge: [wgpu::RenderPipeline; 3],
    floor: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    stereo: wgpu::RenderPipeline,
    blank: wgpu::TextureView,
}

/// Limits to request so that large exports are possible.
pub fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let have = adapter.limits();
    wgpu::DeviceDescriptor {
        label: Some("ifs-animator"),
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: have.max_texture_dimension_2d.min(16384),
            max_buffer_size: have.max_buffer_size.min(1 << 30),
            ..wgpu::Limits::default()
        },
        // The default reserves hundreds of megabytes up front.
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

impl Gpu {
    /// A device without a window, for the command line and tests.
    pub fn headless() -> Result<Arc<Self>, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| format!("no usable graphics adapter: {e}"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&device_descriptor(&adapter))).map_err(|e| e.to_string())?;
        Ok(Self::new(device, queue))
    }

    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Arc<Self> {
        use wgpu::*;
        let buffer = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let storage = BufferBindingType::Storage { read_only: true };
        let scene_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[buffer(0, BufferBindingType::Uniform), buffer(1, storage), buffer(2, storage), buffer(3, storage), buffer(4, storage)],
        });
        let texture = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let post_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                texture(0),
                texture(1),
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                buffer(3, BufferBindingType::Uniform),
            ],
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });

        let scene_shader =
            device.create_shader_module(ShaderModuleDescriptor { label: Some("scene"), source: ShaderSource::Wgsl(include_str!("scene.wgsl").into()) });
        let post_shader =
            device.create_shader_module(ShaderModuleDescriptor { label: Some("post"), source: ShaderSource::Wgsl(include_str!("post.wgsl").into()) });
        let layout = |l| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(l)], immediate_size: 0 })
        };
        let (scene_pl, post_pl) = (layout(&scene_layout), layout(&post_layout));

        let draw = |vs: &str, fs: &str, blend: Blend| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&scene_pl),
                vertex: VertexState { module: &scene_shader, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(blend == Blend::Opaque),
                    depth_compare: Some(CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(FragmentState {
                    module: &scene_shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: HDR,
                        blend: match blend {
                            Blend::Opaque => None,
                            Blend::Alpha => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            Blend::Add => {
                                let add = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
                                Some(BlendState { color: add, alpha: BlendComponent::OVER })
                            }
                        },
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let screen = |fs: &str, format| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&post_pl),
                vertex: VertexState { module: &post_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &post_shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: (fs == "fs_up").then_some(BlendState {
                            color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                            alpha: BlendComponent::OVER,
                        }),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let all = [Blend::Opaque, Blend::Alpha, Blend::Add];
        let solid = all.map(|b| draw("vs_solid", "fs_solid", b));
        let sorted = draw("vs_sorted", "fs_solid", Blend::Alpha);
        let edge = all.map(|b| draw("vs_edge", "fs_edge", b));
        let floor = draw("vs_floor", "fs_floor", Blend::Alpha);
        let (down, up) = (screen("fs_down", HDR), screen("fs_up", HDR));
        let (finish, stereo) = (screen("fs_finish", OUT), screen("fs_stereo", OUT));
        let blank = target(&device, 1, 1, HDR, 1).create_view(&Default::default());
        Arc::new(Self { device, queue, scene_layout, post_layout, sampler, solid, sorted, edge, floor, down, up, finish, stereo, blank })
    }
}

fn target(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat, samples: u32) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: if samples > 1 || format == DEPTH { U::RENDER_ATTACHMENT } else { U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC },
        view_formats: &[],
    })
}

/// A buffer that grows as needed and otherwise keeps its allocation.
struct GrowBuffer {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
}

impl GrowBuffer {
    fn new(device: &wgpu::Device, usage: wgpu::BufferUsages) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        Self { buffer: Self::alloc(device, usage, 1024), usage }
    }
    fn alloc(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    }
    fn write(&mut self, gpu: &Gpu, data: &[u8]) {
        if data.len() as u64 > self.buffer.size() {
            let limit = gpu.device.limits().max_storage_buffer_binding_size;
            let size = (data.len() as u64 * 5 / 4).next_multiple_of(256);
            self.buffer = Self::alloc(&gpu.device, self.usage, size.min(limit).max(data.len() as u64));
        }
        gpu.queue.write_buffer(&self.buffer, 0, data);
    }
}

struct Targets {
    eye: (u32, u32),
    scale: u32,
    out: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolve: wgpu::TextureView,
    bloom: Vec<wgpu::TextureView>,
    eyes: [wgpu::Texture; 2],
    stereo: Option<wgpu::Texture>,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Size of one eye's image in pixels.
    pub width: u32,
    pub height: u32,
    /// Mesh detail in percent.
    pub quality: f32,
    pub supersample: bool,
    pub transparent: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub instances: usize,
    pub triangles: usize,
    /// Depth or iterations were reduced to stay within budget.
    pub limited: bool,
    /// The imported mesh could not be loaded; a cube is shown instead.
    pub mesh_error: Option<String>,
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Straight (not premultiplied) RGBA.
    pub rgba: Vec<u8>,
}

/// Camera frame. Elevation may pass the poles without flipping the picture.
#[derive(Clone, Copy, Debug)]
pub struct CameraFrame {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Tangent of half the vertical field of view.
    pub tan_half: f32,
}

impl CameraFrame {
    pub fn new(c: &Camera) -> Self {
        let (se, ce) = c.elevation.to_radians().sin_cos();
        let (sa, ca) = c.azimuth.to_radians().sin_cos();
        let back = vec3(ce * ca, ce * sa, se);
        let right = vec3(-sa, ca, 0.0);
        Self {
            eye: vec3(c.center_x, c.center_y, c.center_z) + back * c.distance,
            forward: -back,
            right,
            up: right.cross(-back),
            tan_half: (c.fov.to_radians() * 0.5).tan(),
        }
    }

    pub fn offset(mut self, along_right: f32) -> Self {
        self.eye += self.right * along_right;
        self
    }

    /// Infinite reverse-Z projection. `shift` moves the picture in NDC x.
    pub fn view_proj(&self, aspect: f32, shift: f32) -> Mat4 {
        let f = 1.0 / self.tan_half;
        let row = |axis: Vec3, s: f32| (axis * s).extend(-axis.dot(self.eye) * s);
        let w = row(self.forward, 1.0);
        Mat4::from_cols(row(self.right, f / aspect) + w * shift, row(self.up, f), vec4(0.0, 0.0, 0.0, NEAR), w).transpose()
    }

    /// Position in an image of the given size, with depth, if in front of the camera.
    pub fn project(&self, p: Vec3, width: f32, height: f32) -> Option<(f32, f32, f32)> {
        let d = p - self.eye;
        let z = d.dot(self.forward);
        let focal = height * 0.5 / self.tan_half;
        (z > NEAR).then(|| (width * 0.5 + d.dot(self.right) * focal / z, height * 0.5 - d.dot(self.up) * focal / z, z))
    }
}

/// Window shift in percent that puts the camera target on the screen plane.
pub fn auto_convergence(p: &Project, c: &Camera) -> f32 {
    let focal = p.view.render_height * 0.5 / (c.fov.to_radians() * 0.5).tan();
    let shift = focal * p.view.eye_separation * 0.5 / c.distance;
    (shift / p.view.render_width * 200.0).clamp(-20.0, 20.0)
}

/// How two eye images are arranged into the final picture.
struct Layout {
    out: (u32, u32),
    params: Params,
}

fn stereo_layout(v: &View, w: u32, h: u32, transparent: bool) -> Layout {
    let shift = if v.stereo_offaxis { 0 } else { (v.stereo_window / 200.0 * w as f32).round() as i32 };
    let overlay = matches!(v.mode, ViewMode::Anaglyph | ViewMode::Interlaced);
    // When both eyes share the picture, both of their blank strips must go.
    let lost = (shift.unsigned_abs() * if overlay { 2 } else { 1 }).min(w - 1);
    let crop = v.stereo_crop_enabled && lost > 0;
    let mut seen = if crop { w - lost } else { w };
    if v.mode == ViewMode::HalfSbs {
        seen = seen.next_multiple_of(2).min(w.max(2));
    }
    let s = shift as f32;
    let start = |offset: f32| offset.max(0.0);
    let (source, frames);
    if overlay {
        let inset = if crop { s.abs() } else { 0.0 };
        source = [inset + s, inset - s];
        let edge = if crop { 0.0 } else { s.abs() };
        frames = [edge, seen as f32 - edge, edge, seen as f32 - edge];
    } else {
        source = if crop { [start(s), start(-s)] } else { [s, -s] };
        let full = w as f32 - s.abs();
        frames = if crop {
            [0.0, seen as f32, 0.0, seen as f32]
        } else {
            [start(-s), start(-s) + full, start(s), start(s) + full]
        };
    }
    let out = match v.mode {
        ViewMode::Mono => (w, h),
        ViewMode::Cross | ViewMode::Parallel => (seen * 2, h),
        ViewMode::OverUnder => (seen, h * 2),
        ViewMode::HalfSbs | ViewMode::Anaglyph | ViewMode::Interlaced => (seen, h),
    };
    let layout = match v.mode {
        ViewMode::Mono | ViewMode::Parallel | ViewMode::HalfSbs => 0,
        ViewMode::Cross => 1,
        ViewMode::OverUnder => 2,
        ViewMode::Interlaced => 3,
        ViewMode::Anaglyph => 4,
    };
    let kind = AnaglyphKind::ALL.iter().position(|k| *k == v.anaglyph).unwrap_or(0);
    let pixels = |on: bool, percent: f32| if on { (w.min(h) as f32 * percent / 100.0).round().max(1.0) } else { 0.0 };
    let mut params = Params::default();
    params[0] = [out.0 as f32, out.1 as f32, w as f32, h as f32];
    params[1] = [seen as f32, h as f32, source[0], source[1]];
    params[2] = frames;
    params[3] = [
        layout as f32,
        kind as f32,
        pixels(v.stereo_border_enabled, v.stereo_border_thickness),
        pixels(v.stereo_outline_enabled, v.stereo_outline_thickness),
    ];
    params[4][0] = transparent as u32 as f32;
    Layout { out, params }
}

/// Size of the finished picture for a given per-eye size.
pub fn output_size(v: &View, w: u32, h: u32) -> (u32, u32) {
    stereo_layout(v, w, h, false).out
}

/// One object's mesh.
struct Slot {
    shape: Shape,
    quality: f32,
    /// The mesh at decreasing detail, built on demand. `level` is in use.
    meshes: Vec<Mesh>,
    level: usize,
    error: Option<String>,
    /// Where the mesh starts in the shared buffers.
    first_vertex: u32,
    first_edge: u32,
}

impl Slot {
    fn new(shape: &Shape, quality: f32) -> Self {
        let mut error = None;
        let mesh = mesh::build(shape, quality).unwrap_or_else(|e| {
            error = Some(e);
            let cube = Shape { kind: ShapeKind::Cube, ..shape.clone() };
            mesh::build(&cube, 100.0).expect("the cube always builds")
        });
        Self { shape: shape.clone(), quality, meshes: vec![mesh], level: 0, error, first_vertex: 0, first_edge: 0 }
    }

    fn fits(&self, shape: &Shape, quality: f32) -> bool {
        let s = &self.shape;
        self.quality == quality
            && s.kind == shape.kind
            && s.mesh_path == shape.mesh_path
            && (s.size_x, s.size_y, s.size_z) == (shape.size_x, shape.size_y, shape.size_z)
            && (s.vertices, s.faces, s.smooth) == (shape.vertices, shape.faces, shape.smooth)
            && (s.kind != ShapeKind::JuliaSolid || s.julia_c == shape.julia_c)
            && (s.kind != ShapeKind::Petal || Petal { marking_color: [0; 3], ..s.petal } == Petal { marking_color: [0; 3], ..shape.petal })
    }

    fn triangles(&self, level: usize) -> usize {
        self.meshes[level].triangle_count()
    }

    /// Make the next simpler mesh after `level` available, if there is one.
    fn can_simplify(&mut self, level: usize) -> bool {
        if level + 1 >= DETAIL_LEVELS || self.shape.kind == ShapeKind::Custom {
            return false;
        }
        if self.meshes.len() == level + 1 {
            match mesh::build(&self.shape, self.quality * 0.5f32.powi(level as i32 + 1)) {
                Ok(m) => self.meshes.push(m),
                Err(_) => return false,
            }
        }
        // Flat-sided shapes have nothing to simplify.
        self.triangles(level + 1) < self.triangles(level)
    }

    fn mesh(&self) -> &Mesh {
        &self.meshes[self.level]
    }
}

/// What the copies were last built from.
#[derive(PartialEq)]
struct BuiltKey {
    shape: Shape,
    objects: Vec<Object>,
    hide_main: bool,
    material: Material,
    pose: Pose,
}

pub struct Renderer {
    pub gpu: Arc<Gpu>,
    scene: [GrowBuffer; 2],
    instances: GrowBuffer,
    vertices: GrowBuffer,
    edges: GrowBuffer,
    order: GrowBuffer,
    targets: Option<Targets>,
    /// One per object, the main form first.
    slots: Vec<Slot>,
    centroids: Vec<Vec3>,
    built: Instances,
    built_key: Option<BuiltKey>,
    is_stereo: bool,
}

impl Renderer {
    pub fn new(gpu: Arc<Gpu>) -> Self {
        let storage = || GrowBuffer::new(&gpu.device, wgpu::BufferUsages::STORAGE);
        let uniform = || GrowBuffer::new(&gpu.device, wgpu::BufferUsages::UNIFORM);
        Self {
            scene: [uniform(), uniform()],
            instances: storage(),
            vertices: storage(),
            edges: storage(),
            order: storage(),
            targets: None,
            slots: vec![],
            centroids: vec![],
            built: Instances::default(),
            built_key: None,
            is_stereo: false,
            gpu,
        }
    }

    /// Forget the cached meshes so an imported file is read again.
    pub fn reload_mesh(&mut self) {
        self.slots.clear();
    }

    /// The mesh and copies of every visible object.
    pub fn parts(&self) -> Vec<(&Mesh, &[Instance])> {
        self.built.groups.iter().map(|g| (self.slots[g.object].mesh(), &self.built.list[g.start..g.end])).collect()
    }

    /// Everything placed in the most recent frame.
    pub fn placed(&self) -> &Instances {
        &self.built
    }

    fn update_meshes(&mut self, p: &Project, quality: f32, copies: &[usize]) {
        let mut changed = self.slots.len() != copies.len();
        self.slots.truncate(copies.len());
        for n in 0..copies.len() {
            let shape = p.shape_of(n);
            if self.slots.get(n).is_none_or(|s| !s.fits(shape, quality)) {
                let slot = Slot::new(shape, quality);
                if n < self.slots.len() { self.slots[n] = slot } else { self.slots.push(slot) }
                changed = true;
            }
        }

        // Asking for finer meshes raises the target along with it.
        let target = (COMFORTABLE_TRIANGLES as f32 * (quality / 100.0).max(1.0)).min(ifs::MAX_TRIANGLES as f32) as usize;
        let mut levels = vec![0; copies.len()];
        let mut open: Vec<usize> = (0..copies.len()).filter(|n| p.is_visible(*n)).collect();
        let copies: Vec<usize> = copies.iter().map(|c| (*c).min(ifs::MAX_INSTANCES)).collect();
        loop {
            let cost = |n: usize, levels: &[usize]| copies[n] * self.slots[n].triangles(levels[n]);
            let total: usize = (0..copies.len()).filter(|n| p.is_visible(*n)).map(|n| cost(n, &levels)).sum();
            // Simplify whatever costs most.
            let Some(most) = open.iter().copied().max_by_key(|n| cost(*n, &levels)).filter(|_| total > target) else { break };
            if self.slots[most].can_simplify(levels[most]) {
                levels[most] += 1;
            } else {
                open.retain(|n| *n != most);
            }
        }
        for (slot, level) in self.slots.iter_mut().zip(levels) {
            changed |= slot.level != level;
            slot.level = level;
        }
        if !changed {
            return;
        }

        let (mut vertices, mut edges) = (Vec::new(), Vec::new());
        for slot in &mut self.slots {
            (slot.first_vertex, slot.first_edge) = (vertices.len() as u32, edges.len() as u32);
            vertices.extend_from_slice(&slot.meshes[slot.level].vertices);
            edges.extend_from_slice(&slot.meshes[slot.level].edges);
        }
        let at = |v: &mesh::Vertex| Vec3::from_slice(&v.pos[..3]);
        self.centroids = vertices.chunks(3).map(|t| (at(&t[0]) + at(&t[1]) + at(&t[2])) / 3.0).collect();
        self.vertices.write(&self.gpu, bytemuck::cast_slice(&vertices));
        self.edges.write(&self.gpu, bytemuck::cast_slice(&edges));
        self.built_key = None;
    }

    fn update_instances(&mut self, p: &Project, pose: &Pose) {
        // The camera does not affect instances, so orbiting costs nothing here.
        let mut pose = pose.clone();
        pose.camera = Camera::default();
        if p.material.gradient_cycles == 0.0 {
            pose.progress = 0.0;
        }
        let key = BuiltKey { shape: p.shape.clone(), objects: p.objects.clone(), hide_main: p.hide_main, material: p.material.clone(), pose };
        if self.built_key.as_ref() == Some(&key) {
            return;
        }
        let triangles: Vec<usize> = self.slots.iter().map(|s| s.mesh().triangle_count()).collect();
        self.built = ifs::build(p, &key.pose, &triangles);
        self.instances.write(&self.gpu, bytemuck::cast_slice(&self.built.list));
        self.built_key = Some(key);
    }

    /// Fill the order buffer with every triangle, farthest first.
    fn sort_triangles(&mut self, cam: &CameraFrame) -> u32 {
        let mut keys: Vec<(f32, u32, u32)> = Vec::new();
        let f = cam.forward;
        for g in &self.built.groups {
            let slot = &self.slots[g.object];
            let first = slot.first_vertex as usize / 3;
            let centroids = &self.centroids[first..first + slot.mesh().triangle_count()];
            keys.par_extend(self.built.list[g.start..g.end].par_iter().enumerate().flat_map_iter(|(i, inst)| {
                let [x, y, z] = inst.rows.map(Vec4::from);
                let axis = x * f.x + y * f.y + z * f.z;
                centroids.iter().enumerate().map(move |(t, c)| (axis.dot(c.extend(1.0)), (g.start + i) as u32, (first + t) as u32))
            }));
        }
        keys.par_sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let order: Vec<[u32; 2]> = keys.par_iter().map(|k| [k.1, k.2]).collect();
        self.order.write(&self.gpu, bytemuck::cast_slice(&order));
        order.len() as u32
    }

    fn update_targets(&mut self, eye: (u32, u32), scale: u32, out: Option<(u32, u32)>, bloom: bool) {
        let out_size = out.unwrap_or(eye);
        if let Some(t) = &self.targets
            && (t.eye, t.scale, t.out) == (eye, scale, out_size)
            && t.stereo.is_some() == out.is_some()
            && (!bloom || !t.bloom.is_empty())
        {
            return;
        }
        let d = &self.gpu.device;
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let (w, h) = (eye.0 * scale, eye.1 * scale);
        let mut levels = Vec::new();
        if bloom {
            let (mut bw, mut bh) = (eye.0, eye.1);
            for _ in 0..BLOOM_LEVELS {
                (bw, bh) = ((bw / 2).max(1), (bh / 2).max(1));
                levels.push(view(target(d, bw, bh, HDR, 1)));
            }
        }
        self.targets = Some(Targets {
            eye,
            scale,
            out: out_size,
            color: view(target(d, w, h, HDR, SAMPLES)),
            depth: view(target(d, w, h, DEPTH, SAMPLES)),
            resolve: view(target(d, w, h, HDR, 1)),
            bloom: levels,
            eyes: [target(d, eye.0, eye.1, OUT, 1), target(d, if out.is_some() { eye.0 } else { 1 }, if out.is_some() { eye.1 } else { 1 }, OUT, 1)],
            stereo: out.map(|(w, h)| target(d, w, h, OUT, 1)),
        });
    }

    fn post_pass(
        &self,
        enc: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        a: &wgpu::TextureView,
        b: &wgpu::TextureView,
        params: Params,
        to: &wgpu::TextureView,
        load: bool,
    ) {
        use wgpu::*;
        let d = &self.gpu.device;
        let uniform = d.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<Params>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.gpu.queue.write_buffer(&uniform, 0, bytemuck::cast_slice(&params));
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.gpu.post_layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: BindingResource::TextureView(a) },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(b) },
                BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.gpu.sampler) },
                BindGroupEntry { binding: 3, resource: uniform.as_entire_binding() },
            ],
        });
        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: if load { LoadOp::Load } else { LoadOp::Clear(Color::TRANSPARENT) }, store: StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Render a frame into [`Self::output`].
    pub fn render(&mut self, p: &Project, pose: &Pose, o: &Options) -> Result<Stats, String> {
        let (w, h) = (o.width.max(1), o.height.max(1));
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        let stereo = p.view.mode.is_stereo();
        let layout = stereo_layout(&p.view, w, h, o.transparent);
        if w.max(h).max(layout.out.0).max(layout.out.1) > max {
            return Err(format!("a {}x{} picture exceeds this graphics card's limit of {max} pixels per side", layout.out.0, layout.out.1));
        }
        let fits = w.max(h) * 2 <= max && w as u64 * h as u64 * 4 <= MAX_SCENE_PIXELS;
        let scale = if o.supersample && fits { 2 } else { 1 };

        self.update_meshes(p, o.quality, &ifs::requested_copies(p, pose));
        self.update_instances(p, pose);
        let m = &p.material;
        self.update_targets((w, h), scale, stereo.then_some(layout.out), m.glow > 0.0);

        let translucent = m.alpha < 99.5;
        let blend = if m.additive { Blend::Add } else if translucent { Blend::Alpha } else { Blend::Opaque };
        let triangles = self.parts().iter().map(|(m, list)| m.triangle_count() * list.len()).sum::<usize>();
        let cam = CameraFrame::new(&pose.camera);
        let sorted =
            if !m.hollow && blend == Blend::Alpha && triangles <= MAX_SORTED_TRIANGLES { self.sort_triangles(&cam) } else { 0 };

        let height = (h * scale) as f32;
        let tubes = m.wire_style == WireStyle::Tubes;
        let rgb = |c: Rgb| c.map(|v| v as f32 / 255.0);
        let lit = m.lights.iter().filter(|l| l.enabled).count() as f32;
        for (index, buffer) in self.scene.iter_mut().enumerate().take(if stereo { 2 } else { 1 }) {
            let side = if index == 0 { -1.0 } else { 1.0 };
            let view = if stereo { cam.offset(side * p.view.eye_separation * 0.5) } else { cam };
            let shift = if stereo && p.view.stereo_offaxis { side * p.view.stereo_window / 100.0 } else { 0.0 };
            let mut lights = [[[0.0; 4]; 2]; 4];
            for (slot, l) in lights.iter_mut().zip(&m.lights) {
                *slot = [Vec3::from(l.position).extend(l.enabled as u32 as f32).to_array(), Vec3::from(rgb(l.color)).extend(0.0).to_array()];
            }
            let uniform = SceneUniform {
                view_proj: view.view_proj(w as f32 / h as f32, shift).to_cols_array_2d(),
                eye: view.eye.extend(1.0).to_array(),
                // World size of half a pixel at unit depth.
                forward: view.forward.extend(view.tan_half / height).to_array(),
                raster: [(w * scale) as f32, height, (m.wire_thickness * 20.0 * height / 1080.0).max(scale as f32), tubes as u32 as f32],
                surface: [m.ambient, m.diffuse, m.specular, 4.0 * 2f32.powf(m.gloss * 7.0)],
                extra: [m.rim, p.view.fog, pose.camera.distance.max(0.1), m.ambient + 0.25 * lit * m.diffuse],
                wire: [m.wire_thickness * 0.5, (!m.hollow) as u32 as f32, -2.5, 0.0],
                lights,
            };
            buffer.write(&self.gpu, bytemuck::bytes_of(&uniform));
        }

        let gpu = self.gpu.clone();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let t = self.targets.as_ref().expect("targets were just created");
        for eye in 0..if stereo { 2 } else { 1 } {
            let buffers = [&self.scene[eye], &self.instances, &self.vertices, &self.edges, &self.order];
            let entries: Vec<wgpu::BindGroupEntry> = buffers
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.buffer.as_entire_binding() })
                .collect();
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &gpu.scene_layout, entries: &entries });
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("scene"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &t.color,
                        depth_slice: None,
                        resolve_target: Some(&t.resolve),
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_bind_group(0, &group, &[]);
                let floor = |pass: &mut wgpu::RenderPass| {
                    if p.view.show_floor {
                        pass.set_pipeline(&gpu.floor);
                        pass.draw(0..18 * 6, 0..1);
                    }
                };
                // Under translucent forms, but blended over opaque depth.
                if blend != Blend::Opaque {
                    floor(&mut pass);
                }
                if !m.hollow {
                    if sorted > 0 {
                        pass.set_pipeline(&gpu.sorted);
                        pass.draw(0..sorted * 3, 0..1);
                    } else {
                        pass.set_pipeline(&gpu.solid[blend as usize]);
                        for g in &self.built.groups {
                            let s = &self.slots[g.object];
                            pass.draw(s.first_vertex..s.first_vertex + s.mesh().vertices.len() as u32, g.start as u32..g.end as u32);
                        }
                    }
                }
                if m.hollow || m.edges {
                    pass.set_pipeline(&gpu.edge[blend as usize]);
                    for g in &self.built.groups {
                        let s = &self.slots[g.object];
                        pass.draw(s.first_edge * 6..(s.first_edge + s.mesh().edges.len() as u32) * 6, g.start as u32..g.end as u32);
                    }
                }
                if blend == Blend::Opaque {
                    floor(&mut pass);
                }
            }
            if m.glow > 0.0 {
                let mut from = &t.resolve;
                for level in &t.bloom {
                    self.post_pass(&mut enc, &gpu.down, from, &gpu.blank, Params::default(), level, false);
                    from = level;
                }
                for i in (1..t.bloom.len()).rev() {
                    self.post_pass(&mut enc, &gpu.up, &t.bloom[i], &gpu.blank, Params::default(), &t.bloom[i - 1], true);
                }
            }
            let v = &p.view;
            let bottom = Vec3::from(rgb(v.background_color));
            let top = if v.background_gradient { Vec3::from(rgb(v.background_top)) } else { bottom };
            let mut params = Params::default();
            params[0] = bottom.extend(m.glow * 0.45).to_array();
            params[1] = top.extend((v.background_gradient || m.glow > 0.0) as u32 as f32).to_array();
            params[2][0] = o.transparent as u32 as f32;
            let bloom = t.bloom.first().unwrap_or(&gpu.blank);
            let to = t.eyes[eye].create_view(&Default::default());
            self.post_pass(&mut enc, &gpu.finish, &t.resolve, bloom, params, &to, false);
        }
        if let Some(out) = &t.stereo {
            let [l, r] = [0, 1].map(|i| t.eyes[i].create_view(&Default::default()));
            self.post_pass(&mut enc, &gpu.stereo, &l, &r, layout.params, &out.create_view(&Default::default()), false);
        }
        gpu.queue.submit([enc.finish()]);
        self.is_stereo = stereo;
        Ok(Stats {
            instances: self.built.list.len(),
            triangles,
            limited: self.built.limited,
            mesh_error: self.slots.iter().find_map(|s| s.error.clone()),
        })
    }

    /// The most recently rendered picture.
    pub fn output(&self) -> Option<&wgpu::Texture> {
        let t = self.targets.as_ref()?;
        if self.is_stereo { t.stereo.as_ref() } else { Some(&t.eyes[0]) }
    }

    /// Start copying the current picture back to memory.
    pub fn begin_read(&self) -> PendingImage {
        let tex = self.output().expect("render before reading");
        let (width, height) = (tex.width(), tex.height());
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: stride as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            },
            tex.size(),
        );
        let index = self.gpu.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| drop(tx.send(r)));
        PendingImage { gpu: self.gpu.clone(), buffer, index, rx, width, height, stride }
    }

    pub fn read(&self) -> Result<Image, String> {
        self.begin_read().finish()
    }
}

/// A picture on its way back from the GPU; lets the next frame start meanwhile.
pub struct PendingImage {
    gpu: Arc<Gpu>,
    buffer: wgpu::Buffer,
    index: wgpu::SubmissionIndex,
    rx: std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    width: u32,
    height: u32,
    stride: u32,
}

impl PendingImage {
    pub fn finish(self) -> Result<Image, String> {
        self.gpu
            .device
            .poll(wgpu::PollType::Wait { submission_index: Some(self.index), timeout: None })
            .map_err(|e| e.to_string())?;
        self.rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let mapped = self.buffer.get_mapped_range(..).map_err(|e| format!("{e:?}"))?;
        let row = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(row * self.height as usize);
        for line in mapped.chunks(self.stride as usize) {
            rgba.extend_from_slice(&line[..row]);
        }
        for px in rgba.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a != 0 && a != 255 {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Ok(Image { width: self.width, height: self.height, rgba })
    }
}
