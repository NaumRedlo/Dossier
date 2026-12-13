use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::shader::{self, Viewport};
use iced::{mouse, wgpu, Element, Length, Rectangle};

const FORGOTTEN_AFTER: u64 = 120;
const MAX_REELS: usize = 64;
const MAX_REEL_BYTES: u64 = 128 * 1024 * 1024;

static NEXT: AtomicU64 = AtomicU64::new(1);

fn next() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub fn reel() -> u64 {
    next()
}

#[derive(Clone)]
enum Pixels {
    Owned(Arc<Vec<u8>>),
    Shared(iced::widget::image::Handle),
}

impl Pixels {
    fn as_slice(&self) -> &[u8] {
        match self {
            Pixels::Owned(bytes) => bytes.as_slice(),
            Pixels::Shared(iced::widget::image::Handle::Rgba { pixels, .. }) => pixels.as_ref(),
            Pixels::Shared(_) => &[],
        }
    }
}

#[derive(Clone)]
pub struct Frame {
    reel: u64,
    number: u64,
    width: u32,
    height: u32,
    pixels: Pixels,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame({} of reel {}, {}×{})", self.number, self.reel, self.width, self.height)
    }
}

impl Frame {
    pub fn new(reel: u64, width: u32, height: u32, pixels: Vec<u8>) -> Self {
        debug_assert_eq!(pixels.len(), (width * height * 4) as usize);
        Frame { reel, number: next(), width, height, pixels: Pixels::Owned(Arc::new(pixels)) }
    }

    pub fn bytes(&self) -> usize {
        self.pixels.as_slice().len()
    }

    pub fn still(&self) -> iced::widget::image::Handle {
        match &self.pixels {
            Pixels::Owned(bytes) => iced::widget::image::Handle::from_rgba(self.width, self.height, bytes.as_ref().clone()),
            Pixels::Shared(handle) => handle.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    Cover,
    Contain,
}

pub fn show<'a, Message: 'a>(frame: &Frame, fit: Fit, opacity: f32) -> Element<'a, Message> {
    show_rounded(frame, fit, opacity, 0.0)
}

pub fn show_rounded<'a, Message: 'a>(frame: &Frame, fit: Fit, opacity: f32, radius: f32) -> Element<'a, Message> {
    shader::Shader::new(Showing { frame: frame.clone(), fit, opacity, radius: radius.max(0.0), shade: None, sheen: 0.0 }).width(Length::Fill).height(Length::Fill).into()
}

pub fn show_rounded_right<'a, Message: 'a>(frame: &Frame, fit: Fit, opacity: f32, radius: f32) -> Element<'a, Message> {
    shader::Shader::new(Showing { frame: frame.clone(), fit, opacity, radius: -radius.abs(), shade: None, sheen: 0.0 }).width(Length::Fill).height(Length::Fill).into()
}

pub fn show_cover<'a, Message: 'a>(frame: &Frame, opacity: f32, radius: f32, shade: iced::Color, floor: f32) -> Element<'a, Message> {
    shader::Shader::new(Showing { frame: frame.clone(), fit: Fit::Cover, opacity, radius: -radius.abs(), shade: Some((shade, floor)), sheen: 0.0 }).width(Length::Fill).height(Length::Fill).into()
}

pub(crate) fn sheen<'a, Message: 'a>(frame: Frame, size: f32, opacity: f32, amount: f32) -> Element<'a, Message> {
    shader::Shader::new(Showing { frame, fit: Fit::Contain, opacity, radius: 0.0, shade: None, sheen: amount })
        .width(size)
        .height(size)
        .into()
}

impl Frame {
    pub fn of_handle(reel: u64, handle: &iced::widget::image::Handle) -> Option<Frame> {
        match handle {
            iced::widget::image::Handle::Rgba { width, height, .. } => Some(Frame { reel, number: next(), width: *width, height: *height, pixels: Pixels::Shared(handle.clone()) }),
            _ => None,
        }
    }
}

struct Showing {
    frame: Frame,
    fit: Fit,
    opacity: f32,
    radius: f32,
    shade: Option<(iced::Color, f32)>,
    sheen: f32,
}

