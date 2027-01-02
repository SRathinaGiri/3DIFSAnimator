//! GPU renderer shared by the live preview, thumbnails and every exporter.

use crate::bvh::{self, Bounds, Node};
use crate::glow;
use crate::guest::Unfolded;
use crate::ifs::{self, Group, Instances, MeshLook};
use crate::mesh::{self, Mesh};
use crate::morph;
use crate::project::*;
use crate::timeline::Pose;
use crate::{scatter, tails};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use rayon::prelude::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const NEAR: f32 = 0.01;
/// Lets a blurred frame gather its light without rounding, where available.
const PRECISE: wgpu::Features = wgpu::Features::FLOAT32_BLENDABLE.union(wgpu::Features::FLOAT32_FILTERABLE);
/// The widest lens, compared with the camera's distance.
const LENS: f32 = 0.06;
/// Pictures of a blurred frame the graphics card may have waiting.
const WAITING: usize = 3;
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
/// Pixels along the side of a tile, the most of shadows, mirrors and glass worked
/// out in one go. Windows stops a graphics card that is busy with one thing for
/// two seconds, which a GeForce GT 710 needs for one of these.
const TILE: u32 = 512;
/// The same as long as nobody knows how fast the card is, for a draft. The real
/// picture takes about four times as long.
const FIRST_TILE: u32 = 128;
const LEAST_TILE: u32 = 8;
/// Milliseconds one tile should take at most.
const TILE_TIME: f32 = 300.0;
/// The same on mirrors and glass, where small tiles take hardly less than larger
/// ones, but one place can take a hundred times as long as the next.
const GLASS_TIME: f32 = 400.0;
/// There a GeForce GT 710 needs up to 40 milliseconds for a single pixel.
const LEAST_GLASS: u32 = 2;
/// The same where light has many mirrors or much glass to go through.
const SMALL_TILE: u32 = 192;
/// So many mirrors or glass bodies are many.
const MANY_SHINY: usize = 300;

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
    up: [f32; 4],
    below: [f32; 4],
    above: [f32; 4],
    casts: [f32; 4],
    grain: [f32; 4],
    ground: [f32; 4],
    ground_color: [f32; 4],
    trails: [f32; 4],
}

/// A copy as rays of light see it. See rays.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Traced {
    into: [[f32; 4]; 3],
    info: [u32; 4],
}

type Params = [[f32; 4]; 8];

#[derive(Clone, Copy, PartialEq)]
enum Blend {
    Opaque,
    Alpha,
    Add,
}

/// What is drawn with rays of light.
#[derive(Clone, Copy)]
enum Traces {
    /// Only how far away things are.
    Depth,
    /// Mirrors and glass.
    Shiny,
    /// Ordinary forms with shadows on them.
    Shaded,
    Ground,
    /// The same for forms that fade, over what is there.
    FadingShiny,
    FadingShaded,
}

/// Device handles and immutable pipelines, shared between renderers.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    scene_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    ray_layout: wgpu::BindGroupLayout,
    /// See [`Traces`]. Each is made when first needed, as that takes the
    /// graphics card a few seconds.
    traces: [[OnceLock<wgpu::RenderPipeline>; 6]; 2],
    /// Which of these are being made, or are there already.
    begun: [[AtomicBool; 6]; 2],
    solid: [wgpu::RenderPipeline; 3],
    sorted: wgpu::RenderPipeline,
    edge: [wgpu::RenderPipeline; 3],
    /// Faces and lines that only say how far away they are.
    hidden: [wgpu::RenderPipeline; 2],
    floor: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    sum: wgpu::RenderPipeline,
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
            max_storage_buffer_binding_size: have.max_storage_buffer_binding_size.min(1 << 30),
            ..wgpu::Limits::default()
        },
        required_features: adapter.features() & PRECISE,
        // The default reserves hundreds of megabytes up front.
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

impl Gpu {
    /// A device without a window, for the command line and tests.
    /// Without a system to use, the driver library chooses one.
    pub fn headless(system: Option<crate::graphics::System>) -> Result<Arc<Self>, String> {
        let mut setup = wgpu::InstanceDescriptor::new_without_display_handle();
        if let Some(s) = system {
            setup.backends = s.backends();
        }
        let instance = wgpu::Instance::new(setup);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: system == Some(crate::graphics::System::Software),
            ..Default::default()
        }))
        .map_err(|e| format!("no usable graphics adapter: {e}"))?;
        // Linux offers the processor as if it were a card, and nobody would notice
        // why everything takes so long.
        if cfg!(not(windows)) && system != Some(crate::graphics::System::Software) && adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return Err("no graphics card was found, only the processor".into());
        }
        let (device, queue) =
            pollster::block_on(adapter.request_device(&device_descriptor(&adapter))).map_err(|e| e.to_string())?;
        crate::graphics::listen(&device, &adapter.get_info(), || {});
        Ok(Self::new(device, queue))
    }

    /// Wait until the card has done this. With OpenGL wgpu itself gives up after
    /// two seconds, which a large picture can take.
    fn wait_for(&self, index: wgpu::SubmissionIndex) -> Result<(), String> {
        let began = Instant::now();
        loop {
            match self.device.poll(wgpu::PollType::Wait { submission_index: Some(index.clone()), timeout: None }) {
                Err(wgpu::PollError::Timeout) if began.elapsed().as_secs() < 300 && !crate::graphics::lost() => std::thread::sleep(std::time::Duration::from_millis(2)),
                end => return end.map(|_| ()).map_err(|e| e.to_string()),
            }
        }
    }

    fn is_opengl(&self) -> bool {
        self.device.adapter_info().backend == wgpu::Backend::Gl
    }

    /// For another thread that draws for long, like an export beside the window.
    /// With OpenGL it gets a connection of its own: of two threads on the same one
    /// only one can go on, and wgpu ends the program when the other has to wait for
    /// more than a second.
    pub fn for_another_thread(self: &Arc<Self>) -> Result<Arc<Self>, String> {
        if self.is_opengl() { Self::headless(Some(crate::graphics::System::OpenGl)) } else { Ok(self.clone()) }
    }

    /// Have these made in the background, which takes some graphics drivers half
    /// a minute. True once all of them are there.
    ///
    /// With OpenGL they are made here and now, see [`Gpu::for_another_thread`].
    fn prepare(self: &Arc<Self>, what: &[(Traces, bool)]) -> bool {
        if self.is_opengl() {
            for (w, shadows) in what {
                self.traces(*w, *shadows);
            }
            return true;
        }
        // All of them, so that none has to wait for another.
        what.iter().filter(|(w, shadows)| {
            let (s, w, shadows) = (*shadows as usize, *w, *shadows);
            if !self.begun[s][w as usize].swap(true, Relaxed) {
                let gpu = self.clone();
                std::thread::spawn(move || {
                    gpu.traces(w, shadows);
                });
            }
            self.traces[s][w as usize].get().is_none()
        }).count() == 0
    }

    fn traces(&self, what: Traces, shadows: bool) -> &wgpu::RenderPipeline {
        self.traces[shadows as usize][what as usize].get_or_init(|| {
            let mut source = concat!(include_str!("scene.wgsl"), include_str!("rays.wgsl")).to_owned();
            if !shadows {
                // Much less for the graphics card to prepare.
                source = source.replace("    all_shades(world, n, flat_n, lift, rays, corners, at);", "");
            }
            let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("rays"), source: wgpu::ShaderSource::Wgsl(source.into()) });
            let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&self.ray_layout)], immediate_size: 0 });
            let (vs, fs, blend) = match what {
                Traces::Depth => ("vs_shiny", "fs_nothing", Blend::Opaque),
                Traces::Shiny => ("vs_shiny", "fs_shiny", Blend::Opaque),
                Traces::Shaded => ("vs_shiny", "fs_shaded", Blend::Opaque),
                Traces::Ground => ("vs_ground", "fs_ground", Blend::Alpha),
                Traces::FadingShiny => ("vs_shiny", "fs_shiny", Blend::Alpha),
                Traces::FadingShaded => ("vs_shiny", "fs_shaded", Blend::Alpha),
            };
            drawing(&self.device, &layout, &module, vs, fs, blend)
        })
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
        let ray_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("rays"),
            entries: &[buffer(0, BufferBindingType::Uniform), buffer(1, storage), buffer(2, storage), buffer(5, storage), buffer(6, storage), buffer(7, storage), buffer(8, storage), buffer(9, storage)],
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

        let draw = |vs: &str, fs: &str, blend: Blend| drawing(&device, &scene_pl, &scene_shader, vs, fs, blend);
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
                        blend: matches!(fs, "fs_up" | "fs_sum").then_some({
                            let add = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
                            BlendState { color: add, alpha: if fs == "fs_sum" { add } else { BlendComponent::OVER } }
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
        let hidden = ["vs_solid", "vs_edge"].map(|vs| draw(vs, "fs_nothing", Blend::Opaque));
        let floor = draw("vs_floor", "fs_floor", Blend::Alpha);
        let (down, up, sum) = (screen("fs_down", HDR), screen("fs_up", HDR), screen("fs_sum", sum_format(&device)));
        let (finish, stereo) = (screen("fs_finish", OUT), screen("fs_stereo", OUT));
        let blank = target(&device, 1, 1, HDR, 1).create_view(&Default::default());
        Arc::new(Self { device, queue, scene_layout, post_layout, ray_layout, traces: Default::default(), begun: Default::default(), sampler, solid, sorted, edge, hidden, floor, down, up, sum, finish, stereo, blank })
    }
}

