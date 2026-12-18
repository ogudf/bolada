//! Renderizador 2D sobre wgpu (Vulkan, DirectX 12, Metal, OpenGL, WebGL2).
//! As funções `draw_*` acumulam triângulos; `Gpu::render` envia tudo de uma vez.
use crate::base::*;
use crate::game::{H, W};
use font8x8::UnicodeFonts;
use std::cell::RefCell;
use std::f32::consts::TAU;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pos: [f32; 2],
    color: [f32; 4],
    uv: [f32; 2],
}

const CELL: u32 = 10;
const ATLAS: u32 = CELL * 16;
/// Texel branco (célula 0) usado pelas formas lisas.
const SOLID: [f32; 2] = [4.0, 4.0];

#[derive(Default)]
struct Canvas {
    verts: Vec<Vertex>,
    jitter: Vec2,
}
thread_local!(static CANVAS: RefCell<Canvas> = RefCell::default());

/// Deslocamento da câmera (tremor) para os próximos desenhos.
pub fn set_jitter(j: Vec2) {
    CANVAS.with_borrow_mut(|c| c.jitter = j);
}

fn tri(p: [Vec2; 3], uv: [[f32; 2]; 3], c: Color) {
    CANVAS.with_borrow_mut(|cv| {
        for i in 0..3 {
            let q = p[i] - cv.jitter;
            cv.verts.push(Vertex {
                pos: [q.x / W * 2.0 - 1.0, 1.0 - q.y / H * 2.0],
                color: [c.r, c.g, c.b, c.a],
                uv: uv[i],
            });
        }
    });
}

pub fn draw_triangle(a: Vec2, b: Vec2, c: Vec2, color: Color) {
    tri([a, b, c], [SOLID; 3], color);
}
fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}
pub fn draw_rectangle(x: f32, y: f32, w: f32, h: f32, c: Color) {
    quad(vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h), c);
}
pub fn draw_rectangle_lines(x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
    let t = t / 2.0;
    draw_rectangle(x, y, w, t, c);
    draw_rectangle(x, y + h - t, w, t, c);
    draw_rectangle(x, y + t, t, h - 2.0 * t, c);
    draw_rectangle(x + w - t, y + t, t, h - 2.0 * t, c);
}
pub fn draw_line(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    let (a, b) = (vec2(x1, y1), vec2(x2, y2));
    let n = (b - a).normalize_or_zero().perp() * t / 2.0;
    quad(a + n, b + n, b - n, a - n, c);
}
fn segments(r: f32) -> u32 {
    (r as u32).clamp(8, 48)
}
pub fn draw_poly(x: f32, y: f32, sides: u32, r: f32, rot: f32, c: Color) {
    let p = vec2(x, y);
    let at = |i: u32| p + Vec2::from_angle(rot.to_radians() + i as f32 / sides as f32 * TAU) * r;
    for i in 0..sides {
        draw_triangle(p, at(i), at(i + 1), c);
    }
}
pub fn draw_poly_lines(x: f32, y: f32, sides: u32, r: f32, rot: f32, t: f32, c: Color) {
    let p = vec2(x, y);
    let at = |i: u32, r: f32| p + Vec2::from_angle(rot.to_radians() + i as f32 / sides as f32 * TAU) * r;
    for i in 0..sides {
        quad(at(i, r), at(i + 1, r), at(i + 1, r - t), at(i, r - t), c);
    }
}
pub fn draw_circle(x: f32, y: f32, r: f32, c: Color) {
    draw_poly(x, y, segments(r), r, 0.0, c);
}
pub fn draw_circle_lines(x: f32, y: f32, r: f32, t: f32, c: Color) {
    draw_poly_lines(x, y, segments(r), r + t / 2.0, 0.0, t, c);
}

/// Largura de cada letra: a fonte é monoespaçada, meia altura nominal.
fn advance(size: f32) -> f32 {
    size * 0.5
}
pub struct TextSize {
    pub width: f32,
}
pub fn measure_text(text: &str, size: f32) -> TextSize {
    TextSize { width: text.chars().count() as f32 * advance(size) }
}
/// `y` é a linha de base.
pub fn draw_text(text: &str, x: f32, y: f32, size: f32, c: Color) {
    let (w, h) = (advance(size), size * 0.62);
    for (i, ch) in text.chars().enumerate() {
        let code = ch as u32;
        if code >= 256 || ch == ' ' {
            continue;
        }
        let (u, v) = (((code % 16) * CELL + 1) as f32, ((code / 16) * CELL + 1) as f32);
        let p = vec2(x + i as f32 * w, y - h * 0.875);
        let pos = [p, p + vec2(w, 0.0), p + vec2(w, h), p + vec2(0.0, h)];
        let uv = [[u, v], [u + 8.0, v], [u + 8.0, v + 8.0], [u, v + 8.0]];
        tri([pos[0], pos[1], pos[2]], [uv[0], uv[1], uv[2]], c);
        tri([pos[0], pos[2], pos[3]], [uv[0], uv[2], uv[3]], c);
    }
}