#[derive(Default)]
struct SheenClock {
    arrival: crate::media::Arrival<u64>,
    start: Option<Instant>,
    phase: f32,
}

impl<Message> shader::Program<Message> for Showing {
    type State = SheenClock;
    type Primitive = Shown;

    fn update(&self, state: &mut SheenClock, event: &iced::Event, _: Rectangle, _: mouse::Cursor) -> Option<shader::Action<Message>> {
        if self.opacity <= 0.001 {
            return None;
        }
        let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event else {
            return None;
        };
        let entering = state.arrival.tick(self.frame.reel, *now);
        if self.sheen == 0.0 {
            return entering.then(shader::Action::request_redraw);
        }
        let start = *state.start.get_or_insert(*now);
        let elapsed = now.saturating_duration_since(start).as_secs_f64();
        state.phase = (elapsed / 0.8).fract() as f32;
        if entering {
            Some(shader::Action::request_redraw())
        } else {
            Some(shader::Action::request_redraw_at(*now + Duration::from_millis(33)))
        }
    }

    fn draw(&self, state: &SheenClock, _cursor: mouse::Cursor, _bounds: Rectangle) -> Shown {
        Shown { frame: self.frame.clone(), fit: self.fit, opacity: self.opacity.clamp(0.0, 1.0) * state.arrival.alpha(), radius: self.radius, shade: self.shade, sheen: [state.phase, self.sheen], turn: next() }
    }
}

#[derive(Debug)]
pub struct Shown {
    frame: Frame,
    fit: Fit,
    opacity: f32,
    radius: f32,
    shade: Option<(iced::Color, f32)>,
    sheen: [f32; 2],
    turn: u64,
}

fn placed(fit: Fit, bounds: (f32, f32), image: (f32, f32)) -> ([f32; 4], [f32; 4]) {
    let (bw, bh) = (bounds.0.max(1.0), bounds.1.max(1.0));
    let (iw, ih) = (image.0.max(1.0), image.1.max(1.0));
    match fit {
        Fit::Cover => {
            let scale = (bw / iw).max(bh / ih);
            let (seen_x, seen_y) = ((bw / (iw * scale)).min(1.0), (bh / (ih * scale)).min(1.0));
            ([0.0, 0.0, 1.0, 1.0], [(1.0 - seen_x) / 2.0, (1.0 - seen_y) / 2.0, seen_x, seen_y])
        }
        Fit::Contain => {
            let scale = (bw / iw).min(bh / ih);
            let (wide, high) = ((iw * scale / bw).min(1.0), (ih * scale / bh).min(1.0));
            ([(1.0 - wide) / 2.0, (1.0 - high) / 2.0, wide, high], [0.0, 0.0, 1.0, 1.0])
        }
    }
}

impl shader::Primitive for Shown {
    type Pipeline = Projector;

    fn prepare(&self, pipeline: &mut Projector, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        let (dest, uv) = placed(self.fit, (bounds.width, bounds.height), (self.frame.width as f32, self.frame.height as f32));
        let scale = viewport.scale_factor() as f32;
        let shape = [self.radius * scale, bounds.width * dest[2] * scale, bounds.height * dest[3] * scale];
        pipeline.load(device, queue, &self.frame);
        let linear = pipeline.texels.is_srgb();
        let channel = |c: f32| if linear { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } } else { c };
        let shade = self.shade.map_or([0.0; 4], |(c, floor)| [channel(c.r), channel(c.g), channel(c.b), floor.max(0.01)]);
        pipeline.place(device, queue, self.frame.reel, self.turn, dest, uv, self.opacity, shape, shade, self.sheen);
    }

    fn draw(&self, pipeline: &Projector, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(reel) = pipeline.reels.get(&self.frame.reel) else {
            return true;
        };
        render_pass.set_pipeline(&pipeline.pipeline);
        let Some((_, bind_group)) = reel.slots.get(&self.turn).and_then(|slot| reel.uses.get(*slot)) else {
            return true;
        };
        render_pass.set_bind_group(0, bind_group, &[]);
        render_pass.draw(0..4, 0..1);
        true
    }
}