/// A pipeline that draws the scene.
fn drawing(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, vs: &str, fs: &str, blend: Blend) -> wgpu::RenderPipeline {
    use wgpu::*;
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(vs),
        layout: Some(layout),
        vertex: VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(blend == Blend::Opaque || vs == "vs_ground"),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: MultisampleState { count: SAMPLES, ..Default::default() },
        fragment: Some(FragmentState {
            module,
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
                write_mask: if fs == "fs_nothing" { ColorWrites::empty() } else { ColorWrites::ALL },
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn sum_format(device: &wgpu::Device) -> wgpu::TextureFormat {
    if device.features().contains(PRECISE) { wgpu::TextureFormat::Rgba32Float } else { HDR }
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
    /// Bytes of data that did not fit in one buffer of this graphics card.
    refused: Option<u64>,
}

/// How large to make a buffer for so much data, or none if it cannot be bound.
fn room_for(bytes: u64, limit: u64) -> Option<u64> {
    (bytes <= limit).then(|| (bytes + bytes / 4).next_multiple_of(256).min(limit).max(bytes))
}

impl GrowBuffer {
    fn new(device: &wgpu::Device, usage: wgpu::BufferUsages) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        Self { buffer: Self::alloc(device, usage, 1024), usage, refused: None }
    }
    fn alloc(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    }
    fn write(&mut self, gpu: &Gpu, data: &[u8]) {
        if data.len() as u64 > self.buffer.size() {
            let limits = gpu.device.limits();
            let bytes = data.len() as u64;
            let Some(size) = room_for(bytes, limits.max_storage_buffer_binding_size.min(limits.max_buffer_size)) else {
                self.refused = Some(bytes);
                return;
            };
            self.buffer = Self::alloc(&gpu.device, self.usage, size);
        }
        self.refused = None;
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
    /// Where the pictures of a blurred frame are gathered, for each eye.
    sums: Vec<wgpu::TextureView>,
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
    /// Follow light less far through many mirrors or much glass, to be quick.
    pub draft: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub instances: usize,
    pub triangles: usize,
    /// Depth or iterations were reduced to stay within budget.
    pub limited: bool,
    /// The imported mesh could not be loaded; a cube is shown instead.
    pub mesh_error: Option<String>,
    /// Shadows, mirrors and glass are still missing. See [`Renderer::hurried`].
    pub preparing: bool,
    /// Given up, so there is no picture, or in the editor one without them. See [`Renderer::patience`].
    pub too_slow: bool,
}

#[derive(Clone)]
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

    /// Infinite reverse-Z projection. `shift` moves the picture in NDC.
    pub fn view_proj(&self, aspect: f32, shift: Vec2) -> Mat4 {
        let f = 1.0 / self.tan_half;
        let row = |axis: Vec3, s: f32| (axis * s).extend(-axis.dot(self.eye) * s);
        let w = row(self.forward, 1.0);
        Mat4::from_cols(row(self.right, f / aspect) + w * shift.x, row(self.up, f) + w * shift.y, vec4(0.0, 0.0, 0.0, NEAR), w).transpose()
    }

    /// Position in an image of the given size, with depth, if in front of the camera.
    pub fn project(&self, p: Vec3, width: f32, height: f32) -> Option<(f32, f32, f32)> {
        let d = p - self.eye;
        let z = d.dot(self.forward);
        let focal = height * 0.5 / self.tan_half;
        (z > NEAR).then(|| (width * 0.5 + d.dot(self.right) * focal / z, height * 0.5 - d.dot(self.up) * focal / z, z))
    }
}

/// One of the pictures that make up a frame.
struct Sample {
    pose: Pose,
    /// Where on the lens the light comes in, in world units.
    lens: Vec2,
    /// Shift within a pixel, which smooths edges.
    within: Vec2,
}

/// The pictures of a blurred frame, the one at the given moment last.
fn samples(p: &Project, pose: &Pose, count: usize) -> Vec<Sample> {
    let b = &p.view.blur;
    // Evenly spread numbers that go through no pattern together.
    let spread = |i: usize, base: usize| {
        let (mut i, mut f, mut r) = (i, 1.0, 0.0);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    };
    let last = crate::timeline::total_frames(p) as f32 - if p.animation.seamless_loop { 0.0 } else { 1.0 };
    // A view that is not the animation's own stays where it is.
    let own = crate::timeline::pose_between(p, pose.frame).camera == pose.camera;
    let film = crate::timeline::Film::of(p);
    (0..count)
        .rev()
        .map(|i| {
            // The shutter opens at the frame and closes before the next one, so
            // nothing is mixed across the ends of a loop.
            let frame = (pose.frame + b.motion * i as f32 / count as f32).min(last.max(pose.frame));
            let mut then = if frame == pose.frame { pose.clone() } else { film.pose(frame) };
            if !own {
                then.camera = pose.camera;
            }
            let (r, a) = (spread(i, 2).sqrt(), spread(i, 3) * std::f32::consts::TAU);
            let lens = vec2(a.cos(), a.sin()) * r * b.lens * LENS * pose.camera.distance;
            Sample { pose: then, lens, within: vec2(spread(i, 5), spread(i, 7)) - 0.5 }
        })
        .collect()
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
    look: MeshLook,
    /// The detail asked for, if it melts.
    melting: usize,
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
        let face = ifs::Face { kind: shape.kind, says: Default::default(), letter: false };
        Self { look: MeshLook { object: 0, face, into: None, broken: false }, melting: 0, shape: shape.clone(), quality, meshes: vec![mesh], level: 0, error, first_vertex: 0, first_edge: 0 }
    }

    fn fits(&self, shape: &Shape, quality: f32) -> bool {
        let s = &self.shape;
        self.quality == quality
            && s.kind == shape.kind
            && s.mesh_path == shape.mesh_path
            && (s.size_x, s.size_y, s.size_z) == (shape.size_x, shape.size_y, shape.size_z)
            && (s.vertices, s.faces, s.smooth) == (shape.vertices, shape.faces, shape.smooth)
            && (s.kind != ShapeKind::Text || s.text == shape.text)
            && (s.kind != ShapeKind::JuliaSolid || s.julia_c == shape.julia_c)
            && (s.kind != ShapeKind::Petal || Petal { marking_color: [0; 3], ..s.petal } == Petal { marking_color: [0; 3], ..shape.petal })
    }

    /// One in small pieces, or that melts from a mesh into another.
    fn melting(look: MeshLook, shape: &Shape, quality: f32, from: &Mesh, to: Option<&Mesh>, triangles: usize) -> Self {
        let mesh = to.map_or_else(|| morph::broken(from, triangles), |to| morph::towards(from, to, triangles));
        Self { look, melting: triangles, shape: shape.clone(), quality, meshes: vec![mesh], level: 0, error: None, first_vertex: 0, first_edge: 0 }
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
    /// Everything that moves, where the past matters.
    history: Option<(Transform, Keyframes, Animation)>,
    /// The shapes each object goes through.
    forms: Vec<Vec<Stage>>,
    pose: Pose,
}

pub struct Renderer {
    pub gpu: Arc<Gpu>,
    scene: [GrowBuffer; 2],
    instances: GrowBuffer,
    vertices: GrowBuffer,
    edges: GrowBuffer,
    order: GrowBuffer,
    /// Boxes around copies, boxes around triangles, the copies, the triangles.
    rays: [GrowBuffer; 4],
    /// The light of trails, and how many lamps and branches there are.
    glows: GrowBuffer,
    glowing: usize,
    /// The boxes of every mesh, and where they start for each slot: first those
    /// of its own shape, then how much further on those it melts into are.
    boxes: Vec<Node>,
    roots: Vec<(u32, u32)>,
    /// All positions, for the boxes.
    corners: Vec<Vec3>,
    /// Whether the boxes fit the copies placed last.
    traced: bool,
    /// How large all of them are together, and whether none lets light through.
    traced_size: f32,
    traced_solid: bool,
    /// Around every copy that is a mirror or glass.
    traced_shiny: Vec<Bounds>,
    /// Whether the last picture had shadows.
    casts: bool,
    targets: Option<Targets>,
    /// One per object, the main form first.
    slots: Vec<Slot>,
    /// For every triangle in the buffer, those of melted shapes included.
    centroids: Vec<Vec3>,
    built: Instances,
    built_key: Option<BuiltKey>,
    is_stereo: bool,
    /// Rather leave out shadows, mirrors and glass than wait until the graphics
    /// card is ready for them.
    pub hurried: bool,
    /// Leave them out in any case, for a picture that is about to change.
    pub plain: bool,
    /// Give up on them if they would take more milliseconds than this.
    pub patience: f32,
    /// Side of the next tile, the same on mirrors and glass, and what scene that
    /// was found out with.
    tile: Cell<u32>,
    glass_tile: Cell<u32>,
    tile_for: Cell<(usize, [bool; 4], bool)>,
    /// Milliseconds they took in the last picture, and how many pixels it had.
    pace: Cell<(f32, f32)>,
}

/// Side of the tiles for the next picture, from the slowest pixels of this one.
fn next_tile(now: u32, worst: f32, most: u32) -> u32 {
    let fits = (TILE_TIME / worst.max(1e-9)).sqrt().min(TILE as f32) as u32;
    let fits = if fits.is_power_of_two() { fits } else { fits.next_power_of_two() / 2 };
    fits.min(now * 2).max(LEAST_TILE).min(most)
}

/// The side of a tile on glass that does not take too long, a power of two.
fn glass_tile(per_pixel: f32) -> u32 {
    let fits = ((GLASS_TIME / per_pixel.max(1e-9)).sqrt().min(TILE as f32) as u32).max(LEAST_GLASS);
    1 << fits.ilog2()
}

/// Finds out while a picture is drawn how large tiles on mirrors and glass may be.
/// Only their own time counts: a small tile takes longer for each pixel, so it
/// says little about a large one.
struct GlassPace {
    tile: u32,
    /// The largest tile that never took too long, for the next picture.
    safe: u32,
    calm: u32,
    tiles: u32,
    time: f32,
    pixels: f32,
}
impl GlassPace {
    fn new(tile: u32) -> Self {
        Self { tile, safe: TILE, calm: 0, tiles: 0, time: 0.0, pixels: 0.0 }
    }

    fn took(&mut self, time: f32, pixels: f32) {
        self.time += time;
        self.pixels += pixels;
        self.tiles += 1;
        self.calm = if time * 4.0 < GLASS_TIME { self.calm + 1 } else { 0 };
        if self.calm >= 8 && self.tile < FIRST_TILE {
            self.tile *= 2;
            self.calm = 0;
        }
        if time > GLASS_TIME * 1.3 {
            let fits = glass_tile(time / pixels);
            self.tile = self.tile.min(fits);
            // The first one waits for everything before it too.
            if self.tiles > 1 {
                self.safe = self.safe.min(fits);
            }
        }
    }

    fn next(&self, most: u32) -> u32 {
        self.safe.min(self.tile * 2).min(most)
    }
}

/// Where in the picture something is: left, top, right and bottom. All of it if
/// that is not known.
fn seen_in(view: &Mat4, b: &Bounds, wide: f32, high: f32) -> [f32; 4] {
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for k in 0..8 {
        let at = vec3([b.low.x, b.high.x][k & 1], [b.low.y, b.high.y][k >> 1 & 1], [b.low.z, b.high.z][k >> 2]);
        let c = *view * at.extend(1.0);
        if c.w <= NEAR {
            return [0.0, 0.0, wide, high];
        }
        let (x, y) = ((c.x / c.w * 0.5 + 0.5) * wide, (0.5 - c.y / c.w * 0.5) * high);
        out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
    }
    [out[0].clamp(0.0, wide), out[1].clamp(0.0, high), out[2].clamp(0.0, wide), out[3].clamp(0.0, high)]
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
            rays: [storage(), storage(), storage(), storage()],
            glows: storage(),
            glowing: 0,
            boxes: vec![],
            roots: vec![],
            corners: vec![],
            traced: false,
            traced_size: 1.0,
            traced_solid: false,
            traced_shiny: vec![],
            casts: false,
            targets: None,
            slots: vec![],
            centroids: vec![],
            built: Instances::default(),
            built_key: None,
            is_stereo: false,
            hurried: false,
            plain: false,
            patience: f32::INFINITY,
            tile: Cell::new(FIRST_TILE),
            glass_tile: Cell::new(LEAST_GLASS),
            tile_for: Cell::default(),
            pace: Cell::new((0.0, 1.0)),
            gpu,
        }
    }

    /// Forget the cached meshes so an imported file is read again.
    pub fn reload_mesh(&mut self) {
        self.slots.clear();
    }

    /// The mesh and copies of every visible object.
    pub fn parts(&self) -> Vec<crate::mesh_export::Part<'_>> {
        self.built.groups.iter().map(|g| (self.slots[g.mesh].mesh(), &self.built.list[g.start..g.end], self.slots[g.mesh].first_vertex / 3)).collect()
    }

    /// Everything placed in the most recent frame.
    pub fn placed(&self) -> &Instances {
        &self.built
    }

    fn update_meshes(&mut self, p: &Project, quality: f32, copies: &[usize]) {
        // After the objects comes what tails are made of.
        let objects = copies.len();
        let mut copies: Vec<usize> = copies.iter().enumerate().map(|(n, c)| c * tails::echo_factor(p, n)).collect();
        let thread = tails::thread();
        copies.push(0);
        let looks = ifs::looks(p);
        let mut changed = self.slots.len() != looks.len();
        self.slots.truncate(looks.len());
        for n in 0..copies.len() {
            let shape = if n < objects { &looks[n].face.shape(p.shape_of(n)) } else { &thread };
            if self.slots.get(n).is_none_or(|s| s.look != looks[n] || !s.fits(shape, quality)) {
                let slot = Slot { look: looks[n], ..Slot::new(shape, quality) };
                if n < self.slots.len() { self.slots[n] = slot } else { self.slots.push(slot) }
                changed = true;
            }
        }

        // Asking for finer meshes raises the target along with it.
        let target = (COMFORTABLE_TRIANGLES as f32 * (quality / 100.0).max(1.0)).min(ifs::MAX_TRIANGLES as f32) as usize;
        let mut levels = vec![0; copies.len()];
        let mut open: Vec<usize> = (0..objects).filter(|n| p.is_visible(*n)).collect();
        let copies: Vec<usize> = copies.iter().map(|c| (*c).min(ifs::MAX_INSTANCES)).collect();
        loop {
            let cost = |n: usize, levels: &[usize]| copies[n] * self.slots[n].triangles(levels[n]);
            let total: usize = (0..objects).filter(|n| p.is_visible(*n)).map(|n| cost(n, &levels)).sum();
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
        // Then the shapes that objects melt into, and last what is in between.
        let extra = |slot: Option<&Slot>, shape: &Shape, look: MeshLook, detail: usize| slot.is_none_or(|s| s.look != look || s.melting != detail || !s.fits(shape, quality));
        let (still, between): (Vec<usize>, Vec<usize>) = (objects + 1..looks.len()).partition(|i| looks[*i].into.is_none() && !looks[*i].broken);
        let mut made: Vec<(usize, Slot)> = Vec::new();
        let mut old: Vec<Option<Slot>> = self.slots.drain((objects + 1).min(self.slots.len())..).map(Some).collect();
        old.resize_with(looks.len() - objects - 1, || None);
        for i in still {
            let look = looks[i];
            let shape = look.face.shape(p.shape_of(look.object));
            let slot = &mut old[i - objects - 1];
            let mut slot = if extra(slot.as_ref(), &shape, look, 0) {
                changed = true;
                Slot { look, ..Slot::new(&shape, quality) }
            } else {
                slot.take().expect("it was just looked at")
            };
            let mut level = 0;
            while copies[look.object] * slot.triangles(level) > target && slot.can_simplify(level) {
                level += 1;
            }
            changed |= slot.level != level;
            slot.level = level;
            made.push((i, slot));
        }
        let fresh = changed;
        // Many letters that melt share what one buffer holds.
        let most = (262_144 / between.len().max(1)).next_power_of_two() / 2;
        for i in between {
            let look = looks[i];
            let shape = look.face.shape(p.shape_of(look.object));
            // In steps, or every new copy would make the meshes anew.
            let detail = (target / copies[look.object].max(1)).clamp(256, if look.broken { 4096 } else { 16384 }.min(most.max(256))).next_power_of_two();
            let slot = &mut old[i - objects - 1];
            let slot = if fresh || extra(slot.as_ref(), &shape, look, detail) {
                changed = true;
                let find = |face: ifs::Face| {
                    let own = &self.slots[look.object];
                    if own.look.face == face { own.mesh() } else { made.iter().find(|(k, _)| looks[*k] == MeshLook { face, into: None, broken: false, ..look }).expect("both ends are there").1.mesh() }
                };
                Slot::melting(look, &shape, quality, find(look.face), look.into.map(find), detail)
            } else {
                slot.take().expect("it was just looked at")
            };
            made.push((i, slot));
        }
        made.sort_by_key(|m| m.0);
        self.slots.extend(made.into_iter().map(|m| m.1));
        if !changed {
            return;
        }

        let (mut vertices, mut edges) = (Vec::new(), Vec::new());
        for slot in &mut self.slots {
            (slot.first_vertex, slot.first_edge) = (vertices.len() as u32, edges.len() as u32);
            let mesh = &slot.meshes[slot.level];
            // Each finds its target this much further on.
            let (v, e) = (mesh.target.len() as f32, mesh.edge_target.len() as f32);
            vertices.extend(mesh.vertices.iter().map(|a| mesh::Vertex { pos: [a.pos[0], a.pos[1], a.pos[2], v], ..*a }));
            vertices.extend_from_slice(&mesh.target);
            edges.extend(mesh.edges.iter().map(|[a, b]| [[a[0], a[1], a[2], e], *b]));
            edges.extend_from_slice(&mesh.edge_target);
        }
        let at = |v: &mesh::Vertex| Vec3::from_slice(&v.pos[..3]);
        self.centroids = vertices.chunks(3).map(|t| (at(&t[0]) + at(&t[1]) + at(&t[2])) / 3.0).collect();
        self.corners = vertices.iter().map(at).collect();
        self.roots.clear();
        self.vertices.write(&self.gpu, bytemuck::cast_slice(&vertices));
        self.edges.write(&self.gpu, bytemuck::cast_slice(&edges));
        self.built_key = None;
    }

    /// True if anything was placed anew.
    fn update_instances(&mut self, p: &Project, pose: &Pose) -> bool {
        // The camera does not affect instances, so orbiting costs nothing here.
        let mut pose = pose.clone();
        pose.camera = Camera::default();
        if p.material.gradient_cycles == 0.0 && !(0..=p.objects.len()).any(|n| p.scatters(n)) {
            pose.progress = 0.0;
        }
        let historic = p.needs_history() || (0..=p.objects.len()).any(|n| p.stages(n).len() > 1);
        if !historic {
            pose.frame = 0.0;
        }
        let material = Material { shadows: Shadows::default(), ground: Ground::default(), ..p.material.clone() };
        let forms = (0..=p.objects.len()).map(|n| p.forms_of(n)).collect();
        // Compared piece by piece, as copying long scenes takes longer.
        if self.built_key.as_ref().is_some_and(|k| {
            k.pose == pose
                && k.hide_main == p.hide_main
                && k.material == material
                && k.shape == p.shape
                && k.objects == p.objects
                && k.forms == forms
                && match &k.history {
                    Some((t, k, a)) => historic && *t == p.transform && *k == p.keyframes && *a == p.animation,
                    None => !historic,
                }
        }) {
            return false;
        }
        let history = historic.then(|| (p.transform, p.keyframes.clone(), p.animation.clone()));
        let key = BuiltKey { shape: p.shape.clone(), objects: p.objects.clone(), hide_main: p.hide_main, material, history, forms, pose };
        let mut triangles: Vec<usize> = self.slots.iter().take(p.objects.len() + 1).map(|s| s.mesh().triangle_count()).collect();
        for s in self.slots.iter().skip(p.objects.len() + 2) {
            let t = &mut triangles[s.look.object];
            *t = (*t).max(s.mesh().triangle_count());
        }
        self.built = ifs::build(p, &key.pose, &triangles);
        self.instances.write(&self.gpu, bytemuck::cast_slice(&self.built.list));
        let glows = glow::gather(p, &key.pose, &self.built);
        self.glows.write(&self.gpu, bytemuck::cast_slice(&glows));
        self.glowing = glows.len();
        self.built_key = Some(key);
        self.traced = false;
        true
    }

    /// Whether a group is a mirror or glass.
    fn shines(&self, g: &Group) -> bool {
        g.end > g.start && self.built.list[g.start].surface[0] >= 2.0
    }

    /// The groups that fade, which are drawn over all others, farthest first.
    /// What is see-through anyway needs nothing special.
    fn fading(&self, cam: &CameraFrame, blend: Blend, hollow: bool, without: bool) -> Vec<usize> {
        let mut found: Vec<(f32, usize)> = self.built.groups.iter().enumerate().filter_map(|(i, g)| {
            let list = &self.built.list[g.start..g.end];
            let counts = blend == Blend::Opaque || (!hollow && !without && self.shines(g));
            (counts && list.par_iter().any(|i| i.left[0] < 1.0)).then(|| {
                let sum: Vec3 = list.iter().map(|i| Vec3::from(i.rows.map(|r| r[3]))).sum();
                (cam.forward.dot(sum / list.len() as f32), i)
            })
        }).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.into_iter().map(|f| f.1).collect()
    }

    fn shiny_copies(&self) -> usize {
        self.built.groups.iter().filter(|g| self.shines(g)).map(|g| g.end - g.start).sum()
    }

    /// Whether a draft would be much quicker than the real picture.
    pub fn is_slow(&self) -> bool {
        self.shiny_copies() > MANY_SHINY || (self.casts && self.built.list.len() > 3000)
    }

    /// Milliseconds that shadows, mirrors and glass would take in such a picture,
    /// going by the last one. Zero if there are none, or if nobody knows yet.
    pub fn ray_time(&self, o: &Options) -> f32 {
        let (time, pixels) = self.pace.get();
        // Measured: a quarter of the pixels takes half as long, as small triangles
        // cost much the same in any size.
        time * (o.width as f32 * o.height as f32 * if o.supersample { 4.0 } else { 1.0 } / pixels).sqrt()
    }

    /// Have the graphics card do this. Exports leave it alone for a moment when the
    /// window needs that.
    fn send(&self, enc: wgpu::CommandEncoder) -> wgpu::SubmissionIndex {
        let _turn = (!self.hurried).then(crate::export::turn);
        self.gpu.queue.submit([enc.finish()])
    }

    /// Sort everything into boxes, for mirrors and glass to look at.
    fn trace(&mut self) {
        if self.roots.is_empty() {
            self.boxes.clear();
            let mut all: Vec<u32> = Vec::new();
            for s in &self.slots {
                let (first, mesh) = (s.first_vertex as usize, s.mesh());
                let count = mesh.vertices.len();
                let around = |from: usize| -> Vec<Bounds> { self.corners[from..from + count].par_chunks(3).map(|t| Bounds::of(t.iter().copied())).collect() };
                let own = around(first);
                let (mut nodes, order) = bvh::build(&own, 2);
                let root = self.boxes.len() as u32;
                let melts = !mesh.target.is_empty();
                let then = if melts { bvh::refit(&nodes, &order, &around(first + count)) } else { vec![] };
                let far = nodes.len() as u32;
                // Leaves count from the start of their list, the rest from the start of all boxes.
                nodes.iter_mut().for_each(|n| n.a += if n.b > 0 { all.len() as u32 } else { root });
                self.boxes.extend(nodes);
                self.boxes.extend(then);
                self.roots.push((root, if melts { far } else { 0 }));
                all.extend(order.iter().map(|i| first as u32 / 3 + i));
            }
            self.rays[1].write(&self.gpu, bytemuck::cast_slice(&self.boxes));
            self.rays[3].write(&self.gpu, bytemuck::cast_slice(&all));
            self.traced = false;
        }
        if self.traced {
            return;
        }
        let mut found: Vec<(Bounds, Traced)> = Vec::with_capacity(self.built.list.len());
        for g in &self.built.groups {
            let (root, far) = self.roots[g.mesh];
            let of = |i: u32| (Vec3::from(self.boxes[i as usize].low), Vec3::from(self.boxes[i as usize].high));
            let (own, then) = (of(root), of(root + far));
            found.par_extend(self.built.list[g.start..g.end].par_iter().enumerate().filter_map(|(i, inst)| {
                let [x, y, z] = inst.rows.map(Vec4::from);
                let mut m = Mat4::from_cols(x, y, z, Vec4::W).transpose();
                // Dust is too fine to be seen here, so the copy fades with it.
                let whole = 1.0 - inst.burst[0];
                let (low, high) = (own.0.lerp(then.0, inst.accent[3]), own.1.lerp(then.1, inst.accent[3]));
                if whole < 1.0 {
                    let c = (low + high) * 0.5;
                    m = m * Mat4::from_translation(c) * Mat4::from_scale(Vec3::splat(whole.max(0.0))) * Mat4::from_translation(-c);
                }
                let into = glam::DMat4::from_cols_array(&m.to_cols_array().map(f64::from)).inverse().transpose();
                let into = [into.x_axis, into.y_axis, into.z_axis].map(|r| r.as_vec4());
                if !into.iter().all(|r| r.is_finite()) {
                    return None;
                }
                let corner = |k: usize| vec3([low.x, high.x][k & 1], [low.y, high.y][k >> 1 & 1], [low.z, high.z][k >> 2]);
                let around = Bounds::of((0..8).map(|k| m.transform_point3(corner(k))));
                Some((around, Traced { into: into.map(|r| r.to_array()), info: [root, (g.start + i) as u32, far, (inst.surface[0] < 0.0) as u32] }))
            }).collect::<Vec<_>>());
        }
        let boxes: Vec<Bounds> = found.par_iter().map(|f| f.0).collect();
        self.traced_shiny = found.iter().filter(|f| self.built.list[f.1.info[1] as usize].surface[0] >= 2.0).map(|f| f.0).collect();
        let (nodes, order) = bvh::build(&boxes, 1);
        let sorted: Vec<Traced> = order.par_iter().map(|i| found[*i as usize].1).collect();
        self.rays[0].write(&self.gpu, bytemuck::cast_slice(&nodes));
        self.rays[2].write(&self.gpu, bytemuck::cast_slice(&sorted));
        self.traced_size = nodes.first().map_or(1.0, |n| (Vec3::from(n.high) - Vec3::from(n.low)).length()).clamp(0.01, 1e4);
        self.traced_solid = self.built.list.par_iter().all(|i| i.surface[0] < 0.0 || (i.color[3] > 0.995 && i.left[0] > 0.995 && i.surface[0] < 4.0));
        self.traced = true;
    }

    /// Fill the order buffer with every triangle, farthest first.
    fn sort_triangles(&mut self, cam: &CameraFrame, all: bool) -> u32 {
        let mut keys: Vec<(f32, u32, u32)> = Vec::new();
        let f = cam.forward;
        for g in self.built.groups.iter().filter(|g| all || !self.shines(g)) {
            let slot = &self.slots[g.mesh];
            let first = slot.first_vertex as usize / 3;
            let count = slot.mesh().triangle_count();
            let centroids = &self.centroids[first..first + count];
            let melted = if slot.mesh().target.is_empty() { centroids } else { &self.centroids[first + count..first + 2 * count] };
            keys.par_extend(self.built.list[g.start..g.end].par_iter().enumerate().flat_map_iter(|(i, inst)| {
                let [x, y, z] = inst.rows.map(Vec4::from);
                let axis = x * f.x + y * f.y + z * f.z;
                centroids.iter().zip(melted).enumerate().map(move |(t, (c, m))| {
                    let c = c.lerp(*m, inst.accent[3]).extend(1.0);
                    let far = axis.dot(c);
                    let far = if inst.burst[0] > 0.0 { far + scatter::flight(inst, Vec3::new(x.dot(c), y.dot(c), z.dot(c)), (first + t) as u32).shift.dot(f) } else { far };
                    (far, (g.start + i) as u32, (first + t) as u32)
                })
            }));
        }
        keys.par_sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let order: Vec<[u32; 2]> = keys.par_iter().map(|k| [k.1, k.2]).collect();
        self.order.write(&self.gpu, bytemuck::cast_slice(&order));
        order.len() as u32
    }

    /// Bytes on the graphics card for drawing pictures of this size, about.
    pub fn picture_bytes(&self, o: &Options, blurred: bool, stereo: bool) -> u64 {
        let sums = if !blurred { 0 } else if stereo { 2 } else { 1 };
        self.bytes_for((o.width, o.height), if o.supersample { 2 } else { 1 }, sums)
    }

    /// The same for an export from so many pictures a frame, with all that comes
    /// on top, and whether it is drawn at double size.
    pub fn export_bytes(&self, p: &Project, o: &Options, pictures: usize) -> (u64, bool) {
        let fine = self.scale_of(o, pictures) == 2;
        let stereo = p.view.mode.is_stereo();
        let one = o.width as u64 * o.height as u64;
        let out = stereo_layout(&p.view, o.width, o.height, o.transparent).out;
        let shown = 4 * (one * if stereo { 2 } else { 1 } + if stereo { out.0 as u64 * out.1 as u64 } else { 0 });
        // Each level of the glow has a quarter of the one before.
        let glow = one * 8 / 3;
        (self.picture_bytes(&Options { supersample: fine, ..*o }, pictures > 1, stereo) + shown + glow, fine)
    }

    /// How much larger than asked for it is drawn, for smooth edges.
    fn scale_of(&self, o: &Options, pictures: usize) -> u32 {
        let (w, h) = (o.width, o.height);
        let fits = w.max(h) * 2 <= self.gpu.device.limits().max_texture_dimension_2d && w as u64 * h as u64 * 4 <= MAX_SCENE_PIXELS;
        if o.supersample && fits && pictures < 8 { 2 } else { 1 }
    }

    /// The same for what is there now.
    pub fn held_bytes(&self) -> u64 {
        self.targets.as_ref().map_or(0, |t| self.bytes_for(t.eye, t.scale, t.sums.len() as u64))
    }

    fn bytes_for(&self, (w, h): (u32, u32), scale: u32, sums: u64) -> u64 {
        let size = |f: wgpu::TextureFormat| f.block_copy_size(None).unwrap_or(4) as u64;
        // As in `update_targets`: colour and depth, the smooth picture, and the sums.
        let each = (size(HDR) + size(DEPTH)) * SAMPLES as u64 + size(HDR) + size(sum_format(&self.gpu.device)) * sums;
        w as u64 * h as u64 * (scale as u64).pow(2) * each
    }

    /// Give the memory for pictures back to the graphics card, at once.
    pub fn let_go(&mut self) {
        if self.targets.take().is_some() {
            // Should this fail, the memory comes back a little later.
            let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
    }

    fn update_targets(&mut self, eye: (u32, u32), scale: u32, out: Option<(u32, u32)>, bloom: bool, sums: usize) {
        let out_size = out.unwrap_or(eye);
        if let Some(t) = &self.targets
            && (t.eye, t.scale, t.out) == (eye, scale, out_size)
            && t.stereo.is_some() == out.is_some()
            && (!bloom || !t.bloom.is_empty())
            && t.sums.len() == sums
        {
            return;
        }
        // Old and new together may be too much for the graphics card.
        self.let_go();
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
            sums: (0..sums).map(|_| view(target(d, w, h, sum_format(d), 1))).collect(),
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
        self.expose(p, &[Sample { pose: pose.clone(), lens: Vec2::ZERO, within: Vec2::ZERO }], o)
    }

    /// The same with the blur the project asks for, from at most so many pictures.
    pub fn render_blurred(&mut self, p: &Project, pose: &Pose, o: &Options, most: usize) -> Result<Stats, String> {
        if !p.view.blur.is_on() {
            return self.render(p, pose, o);
        }
        self.expose(p, &samples(p, pose, (p.view.blur.samples.max(2) as usize).min(most.max(2))), o)
    }

    /// Put one frame together from all its pictures. The last one is what
    /// [`Self::placed`] and [`Self::parts`] then give.
    fn expose(&mut self, p: &Project, samples: &[Sample], o: &Options) -> Result<Stats, String> {
        let all = Unfolded::of(p);
        let samples: Vec<Sample> = samples.iter().map(|s| Sample { pose: all.pose(&s.pose), ..*s }).collect();
        let p = &*all.project;
        let pose = &samples.last().expect("at least one picture").pose;
        let blurred = samples.len() > 1;
        let (w, h) = (o.width.max(1), o.height.max(1));
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        let stereo = p.view.mode.is_stereo();
        let layout = stereo_layout(&p.view, w, h, o.transparent);
        if w.max(h).max(layout.out.0).max(layout.out.1) > max {
            return Err(format!("a {}x{} picture exceeds this graphics card's limit of {max} pixels per side", layout.out.0, layout.out.1));
        }
        // It has to come back to memory in one piece as well.
        let bytes = (layout.out.0 as u64 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64) * layout.out.1 as u64;
        if bytes > self.gpu.device.limits().max_buffer_size {
            return Err(format!("a {}x{} picture is too large for this graphics card", layout.out.0, layout.out.1));
        }
        let scale = self.scale_of(&Options { width: w, height: h, ..*o }, samples.len());

        self.update_meshes(p, o.quality, &ifs::requested_copies(p, pose));
        let m = &p.material;
        let eyes = if stereo { 2 } else { 1 };
        let glow = (m.glow + pose.flash).max(0.0);
        self.update_targets((w, h), scale, stereo.then_some(layout.out), glow > 0.0, if blurred { eyes } else { 0 });

        let translucent = m.alpha < 99.5;
        let blend = if m.additive { Blend::Add } else if translucent { Blend::Alpha } else { Blend::Opaque };
        let gpu = self.gpu.clone();
        let mut triangles = 0;
        let mut sorted = 0;
        let mut sorted_for = None;
        let mut waiting = std::collections::VecDeque::new();
        let mut preparing = false;
        // Known from the start, so that no fading has to wait for it.
        let (fades, mirrors) = (p.fades(), p.shines());
        for (number, sample) in samples.iter().enumerate() {
            let pose = &sample.pose;
            let moved = self.update_instances(p, pose);
            triangles = self.parts().iter().map(|(m, list, _)| m.triangle_count() * list.len()).sum::<usize>();
            let cam = CameraFrame::new(&pose.camera);

            let shiny = !m.hollow && self.built.groups.iter().any(|g| self.shines(g));
            // Light that adds up casts no shadows, and lines are too thin to.
            let cast = !m.hollow && !m.additive && m.shadows.on;
            let ground = m.ground.seen != GroundLook::None;
            // What else has to wait for the light.
            let shaded = !m.hollow && blend == Blend::Opaque && (cast || self.glowing > 0);
            // Likewise for mirrors that only come later.
            let ever = shiny || (!m.hollow && mirrors);
            let needed = [(ever || shaded, Traces::Depth, false), (ever, Traces::Shiny, cast), (shaded, Traces::Shaded, cast), (ground, Traces::Ground, cast), (fades && ever, Traces::FadingShiny, cast), (fades && shaded, Traces::FadingShaded, cast)];
            let needed: Vec<_> = needed.into_iter().filter(|n| n.0).map(|n| (n.1, n.2)).collect();
            // Those who wait may as well have them made side by side.
            preparing = !gpu.prepare(&needed) && self.hurried;
            let without = preparing || self.plain;
            let [shiny, cast, ground, shaded] = [shiny, cast, ground, shaded].map(|on| on && !without);
            if moved || sorted_for != Some(cam.forward) {
                sorted = if !m.hollow && blend == Blend::Alpha && triangles <= MAX_SORTED_TRIANGLES { self.sort_triangles(&cam, without) } else { 0 };
                sorted_for = Some(cam.forward);
            }

            let fading = self.fading(&cam, blend, m.hollow, without);
            let many = shiny && self.shiny_copies() > MANY_SHINY;
            self.casts = cast;
            if shiny || cast {
                self.trace();
            }
            // More than one ray for each light only makes edges soft.
            let rays = if m.shadows.softness <= 0.0 { 1.0 } else if o.draft { 3.0 } else if blurred { 2.0 } else { 12.0 };
            let corners = if m.shadows.corners <= 0.0 { 0.0 } else if o.draft { 3.0 } else if blurred { 2.0 } else { 6.0 };
            let height = (h * scale) as f32;
            let tubes = m.wire_style == WireStyle::Tubes;
            let rgb = |c: Rgb| c.map(|v| v as f32 / 255.0);
            let lit = m.lights.iter().filter(|l| l.enabled).count() as f32;
            let mut views = [Mat4::IDENTITY; 2];
            for (index, buffer) in self.scene.iter_mut().enumerate().take(eyes) {
                let side = if index == 0 { -1.0 } else { 1.0 };
                let view = if stereo { cam.offset(side * p.view.eye_separation * 0.5) } else { cam };
                let shift = if stereo && p.view.stereo_offaxis { side * p.view.stereo_window / 100.0 } else { 0.0 };
                // Through every part of the lens the sharp distance looks the same.
                let mut view = view;
                view.eye += view.right * sample.lens.x + view.up * sample.lens.y;
                let aspect = w as f32 / h as f32;
                let sharp = 1.0 / (view.tan_half * (pose.camera.distance * p.view.blur.focus).max(NEAR));
                let shift = vec2(shift, 0.0) + sample.lens * sharp * vec2(1.0 / aspect, 1.0) + sample.within * 2.0 / vec2((w * scale) as f32, height);
                let mut lights = [[[0.0; 4]; 2]; 4];
                for (slot, l) in lights.iter_mut().zip(&m.lights) {
                    *slot = [Vec3::from(l.position).extend(l.enabled as u32 as f32).to_array(), Vec3::from(rgb(l.color)).extend(0.0).to_array()];
                }
                views[index] = view.view_proj(aspect, shift);
                let uniform = SceneUniform {
                    view_proj: views[index].to_cols_array_2d(),
                    // And how often light is followed further.
                    eye: view.eye.extend(if o.draft && many { 5.0 } else { 14.0 }).to_array(),
                    // World size of half a pixel at unit depth.
                    forward: view.forward.extend(view.tan_half / height).to_array(),
                    raster: [(w * scale) as f32, height, (m.wire_thickness * 20.0 * height / 1080.0).max(scale as f32), tubes as u32 as f32],
                    surface: [m.ambient, m.diffuse, m.specular, 4.0 * 2f32.powf(m.gloss * 7.0)],
                    extra: [m.rim, p.view.fog, pose.camera.distance.max(0.1), m.ambient + 0.25 * lit * m.diffuse],
                    wire: [m.wire_thickness * 0.5, (!m.hollow) as u32 as f32, -2.5, m.additive as u32 as f32],
                    lights,
                    up: view.up.extend(view.tan_half).to_array(),
                    below: Vec3::from(rgb(p.view.background_color)).extend(m.surroundings).to_array(),
                    above: Vec3::from(rgb(if p.view.background_gradient { p.view.background_top } else { p.view.background_color })).extend(o.transparent as u32 as f32).to_array(),
                    casts: if cast { [m.shadows.strength, m.shadows.softness * 0.3, m.shadows.corners, self.traced_size * 0.15] } else { [0.0; 4] },
                    grain: [rays, corners, number as f32, self.traced_solid as u32 as f32],
                    ground: [m.ground.height, m.ground.size, m.ground.seen as u32 as f32, 0.0],
                    // Glow comes on top and would bleach it.
                    ground_color: (Vec3::from(rgb(m.ground.color)) / (1.0 + glow * 2.7)).extend(1.0).to_array(),
                    trails: [self.glowing as f32, 0.0, 0.0, 0.0],
                };
                buffer.write(&self.gpu, bytemuck::bytes_of(&uniform));
        }
            self.check_size()?;

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let t = self.targets.as_ref().expect("targets were just created");
        let (began, mut drawn, mut worst) = (Instant::now(), 0.0f32, 0.0f32);
        let area = w as f32 * h as f32 * (scale * scale) as f32;
        // For both eyes together.
        let pace = std::cell::RefCell::new(GlassPace::new(LEAST_GLASS));
        for eye in 0..eyes {
            let buffers = [&self.scene[eye], &self.instances, &self.vertices, &self.edges, &self.order];
            let entries: Vec<wgpu::BindGroupEntry> = buffers
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.buffer.as_entire_binding() })
                .collect();
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &gpu.scene_layout, entries: &entries });
            // Everything in one pass, or with mirrors and glass worked out in between.
            let start = |enc: &mut wgpu::CommandEncoder, begins: bool, ends: bool| {
                let store = if ends { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("scene"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &t.color,
                        depth_slice: None,
                        resolve_target: ends.then_some(&t.resolve),
                        ops: wgpu::Operations { load: if begins { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load }, store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations { load: if begins { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load }, store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                })
                .forget_lifetime()
            };
            let copies = |pass: &mut wgpu::RenderPass, shiny: bool| {
                for (_, g) in self.built.groups.iter().enumerate().filter(|(i, g)| (!m.hollow && !without && self.shines(g)) == shiny && !fading.contains(i)) {
                    let s = &self.slots[g.mesh];
                    pass.draw(s.first_vertex..s.first_vertex + s.mesh().vertices.len() as u32, g.start as u32..g.end as u32);
                }
            };
            let lines = |pass: &mut wgpu::RenderPass, g: &Group| {
                let s = &self.slots[g.mesh];
                pass.draw(s.first_edge * 6..(s.first_edge + s.mesh().edges.len() as u32) * 6, g.start as u32..g.end as u32);
            };
            let all_lines = |pass: &mut wgpu::RenderPass| {
                if m.hollow || m.edges {
                    pass.set_pipeline(&gpu.edge[blend as usize]);
                    self.built.groups.iter().enumerate().filter(|(i, _)| !fading.contains(i)).for_each(|(_, g)| lines(pass, g));
                }
            };
            let floor = |pass: &mut wgpu::RenderPass| {
                if p.view.show_floor {
                    pass.set_pipeline(&gpu.floor);
                    pass.draw(0..18 * 6, 0..1);
                }
            };
            // Each that fades hides its own inside but shows what is behind it, so
            // all else has to be there already.
            let fade = |pass: &mut wgpu::RenderPass, rays: Option<&wgpu::BindGroup>| {
                for g in fading.iter().map(|i| &self.built.groups[*i]) {
                    let s = &self.slots[g.mesh];
                    let faces = s.first_vertex..s.first_vertex + s.mesh().vertices.len() as u32;
                    let copies = g.start as u32..g.end as u32;
                    let bright = !m.hollow && !without && self.shines(g);
                    let rays = rays.filter(|_| bright || shaded);
                    if !m.hollow {
                        pass.set_bind_group(0, rays.unwrap_or(&group), &[]);
                        pass.set_pipeline(if rays.is_some() { gpu.traces(Traces::Depth, false) } else { &gpu.hidden[0] });
                        pass.draw(faces.clone(), copies.clone());
                        pass.set_pipeline(match rays {
                            None => &gpu.solid[Blend::Alpha as usize],
                            Some(_) => gpu.traces(if bright { Traces::FadingShiny } else { Traces::FadingShaded }, cast),
                        });
                        pass.draw(faces, copies);
                    }
                    if m.hollow || m.edges {
                        pass.set_bind_group(0, &group, &[]);
                        pass.set_pipeline(&gpu.hidden[1]);
                        lines(pass, g);
                        pass.set_pipeline(&gpu.edge[Blend::Alpha as usize]);
                        lines(pass, g);
                    }
                }
            };
            let light = shiny || shaded || ground;
            let mut pass = start(&mut enc, true, !light);
            pass.set_bind_group(0, &group, &[]);
            if light {
                if blend == Blend::Opaque && !shaded && !m.hollow {
                    pass.set_pipeline(&gpu.solid[0]);
                    copies(&mut pass, false);
                }
                let buffers = [(0, &self.scene[eye]), (1, &self.instances), (2, &self.vertices), (5, &self.rays[0]), (6, &self.rays[1]), (7, &self.rays[2]), (8, &self.rays[3]), (9, &self.glows)];
                let entries = buffers.map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.buffer.as_entire_binding() });
                let rays = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &gpu.ray_layout, entries: &entries });
                // First find out what is in front, as light costs a lot to follow.
                pass.set_bind_group(0, &rays, &[]);
                if shiny || shaded {
                    pass.set_pipeline(gpu.traces(Traces::Depth, false));
                }
                if shiny {
                    copies(&mut pass, true);
                }
                if shaded {
                    copies(&mut pass, false);
                }
                drop(pass);
                let (wide, high) = (w * scale, h * scale);
                let most = if many || (shaded && self.built.list.len() > 20_000) { SMALL_TILE } else { TILE };
                let scene = (triangles, [shiny, cast, ground, shaded], o.draft);
                let before = self.tile_for.replace(scene);
                if before != scene {
                    self.tile.set(self.tile.get().min(if o.draft { FIRST_TILE } else { FIRST_TILE / 2 }));
                    // Nobody knows how slow another glass is, so that starts with the least.
                    let like = before.1 == scene.1 && before.2 == scene.2 && before.0.max(triangles) * 2 <= before.0.min(triangles) * 3;
                    self.glass_tile.set(if like { (self.glass_tile.get() / 2).clamp(LEAST_GLASS, FIRST_TILE) } else { LEAST_GLASS });
                }
                let on_glass: Vec<[f32; 4]> = if shiny { self.traced_shiny.iter().map(|b| seen_in(&views[eye], b, wide as f32, high as f32)).collect() } else { vec![] };
                let glass = on_glass.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or_default();
                let glass_area = (glass[2] - glass[0]) * (glass[3] - glass[1]);
                // The copy nearest to the middle of all, where most of them overlap.
                let middle = |r: &[f32; 4]| vec2(r[0] + r[2], r[1] + r[3]) * 0.5;
                let focus = on_glass.iter().map(middle).min_by(|a, b| a.distance_squared(middle(&glass)).total_cmp(&b.distance_squared(middle(&glass))));
                let is_glass = |x: u32, y: u32, tile: u32| shiny && (x as f32) < glass[2] + 1.0 && (x + tile) as f32 > glass[0] - 1.0 && (y as f32) < glass[3] + 1.0 && (y + tile) as f32 > glass[1] - 1.0;
                // Begin there, to find out early how slow it can be.
                let nearest_last = |tiles: &mut [[u32; 3]]| {
                    if let Some(f) = focus {
                        let far = |t: &[u32; 3]| f.distance_squared(f.clamp(vec2(t[0] as f32, t[1] as f32), vec2((t[0] + t[2]) as f32, (t[1] + t[2]) as f32)));
                        tiles.sort_by(|a, b| far(b).total_cmp(&far(a)));
                    }
                };
                pace.borrow_mut().tile = self.glass_tile.get().min(most);
                // Tiles still to do, the next one last. Too large ones are cut in four.
                let mut left: Vec<[u32; 3]> = (0..high).step_by(most as usize).rev().flat_map(|y| (0..wide).step_by(most as usize).rev().map(move |x| [x, y, most])).collect();
                nearest_last(&mut left);
                let mut running = std::collections::VecDeque::new();
                let mut clock = Instant::now();
                let mut quick = 0;
                // One is always under way while the next is put together.
                let mut finish = |running: &mut std::collections::VecDeque<(wgpu::SubmissionIndex, f32, bool)>, most: usize| {
                    while running.len() > most
                        && let Some((index, pixels, of_glass)) = running.pop_front()
                    {
                        gpu.wait_for(index)?;
                        let took = clock.elapsed().as_secs_f32() * 1000.0;
                        clock = Instant::now();
                        drawn += pixels;
                        if of_glass {
                            pace.borrow_mut().took(took, pixels);
                            continue;
                        }
                        // Narrow ones at the border say little.
                        if pixels >= (LEAST_TILE * LEAST_TILE) as f32 {
                            worst = worst.max(took / pixels);
                        }
                        let now = self.tile.get();
                        quick = if took < 3.0 { quick + 1 } else { 0 };
                        if took > TILE_TIME * 1.3 {
                            self.tile.set((now / 2).max(LEAST_TILE));
                        } else if quick >= 8 && now < FIRST_TILE {
                            self.tile.set(now * 2);
                        }
                    }
                    Ok::<_, String>((began.elapsed().as_secs_f32() * 1000.0, drawn, worst))
                };
                while let Some([x, y, tile]) = left.pop() {
                    if x >= wide || y >= high {
                        continue;
                    }
                    let of_glass = is_glass(x, y, tile);
                    if tile > if of_glass { pace.borrow().tile } else { self.tile.get() } && tile >= 2 * if of_glass { LEAST_GLASS } else { LEAST_TILE } {
                        let half = tile / 2;
                        let mut parts = [[x + half, y + half, half], [x, y + half, half], [x + half, y, half], [x, y, half]];
                        nearest_last(&mut parts);
                        left.extend(parts);
                        continue;
                    }
                    let (across, down) = (tile.min(wide - x), tile.min(high - y));
                    let mut pass = start(&mut enc, false, false);
                    pass.set_scissor_rect(x, y, across, down);
                    pass.set_bind_group(0, &rays, &[]);
                    if shaded {
                        pass.set_pipeline(gpu.traces(Traces::Shaded, cast));
                        copies(&mut pass, false);
                    }
                    if shiny {
                        pass.set_pipeline(gpu.traces(Traces::Shiny, cast));
                        copies(&mut pass, true);
                    }
                    if ground {
                        pass.set_pipeline(gpu.traces(Traces::Ground, cast));
                        pass.draw(0..6, 0..1);
                    }
                    if !fading.is_empty() {
                        if blend == Blend::Opaque {
                            pass.set_bind_group(0, &group, &[]);
                            all_lines(&mut pass);
                            floor(&mut pass);
                        }
                        fade(&mut pass, Some(&rays));
                    }
                    drop(pass);
                    let index = self.send(std::mem::replace(&mut enc, gpu.device.create_command_encoder(&Default::default())));
                    running.push_back((index, (across * down) as f32, of_glass));
                    let (so_far, done, _) = finish(&mut running, 1)?;
                    let mut whole = so_far * area * eyes as f32 / done.max(1.0);
                    let mut known = true;
                    if shiny {
                        // The glass comes first and says little about the rest.
                        let g = pace.borrow();
                        let others = (so_far - g.time).max(0.0) / (done - g.pixels).max(1.0);
                        whole = (g.time / g.pixels.max(1.0) * glass_area + others * (area - glass_area).max(0.0)) * eyes as f32;
                        known = g.pixels > glass_area * 0.03 || so_far > self.patience * 0.5;
                    }
                    if so_far > 200.0 && known && whole.max(so_far) > self.patience {
                        finish(&mut running, 0)?;
                        self.pace.set((whole.max(so_far), area));
                        return Ok(Stats { too_slow: true, ..Stats::default() });
                    }
                }
                let (so_far, _, worst) = finish(&mut running, 0)?;
                if shiny {
                    self.glass_tile.set(pace.borrow().next(most));
                }
                if eye + 1 == eyes {
                    self.pace.set((so_far, area));
                    self.tile.set(next_tile(self.tile.get(), worst, most));
                }
                pass = start(&mut enc, false, true);
                pass.set_bind_group(0, &group, &[]);
            }
            // Under translucent forms, but blended over opaque depth.
            if blend != Blend::Opaque {
                floor(&mut pass);
            }
            if !m.hollow {
                if sorted > 0 {
                    pass.set_pipeline(&gpu.sorted);
                    pass.draw(0..sorted * 3, 0..1);
                } else if !(light && blend == Blend::Opaque) {
                    pass.set_pipeline(&gpu.solid[blend as usize]);
                    copies(&mut pass, false);
                }
            }
            let done = light && !fading.is_empty() && blend == Blend::Opaque;
            if !done {
                all_lines(&mut pass);
            }
            if blend == Blend::Opaque && !done {
                floor(&mut pass);
            }
            if !light {
                fade(&mut pass, None);
            }
            drop(pass);
            if blurred {
                let mut params = Params::default();
                params[0][0] = 1.0 / samples.len() as f32;
                self.post_pass(&mut enc, &gpu.sum, &t.resolve, &gpu.blank, params, &t.sums[eye], number > 0);
            } else {
                self.develop(&mut enc, p, glow, o, eye, &t.resolve);
            }
        }
        if !(shiny || shaded || ground || without) {
            self.pace.set((0.0, 1.0));
        }
        waiting.push_back(self.send(enc));
        while waiting.len() > WAITING
            && let Some(index) = waiting.pop_front()
        {
            // Or hundreds of pictures would pile up in memory.
            gpu.wait_for(index)?;
        }
        }

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let t = self.targets.as_ref().expect("targets were just created");
        for (eye, sum) in t.sums.iter().enumerate() {
            self.develop(&mut enc, p, glow, o, eye, sum);
        }
        if let Some(out) = &t.stereo {
            let [l, r] = [0, 1].map(|i| t.eyes[i].create_view(&Default::default()));
            self.post_pass(&mut enc, &gpu.stereo, &l, &r, layout.params, &out.create_view(&Default::default()), false);
        }
        self.send(enc);
        self.is_stereo = stereo;
        Ok(Stats {
            instances: self.built.list.len(),
            triangles,
            limited: self.built.limited,
            mesh_error: self.slots.iter().find_map(|s| s.error.clone()),
            preparing,
            too_slow: false,
        })
    }

    /// Add glow and background to the light an eye has gathered.
    fn develop(&self, enc: &mut wgpu::CommandEncoder, p: &Project, glow: f32, o: &Options, eye: usize, light: &wgpu::TextureView) {
        let gpu = &self.gpu;
        let rgb = |c: Rgb| c.map(|v| v as f32 / 255.0);
        let t = self.targets.as_ref().expect("targets were just created");
        if glow > 0.0 {
            let mut from = light;
            for level in &t.bloom {
                self.post_pass(enc, &gpu.down, from, &gpu.blank, Params::default(), level, false);
                from = level;
            }
            for i in (1..t.bloom.len()).rev() {
                self.post_pass(enc, &gpu.up, &t.bloom[i], &gpu.blank, Params::default(), &t.bloom[i - 1], true);
            }
        }
        let v = &p.view;
        let bottom = Vec3::from(rgb(v.background_color));
        let top = if v.background_gradient { Vec3::from(rgb(v.background_top)) } else { bottom };
        let mut params = Params::default();
        params[0] = bottom.extend(glow * 0.45).to_array();
        params[1] = top.extend((v.background_gradient || glow > 0.0) as u32 as f32).to_array();
        params[2][0] = o.transparent as u32 as f32;
        let bloom = t.bloom.first().unwrap_or(&gpu.blank);
        let to = t.eyes[eye].create_view(&Default::default());
        self.post_pass(enc, &gpu.finish, light, bloom, params, &to, false);
    }

    /// Say so if the scene needs more than the graphics card can take in one
    /// piece, instead of asking it to. Everything is then sent anew next time.
    fn check_size(&mut self) -> Result<(), String> {
        let all = [&mut self.vertices, &mut self.edges, &mut self.instances, &mut self.order, &mut self.glows].into_iter().chain(&mut self.rays);
        let Some(most) = all.filter_map(|b| b.refused.take()).max() else { return Ok(()) };
        self.slots.clear();
        self.roots.clear();
        self.built.groups.clear();
        self.built.list.clear();
        self.built_key = None;
        self.traced = false;
        let limit = self.gpu.device.limits().max_storage_buffer_binding_size;
        Err(format!("this scene is too heavy for the graphics card: one part has {} MB and the limit is {} MB. Use smaller meshes, less mesh detail or fewer copies", most.div_ceil(1 << 20), limit >> 20))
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
        let index = self.send(enc);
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
        self.gpu.wait_for(self.index)?;
        self.rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let mapped = self.buffer.get_mapped_range(..).map_err(|e| format!("{e:?}"))?;
        let row = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(row * self.height as usize);
        for line in mapped.chunks(self.stride as usize) {
            rgba.extend_from_slice(&line[..row]);
        }
        for px in rgba.as_chunks_mut::<4>().0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_never_outgrow_what_can_be_bound() {
        let limit = 128 << 20;
        assert_eq!(room_for(1000, limit), Some(1280));
        assert_eq!(room_for(limit, limit), Some(limit));
        // Two models of 750 000 triangles, which are fine one by one.
        let model = 750_000 * 3 * size_of::<mesh::Vertex>() as u64;
        assert!(room_for(model, limit).is_some_and(|r| (model..=limit).contains(&r)));
        assert_eq!(room_for(2 * model, limit), None);
        assert_eq!(room_for(limit + 1, limit), None);
    }

    #[test]
    fn tiles_suit_the_graphics_card() {
        // A GeForce GT 710 took 244 ms for a tile of 128, a fast card next to nothing.
        assert_eq!(next_tile(128, 244.0 / 128f32.powi(2), TILE), 128);
        assert_eq!(next_tile(128, 0.0, TILE), 256);
        assert_eq!(next_tile(512, 0.0, TILE), 512);
        assert_eq!(next_tile(192, 0.0, SMALL_TILE), SMALL_TILE);
        assert_eq!(next_tile(128, 1.0, TILE), 16);
        assert_eq!(next_tile(128, 1e6, TILE), LEAST_TILE);
    }

    #[test]
    fn no_tile_on_glass_keeps_the_card_busy_for_long() {
        // Milliseconds that pixels take, with the slow part after so many quick tiles.
        let longest = |quick: f32, slow: f32, after: u32| {
            let (mut g, mut worst) = (GlassPace::new(LEAST_GLASS), 0.0f32);
            for i in 0..200 {
                let pixels = (g.tile * g.tile) as f32;
                let time = 0.5 + pixels * if i < after { quick } else { slow };
                worst = worst.max(time);
                g.took(time, pixels);
            }
            (worst, g.tile, g.next(TILE))
        };
        // Forty glass words over each other, with shadows, took a GeForce GT 710 40 ms.
        for after in [0, 1, 7, 8] {
            let (worst, tile, next) = longest(0.001, 40.0, after);
            assert!(worst < 700.0 && tile == LEAST_GLASS && next <= 2 * LEAST_GLASS, "{after}: {worst} {tile} {next}");
        }
        // Light work soon gets large ones, and one tile that was held up changes little.
        assert_eq!(longest(0.0001, 0.0001, 0).1, FIRST_TILE);
        let mut g = GlassPace::new(64);
        [1.0, 1.0, 900.0, 1.0].into_iter().for_each(|t| g.took(t, 4096.0));
        assert!(g.next(TILE) >= 16, "{}", g.next(TILE));
        (0..60).for_each(|_| g.took(1.0, (g.tile * g.tile) as f32));
        assert_eq!(g.tile, FIRST_TILE);
    }

    #[test]
    fn what_is_seen_where() {
        let cam = CameraFrame::new(&Camera { elevation: 0.0, azimuth: -90.0, distance: 10.0, fov: 90.0, center_x: 0.0, center_y: 0.0, center_z: 0.0 });
        let view = cam.view_proj(1.0, Vec2::ZERO);
        let around = |c: Vec3| seen_in(&view, &Bounds { low: c - 0.01, high: c + 0.01 }, 200.0, 200.0);
        let [l, t, r, b] = around(vec3(5.0, 0.0, 5.0));
        assert!(l > 148.0 && r < 152.0 && t > 48.0 && b < 52.0, "{l} {t} {r} {b}");
        // Behind the camera or around it.
        assert_eq!(around(vec3(0.0, -20.0, 0.0)), [0.0, 0.0, 200.0, 200.0]);
    }
}