fn atlas_pixels() -> Vec<u8> {
    let mut px = vec![0u8; (ATLAS * ATLAS) as usize];
    for code in 0..256u32 {
        let ch = char::from_u32(code).unwrap_or(' ');
        let glyph = if code == 0 {
            Some([0xFF; 8])
        } else {
            font8x8::BASIC_FONTS.get(ch).or_else(|| font8x8::LATIN_FONTS.get(ch))
        };
        let Some(rows) = glyph else { continue };
        for (y, row) in rows.iter().enumerate() {
            for x in 0..8 {
                if row >> x & 1 == 1 {
                    let (ax, ay) = ((code % 16) * CELL + 1 + x, (code / 16) * CELL + 1 + y as u32);
                    px[(ay * ATLAS + ax) as usize] = 255;
                }
            }
        }
    }
    px
}

enum Target {
    Window(wgpu::Surface<'static>, wgpu::SurfaceConfiguration),
    /// Sem janela, para capturas e testes no CI.
    Offscreen(wgpu::Texture),
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    msaa: wgpu::TextureView,
    target: Target,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    pub backend: String,
}

fn texture(d: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Área 16:9 centralizada dentro da janela: (x, y, largura, altura).
pub fn letterbox(size: (u32, u32)) -> (f32, f32, f32, f32) {
    let (sw, sh) = (size.0 as f32, size.1 as f32);
    let k = (sw / W).min(sh / H);
    let (w, h) = ((W * k).floor().max(1.0), (H * k).floor().max(1.0));
    (((sw - w) / 2.0).floor(), ((sh - h) / 2.0).floor(), w, h)
}

impl Gpu {
    pub async fn new(
        instance: wgpu::Instance,
        surface: Option<wgpu::Surface<'static>>,
        size: (u32, u32),
    ) -> Result<Gpu, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface.as_ref(),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("nenhuma GPU compatível: {e}"))?;
        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("não consegui abrir a GPU: {e}"))?;
        let size = (size.0.max(1), size.1.max(1));
        let (target, format) = match surface {
            Some(s) => {
                let caps = s.get_capabilities(&adapter);
                let mut config = s.get_default_config(&adapter, size.0, size.1).ok_or("janela incompatível com a GPU")?;
                // Sem sRGB as cores saem iguais em todos os backends.
                config.format = caps.formats.iter().copied().find(|f| *f == f.remove_srgb_suffix()).unwrap_or(config.format);
                config.present_mode = wgpu::PresentMode::AutoVsync;
                s.configure(&device, &config);
                let f = config.format;
                (Target::Window(s, config), f)
            }
            None => {
                let f = wgpu::TextureFormat::Rgba8Unorm;
                let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
                (Target::Offscreen(texture(&device, size, f, 1, usage)), f)
            }
        };

        let atlas = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
        texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas_pixels(),
        );
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x2],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&atlas.create_view(&Default::default())),
            }],
        });
        let msaa = texture(&device, size, format, 4, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let backend = format!("{:?}", info.backend);
        log::info!("GPU: {} ({backend})", info.name);
        Ok(Gpu { device, queue, pipeline, bind, msaa, target, size, format, backend })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        let max = self.device.limits().max_texture_dimension_2d;
        self.size = (w.min(max), h.min(max));
        if let Target::Window(s, config) = &mut self.target {
            (config.width, config.height) = self.size;
            s.configure(&self.device, config);
        }
        self.msaa = texture(&self.device, self.size, self.format, 4, wgpu::TextureUsages::RENDER_ATTACHMENT)
            .create_view(&Default::default());
    }

    /// Desenha e apresenta tudo o que foi acumulado desde o último quadro.
    pub fn render(&mut self) {
        let verts = CANVAS.with_borrow_mut(|c| std::mem::take(&mut c.verts));
        let frame = match &self.target {
            Target::Window(s, config) => match s.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
                _ => {
                    s.configure(&self.device, config);
                    return;
                }
            },
            Target::Offscreen(_) => None,
        };
        let view = match (&self.target, &frame) {
            (Target::Offscreen(t), _) => t.create_view(&Default::default()),
            (_, Some(f)) => f.texture.create_view(&Default::default()),
            _ => return,
        };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.msaa,
                    depth_slice: None,
                    resolve_target: Some(&view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if !verts.is_empty() {
                let (x, y, w, h) = letterbox(self.size);
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
                pass.set_scissor_rect(x as u32, y as u32, w as u32, h as u32);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..verts.len() as u32, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        if let Some(f) = frame {
            self.queue.present(f);
        }
    }

    /// Salva o último quadro sem janela. A largura precisa ser múltipla de 64.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        let Target::Offscreen(tex) = &self.target else { return Err("só funciona sem janela".into()) };
        let (w, h) = self.size;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (w * h * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("mapear a imagem"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let data = buffer.get_mapped_range(..).map_err(|e| e.to_string())?;
        // Uma tela toda preta significa que o backend não desenhou nada.
        if data.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0) {
            return Err("o quadro saiu vazio".into());
        }
        let mut png = png::Encoder::new(std::fs::File::create(path).map_err(|e| e.to_string())?, w, h);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header().and_then(|mut wr| wr.write_image_data(&data)).map_err(|e| e.to_string())
    }
}