struct Reel {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    uses: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    used: usize,
    used_at: u64,
    slots: HashMap<u64, usize>,
    size: (u32, u32),
    number: u64,
    seen: u64,
}

pub struct Projector {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    texels: wgpu::TextureFormat,
    reels: HashMap<u64, Reel>,
    tick: u64,
}

const SHADER: &str = "
struct Place {
    dest: vec4<f32>,
    uv: vec4<f32>,
    look: vec4<f32>,
    shade: vec4<f32>,
    sheen: vec4<f32>,
};

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var soft: sampler;
@group(0) @binding(2) var<uniform> place: Place;

struct Out {
    @builtin(position) at: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    let spot = place.dest.xy + corner * place.dest.zw;
    var out: Out;
    out.at = vec4<f32>(spot.x * 2.0 - 1.0, 1.0 - spot.y * 2.0, 0.0, 1.0);
    out.uv = place.uv.xy + corner * place.uv.zw;
    out.local = corner;
    return out;
}

@fragment
fn fs(input: Out) -> @location(0) vec4<f32> {
    let colour = textureSample(picture, soft, input.uv);
    let size = place.look.zw;
    let right_only = place.look.y < 0.0 && input.local.x < 0.5;
    let radius = select(min(abs(place.look.y), min(size.x, size.y) * 0.5), 0.0, right_only);
    let half = size * 0.5;
    let away = abs(input.local * size - half) - (half - vec2<f32>(radius, radius));
    let edge = length(max(away, vec2<f32>(0.0, 0.0))) - radius;
    let inside = select(1.0, clamp(0.5 - edge, 0.0, 1.0), radius > 0.0);
    let t = clamp(input.local.x, 0.0, 1.0);
    let darkness = select(0.0, mix(0.94, place.shade.w, smoothstep(0.15, 1.0, t)), place.shade.w > 0.0);
    let kept = pow(1.0 - darkness, 2.2);
    var face = colour.rgb;
    if place.sheen.y > 0.0 {
        let diagonal = dot(input.local - vec2<f32>(0.5), vec2<f32>(0.866, 0.5));
        let centre = mix(-0.99, 0.99, place.sheen.x);
        let amount = (1.0 - smoothstep(0.02, 0.30, abs(diagonal - centre))) * place.sheen.y;
        face = mix(face, vec3<f32>(1.0), amount);
    }
    return vec4<f32>(face, colour.a * place.look.x * inside * kept);
}
";

impl shader::Pipeline for Projector {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dossier film"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dossier film"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dossier film"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dossier film"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dossier film"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let texels = if format.is_srgb() { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        Projector { pipeline, layout, sampler, texels, reels: HashMap::new(), tick: 0 }
    }

    fn trim(&mut self) {
        let shown = self.tick;
        self.tick += 1;
        let tick = self.tick;
        self.reels.retain(|_, reel| tick.saturating_sub(reel.seen) < FORGOTTEN_AFTER);
        let mut cached_bytes: u64 = self.reels.values().map(|reel| {
            u64::from(reel.size.0).saturating_mul(u64::from(reel.size.1)).saturating_mul(4)
        }).sum();
        while self.reels.len() > MAX_REELS || cached_bytes > MAX_REEL_BYTES {
            let oldest = self.reels.iter().filter(|(_, reel)| reel.seen < shown).min_by_key(|(_, reel)| reel.seen).map(|(&key, reel)| {
                (key, u64::from(reel.size.0).saturating_mul(u64::from(reel.size.1)).saturating_mul(4))
            });
            let Some((key, bytes)) = oldest else { break; };
            self.reels.remove(&key);
            cached_bytes = cached_bytes.saturating_sub(bytes);
        }
    }
}

