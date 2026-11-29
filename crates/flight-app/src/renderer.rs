use std::{error::Error, io, sync::Arc};

use flight_core::FlightState;
use winit::{dpi::PhysicalSize, window::Window};

use crate::aircraft::FlightEffects;
use crate::scene::{self, Camera, TILE, TILE_COUNT, Vertex};

const INITIAL_VERTEX_CAPACITY: usize = 720;
pub(crate) const PIXEL_FRAME: wgpu::Extent3d = wgpu::Extent3d {
    width: 360,
    height: 225,
    depth_or_array_layers: 1,
};

pub struct Renderer {
    #[cfg(target_arch = "wasm32")]
    backend: wgpu::Backend,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: PhysicalSize<u32>,
    pipeline: wgpu::RenderPipeline,
    effects_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,
    atlas: wgpu::BindGroup,
    pixel_frame: wgpu::TextureView,
    present_pipeline: wgpu::RenderPipeline,
    present_frame: wgpu::BindGroup,
    depth: wgpu::TextureView,
    buffer: wgpu::Buffer,
    vertices: Vec<Vertex>,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        #[cfg(not(target_arch = "wasm32"))]
        let size = window.inner_size();
        #[cfg(target_arch = "wasm32")]
        let size = crate::web::surface_size(&window);
        #[cfg(not(target_arch = "wasm32"))]
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: if cfg!(target_os = "macos") {
                wgpu::Backends::METAL
            } else {
                wgpu::Backends::PRIMARY | wgpu::Backends::GL
            },
            ..Default::default()
        });
        #[cfg(target_arch = "wasm32")]
        let instance = wgpu::util::new_instance_with_webgpu_detection(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
            ..Default::default()
        })
        .await;
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .ok_or_else(|| io::Error::other("No graphics adapter supports the flight window"))?;
        let descriptor = wgpu::DeviceDescriptor::default();
        #[cfg(target_arch = "wasm32")]
        let descriptor = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                // The scene and presentation each use one RGBA8 color attachment.
                max_color_attachments: 1,
                ..wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
            },
            ..descriptor
        };
        let (device, queue) = adapter.request_device(&descriptor, None).await?;
        #[cfg(target_arch = "wasm32")]
        let size = web_surface_size(size, &device);
        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| io::Error::other("No compatible surface format"))?;
        #[cfg(target_arch = "wasm32")]
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        surface.configure(&device, &config);
        #[cfg(not(target_arch = "wasm32"))]
        let pixel_format = config.format;
        #[cfg(target_arch = "wasm32")]
        let pixel_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let depth = depth_view(&device);
        let shader = device.create_shader_module(wgpu::include_wgsl!("sprites.wgsl"));
        let atlas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Sprite atlas layout"),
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
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sprite layout"),
            bind_group_layouts: &[&atlas_layout],
            push_constant_ranges: &[],
        });
        let mut sprite_pipeline = wgpu::RenderPipelineDescriptor {
            label: Some("World sprites"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x2, 3 => Float32],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: pixel_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        };
        let pipeline = device.create_render_pipeline(&sprite_pipeline);
        sprite_pipeline.label = Some("Translucent flight effects");
        sprite_pipeline
            .depth_stencil
            .as_mut()
            .unwrap()
            .depth_write_enabled = false;
        let effects_pipeline = device.create_render_pipeline(&sprite_pipeline);
        sprite_pipeline.label = Some("Pixel HUD");
        sprite_pipeline
            .depth_stencil
            .as_mut()
            .unwrap()
            .depth_compare = wgpu::CompareFunction::Always;
        let hud_pipeline = device.create_render_pipeline(&sprite_pipeline);

        let dimensions = wgpu::Extent3d {
            width: TILE * TILE_COUNT,
            height: TILE,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Original pixel slices"),
            size: dimensions,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &scene::atlas(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(dimensions.width * 4),
                rows_per_image: Some(dimensions.height),
            },
            dimensions,
        );
        let atlas = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Pixel atlas"),
            layout: &atlas_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(
                        &device.create_sampler(&Default::default()),
                    ),
                },
            ],
        });
        let pixel_frame = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Pixel frame"),
                size: PIXEL_FRAME,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: pixel_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let present_shader = device.create_shader_module(wgpu::include_wgsl!("present.wgsl"));
        let present_entry = if cfg!(target_arch = "wasm32") && !config.format.is_srgb() {
            "fragment_srgb_canvas"
        } else {
            "fragment_main"
        };
        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Present pixel frame"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &present_shader,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &present_shader,
                entry_point: Some(present_entry),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let present_frame = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Pixel frame for presentation"),
            layout: &present_pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&pixel_frame),
            }],
        });
        let buffer = sprite_buffer(&device, INITIAL_VERTEX_CAPACITY);
        #[cfg(target_arch = "wasm32")]
        if let Some(error) = device.pop_error_scope().await {
            return Err(error.into());
        }
        Ok(Self {
            #[cfg(target_arch = "wasm32")]
            backend: adapter.get_info().backend,
            surface,
            device,
            queue,
            config,
            size,
            pipeline,
            effects_pipeline,
            hud_pipeline,
            atlas,
            pixel_frame,
            present_pipeline,
            present_frame,
            depth,
            buffer,
            vertices: Vec::with_capacity(INITIAL_VERTEX_CAPACITY),
        })
    }

    #[cfg(target_arch = "wasm32")]
    pub fn backend_label(&self) -> &'static str {
        match self.backend {
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            _ => "WebGL2",
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn resize_if_changed(&mut self, size: PhysicalSize<u32>) {
        let size = web_surface_size(size, &self.device);
        if size != self.size {
            self.resize(size);
        }
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.size = size;
        if size.width != 0 && size.height != 0 {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn draw(
        &mut self,
        state: &FlightState,
        camera: Camera,
        effects: &FlightEffects,
    ) -> Result<(), Box<dyn Error>> {
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(());
        }
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.resize(self.size);
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let aspect = PIXEL_FRAME.width as f32 / PIXEL_FRAME.height as f32;
        let [world_end, effects_end] =
            scene::build(&mut self.vertices, state, camera, aspect, effects);
        let capacity = self.buffer.size() as usize / size_of::<Vertex>();
        if self.vertices.len() > capacity {
            self.buffer =
                sprite_buffer(&self.device, grown_capacity(capacity, self.vertices.len()));
        }
        self.queue
            .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.vertices));

        let frame_size = PhysicalSize::new(frame.texture.width(), frame.texture.height());
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.pixel_frame,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.30,
                            g: 0.59,
                            b: 0.72,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.atlas, &[]);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..world_end, 0..1);
            if world_end != effects_end {
                pass.set_pipeline(&self.effects_pipeline);
                pass.draw(world_end..effects_end, 0..1);
            }
            pass.set_pipeline(&self.hud_pipeline);
            pass.draw(effects_end..self.vertices.len() as u32, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let [x, y, width, height] = pixel_viewport(frame_size);
            pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
            pass.set_pipeline(&self.present_pipeline);
            pass.set_bind_group(0, &self.present_frame, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
fn web_surface_size(size: PhysicalSize<u32>, device: &wgpu::Device) -> PhysicalSize<u32> {
    let limit = device.limits().max_texture_dimension_2d;
    let longest = size.width.max(size.height);
    if longest <= limit {
        return size;
    }
    let scaled = |dimension| (u64::from(dimension) * u64::from(limit) / u64::from(longest)) as u32;
    PhysicalSize::new(scaled(size.width), scaled(size.height))
}

fn grown_capacity(current: usize, required: usize) -> usize {
    required.max(current * 2)
}

fn sprite_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Sprite vertices"),
        size: (capacity * size_of::<Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn pixel_viewport(size: PhysicalSize<u32>) -> [u32; 4] {
    let width = PIXEL_FRAME.width;
    let height = PIXEL_FRAME.height;
    let scale = (size.width / width).min(size.height / height);
    let (width, height) = if scale > 0 {
        (width * scale, height * scale)
    } else if size.width * height <= size.height * width {
        (size.width, (size.width * height / width).max(1))
    } else {
        ((size.height * width / height).max(1), size.height)
    };
    [
        (size.width - width) / 2,
        (size.height - height) / 2,
        width,
        height,
    ]
}

fn depth_view(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Sprite depth"),
            size: PIXEL_FRAME,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth24Plus,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_buffer_grows_geometrically_and_fits_large_uploads() {
        assert_eq!(grown_capacity(720, 721), 1440);
        assert_eq!(grown_capacity(720, 2400), 2400);
        assert_eq!(grown_capacity(2400, 2401), 4800);
    }

    #[test]
    fn centers_integer_pixels_in_the_window() {
        assert_eq!(
            pixel_viewport(PhysicalSize::new(1080, 680)),
            [0, 2, 1080, 675]
        );
        assert_eq!(
            pixel_viewport(PhysicalSize::new(1600, 450)),
            [440, 0, 720, 450]
        );
    }

    #[test]
    fn fits_small_windows_without_a_zero_viewport() {
        assert_eq!(
            pixel_viewport(PhysicalSize::new(200, 200)),
            [0, 37, 200, 125]
        );
        assert_eq!(
            pixel_viewport(PhysicalSize::new(400, 100)),
            [120, 0, 160, 100]
        );
        assert_eq!(pixel_viewport(PhysicalSize::new(1, 1)), [0, 0, 1, 1]);
    }
}