impl Projector {
    fn load(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame) {
        let size = (frame.width.max(1), frame.height.max(1));
        let fits = self.reels.get(&frame.reel).is_some_and(|reel| reel.size == size);
        if !fits {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dossier film"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.texels,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.reels.insert(frame.reel, Reel { texture, view, uses: Vec::new(), used: 0, used_at: self.tick, slots: HashMap::new(), size, number: 0, seen: self.tick });
        }
        let Some(reel) = self.reels.get_mut(&frame.reel) else {
            return;
        };
        reel.seen = self.tick;
        if reel.number == frame.number {
            return;
        }
        reel.number = frame.number;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &reel.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            frame.pixels.as_slice(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.0), rows_per_image: Some(size.1) },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
    }

    fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, reel: u64, turn: u64, dest: [f32; 4], uv: [f32; 4], opacity: f32, shape: [f32; 3], shade: [f32; 4], sheen: [f32; 2]) {
        let tick = self.tick;
        let Some(reel) = self.reels.get_mut(&reel) else {
            return;
        };
        if reel.used_at != tick {
            reel.used_at = tick;
            reel.used = 0;
            reel.slots.clear();
        }
        if reel.uses.len() <= reel.used {
            let place = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dossier film"),
                size: std::mem::size_of::<[f32; 20]>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dossier film"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&reel.view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: place.as_entire_binding() },
                ],
            });
            reel.uses.push((place, bind_group));
        }
        let values = [dest, uv, [opacity, shape[0], shape[1], shape[2]], shade, [sheen[0], sheen[1], 0.0, 0.0]];
        let bytes: Vec<u8> = values.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        queue.write_buffer(&reel.uses[reel.used].0, 0, &bytes);
        reel.slots.insert(turn, reel.used);
        reel.used += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shader::Program;

    #[test]
    fn the_sheen_repeats_while_other_pictures_need_no_redraw() {
        let mut picture = Showing {
            frame: Frame::new(reel(), 1, 1, vec![0; 4]),
            fit: Fit::Contain,
            opacity: 1.0,
            radius: 0.0,
            shade: None,
            sheen: 0.2,
        };
        let start = Instant::now();
        let redraw = |picture: &Showing, clock: &mut SheenClock, millis| {
            let event = iced::Event::Window(iced::window::Event::RedrawRequested(start + Duration::from_millis(millis)));
            let action: Option<shader::Action<()>> = picture.update(clock, &event, Rectangle::default(), mouse::Cursor::Unavailable);
            action.is_some()
        };
        let mut clock = SheenClock::default();
        assert!(redraw(&picture, &mut clock, 0));
        assert!(redraw(&picture, &mut clock, 400));
        assert_eq!(clock.phase, 0.5);
        assert!(redraw(&picture, &mut clock, 1200));
        assert_eq!(clock.phase, 0.5);

        picture.opacity = 0.0;
        assert!(!redraw(&picture, &mut clock, 1300));
        picture.opacity = 1.0;
        picture.sheen = 0.0;
        assert!(!redraw(&picture, &mut clock, 1400));
    }

    #[test]
    fn replacing_video_frames_does_not_restart_the_entrance() {
        let id = reel();
        let mut clock = SheenClock::default();
        let mut picture = Showing { frame: Frame::new(id, 1, 1, vec![255;4]), fit: Fit::Contain, opacity: 1., radius: 0., shade: None, sheen: 0. };
        let start = Instant::now();
        for (ms, expected) in [(0, 0.), (90, 0.75), (200, 1.)] {
            picture.frame = Frame::new(id, 1, 1, vec![255;4]);
            let event = iced::Event::Window(iced::window::Event::RedrawRequested(start + Duration::from_millis(ms)));
            let action: Option<shader::Action<()>> = picture.update(&mut clock, &event, Rectangle::default(), mouse::Cursor::Unavailable);
            assert_eq!(action.is_some(), ms < 180);
            assert!((clock.arrival.alpha()-expected).abs()<0.001);
        }
    }

    #[test]
    fn the_shader_is_wgsl_the_device_accepts() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("the shader validates");
    }

    #[test]
    fn a_cover_fills_the_box_and_crops_the_long_side_evenly() {
        let (dest, uv) = placed(Fit::Cover, (1000.0, 1000.0), (960.0, 540.0));
        assert_eq!(dest, [0.0, 0.0, 1.0, 1.0]);
        assert!((uv[3] - 1.0).abs() < 1e-6, "the short side is shown whole");
        assert!((uv[2] - 0.5625).abs() < 1e-4, "a square shows 540/960 of a wide frame's width");
        assert!((uv[0] - (1.0 - uv[2]) / 2.0).abs() < 1e-6, "the crop is centred");
    }

    #[test]
    fn a_contained_frame_shows_whole_and_centred() {
        let (dest, uv) = placed(Fit::Contain, (1000.0, 1000.0), (960.0, 540.0));
        assert_eq!(uv, [0.0, 0.0, 1.0, 1.0]);
        assert!((dest[2] - 1.0).abs() < 1e-6);
        assert!((dest[3] - 0.5625).abs() < 1e-4);
        assert!((dest[1] - (1.0 - dest[3]) / 2.0).abs() < 1e-6);
    }

    #[cfg(feature = "gpu-tests")]
    fn drawn(page: Element<'_, ()>, wide: f32, high: f32, frames: usize) -> image::RgbaImage {
        let mut ui = iced_test::Simulator::with_size(crate::settings(), iced::Size::new(wide, high), page);
        // These assertions compare fully visible pixels after the entrance.
        ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(Instant::now() - Duration::from_millis(250)))]);
        let stem = std::env::temp_dir().join(format!("dossier-film-{}-{}", std::process::id(), next()));
        for _ in 1..frames {
            let _ = ui.snapshot(&crate::theme::theme()).unwrap();
        }
        ui.snapshot(&crate::theme::theme()).unwrap().matches_image(&stem).unwrap();
        image::open(crate::gallery::written_as(&stem)).unwrap().to_rgba8()
    }

    #[cfg(feature = "gpu-tests")]
    fn black<'a>(inside: impl Into<Element<'a, ()>>, wide: f32, high: f32) -> Element<'a, ()> {
        iced::widget::container(inside).width(wide).height(high).style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(iced::Color::BLACK)),
            ..iced::widget::container::Style::default()
        }).into()
    }

    #[cfg(feature = "gpu-tests")]
    fn light(picture: &image::RgbaImage, wide: f32, x: f32, y: f32) -> u32 {
        let scale = picture.width() as f32 / wide;
        let p = picture.get_pixel((x * scale) as u32, (y * scale) as u32).0;
        u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn one_frame_shown_twice_in_a_frame_draws_in_both_places() {
        let frame = Frame::new(reel(), 2, 2, vec![255; 16]);
        let cell = |frame: &Frame| -> Element<'_, ()> { iced::widget::container(show(frame, Fit::Cover, 1.0)).width(100).height(100).into() };
        let page = black(iced::widget::row![cell(&frame), iced::widget::Space::new().width(40), cell(&frame)], 240.0, 100.0);
        let picture = drawn(page, 240.0, 100.0, 2);
        assert!(light(&picture, 240.0, 50.0, 50.0) > 600, "the first copy is drawn");
        assert!(light(&picture, 240.0, 190.0, 50.0) > 600, "the second copy is drawn");
        assert!(light(&picture, 240.0, 120.0, 50.0) < 60, "nothing between them");
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn more_reels_on_screen_than_the_cache_keeps_still_all_draw() {
        let count = MAX_REELS + 8;
        let frames: Vec<Frame> = (0..count).map(|_| Frame::new(reel(), 2, 2, vec![255; 16])).collect();
        let mut rows = iced::widget::column![];
        for line in frames.chunks(12) {
            let mut cells = iced::widget::row![];
            for frame in line {
                cells = cells.push(iced::widget::container(show(frame, Fit::Cover, 1.0)).width(20).height(20));
            }
            rows = rows.push(cells);
        }
        let picture = drawn(black(rows, 240.0, 140.0), 240.0, 140.0, 3);
        for at in 0..count {
            let (x, y) = ((at % 12) as f32 * 20.0 + 10.0, (at / 12) as f32 * 20.0 + 10.0);
            assert!(light(&picture, 240.0, x, y) > 600, "reel {at} is drawn");
        }
    }

    #[test]
    fn every_frame_is_its_own_and_a_reel_keeps_its_name() {
        let reel = reel();
        let a = Frame::new(reel, 2, 1, vec![0; 8]);
        let b = Frame::new(reel, 2, 1, vec![255; 8]);
        assert_ne!(a.number, b.number);
        assert_eq!(a.reel, b.reel);
        assert_ne!(reel, super::reel());
    }
}
