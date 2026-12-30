//! Depth-tested offscreen wgpu renderer, direct presentation, and bounded asynchronous readback.

mod cache;
mod capability;
mod reload;
use anyhow::Context;
use bevy_math::{Mat4, Vec3};
pub use cache::CacheStats;
pub use reload::{SHADER_FILES, ShaderCompiler, ShaderUpdate};
use rita_render::passes::{self, Attachment, Format, Pass, Target};
use rita_render::viewport::{MAX_SOURCE, PixelGrid, PreviewMode, ViewportPlan, sample_axes};
use rita_render::{DebugView, FrameRenderer, RenderFrame, RenderOutput};
use std::{
    sync::{Arc, Mutex, mpsc},
    time::Instant,
};

pub struct Frame {
    pub grid: Option<PixelGrid>,
    pub id: u64,
    pub target_generation: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub readback_ms: f64,
    pub age: u64,
    pub gpu_ms: Option<f64>,
    /// From start of Shadow through Grading or surface composition, excluding copy and present.
    pub gpu_frame_ms: Option<f64>,
}

impl Frame {
    /// Convert a readback into a nearest-sampled BGRA image, including orthographic compensation.
    pub fn bgra(&self, target: (u32, u32)) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(
            target.0 > 0
                && target.1 > 0
                && self.width > 0
                && self.height > 0
                && u64::from(self.width) * u64::from(self.height) == (self.rgba.len() / 4) as u64
                && self.rgba.len().is_multiple_of(4),
            "invalid image size"
        );
        let len = u64::from(target.0) * u64::from(target.1);
        let size = len
            .checked_mul(4)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| anyhow::anyhow!("viewport byte length overflow"))?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size)?;
        bytes.resize(size, 0_u8);
        let [sx, sy] = sample_axes((self.width, self.height), target, self.grid);
        for (y, row) in bytes.chunks_exact_mut(target.0 as usize * 4).enumerate() {
            let source_y = sy.texel(y as u32);
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let source_x = sx.texel(x as u32);
                let offset = ((source_y * self.width + source_x) * 4) as usize;
                pixel.copy_from_slice(&[
                    self.rgba[offset + 2],
                    self.rgba[offset + 1],
                    self.rgba[offset],
                    self.rgba[offset + 3],
                ]);
            }
        }

        Ok(bytes)
    }
}

struct PendingPick {
    output: RenderOutput,
    texel: (u32, u32),
    buffer: wgpu::Buffer,
    ready: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
}

struct Pending {
    timed_scene: bool,
    grid: Option<PixelGrid>,
    id: u64,
    started: Instant,
    ready: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
}
struct Slot {
    buffer: wgpu::Buffer,
    pending: Option<Pending>,
}

struct Targets {
    grade_input: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    color_view: wgpu::TextureView,
    depth: wgpu::TextureView,
    normal: wgpu::TextureView,
    object_id: wgpu::TextureView,
    slots: Vec<Slot>,
    row_bytes: u32,
}

pub struct Renderer {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub width: u32,
    pub height: u32,
    pub frame_id: u64,
    target_generation: u64,
    shader_revision: u64,
    surface_generation: u64,
    timestamp_status: &'static str,
    upscale_source: String,
    pub info: String,
    targets: Targets,
    last_output: Option<RenderOutput>,
    pick: Option<PendingPick>,
    blend_pipeline: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    lighting: [u8; 80],
    grade_pipeline: wgpu::RenderPipeline,
    grade_uniform: wgpu::Buffer,
    outline_pipeline: wgpu::RenderPipeline,
    outline_uniform: wgpu::Buffer,
    outline_bind: wgpu::BindGroup,
    shadow_map: wgpu::TextureView,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_bind: wgpu::BindGroup,
    shadow: Option<(Mat4, rita_render::ShadowSettings)>,
    camera: wgpu::Buffer,
    camera_bind: wgpu::BindGroup,
    scene: cache::SceneCache,
    present: Option<(
        wgpu::RenderPipeline,
        wgpu::BindGroup,
        wgpu::Buffer,
        wgpu::TextureFormat,
    )>,
    queries: Option<(wgpu::QuerySet, wgpu::Buffer)>,
    errors: Arc<Mutex<Vec<String>>>,
}

/// 第一個選項是桌面 Player 預設值，清單不代表設備具備對應驅動。
pub const BACKENDS: &[(&str, wgpu::Backends)] = &[
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    ("vulkan", wgpu::Backends::VULKAN),
    #[cfg(target_os = "windows")]
    ("dx12", wgpu::Backends::DX12),
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    ("metal", wgpu::Backends::METAL),
];

/// 在建立視窗或 GPU 前檢查目標選項與編入功能。
pub fn resolve_backend(backend: &str) -> anyhow::Result<wgpu::Backends> {
    let Some(&(_, selected)) = BACKENDS.iter().find(|(name, _)| *name == backend) else {
        anyhow::bail!(
            "unsupported backend {backend:?} on {}",
            std::env::consts::OS
        );
    };
    anyhow::ensure!(
        wgpu::Instance::enabled_backend_features().contains(selected),
        "backend {backend} not compiled"
    );
    Ok(selected)
}

/// 僅建立指定後端的實例，不自動切換。
pub fn instance(backend: &str) -> anyhow::Result<wgpu::Instance> {
    let backends = resolve_backend(backend)?;
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    Ok(wgpu::Instance::new(descriptor))
}

/// Pack validated lighting into five WGSL vec4 rows without heap allocation.
fn pack_lighting(light: &rita_render::Lighting) -> [u8; 80] {
    let mut rows = [0f32; 20];
    rows[..3].copy_from_slice(&light.direction);
    rows[3] = light.ramp.len() as f32;
    rows[4..7].copy_from_slice(&light.ambient);
    rows[8..11].copy_from_slice(&light.direct);
    rows[12..12 + light.ramp.len()].copy_from_slice(&light.ramp);
    let mut bytes = [0; 80];
    for (dst, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(rows) {
        *dst = value.to_ne_bytes();
    }
    bytes
}

/// Build a camera-independent WebGPU 0..1 depth projection with a pole-safe up vector.
fn light_matrix(direction: [f32; 3], settings: rita_render::ShadowSettings) -> Mat4 {
    let light = Vec3::from_array(direction).normalize();
    let up = if light.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let r = settings.extent;
    let right = up.cross(light).normalize();
    let basis = bevy_math::Mat3::from_cols(right, light.cross(right), light);
    bevy_math::proj::orthographic(-r, r, -r, r, -2. * r, 2. * r)
        * Mat4::from_mat3(basis.transpose())
        * Mat4::from_translation(-Vec3::from_array(settings.center))
}

/// Bind the three immutable geometry inputs for the current target generation.
fn bind_outline(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    uniform: &wgpu::Buffer,
    targets: &Targets,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("outline inputs"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&targets.depth),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&targets.normal),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&targets.object_id),
            },
        ],
    })
}

impl Renderer {
    /// 建立相容裝置、256 bytes 相機、光照與陰影 uniform、目標與讀回資源，提前檢查管線。
    pub async fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        width: u32,
        height: u32,
    ) -> anyhow::Result<Self> {
        Self::new_with_timestamps(instance, surface, width, height, true).await
    }

    /// Negotiate the renderer profile before allocation. Hosts may explicitly opt out of timing.
    pub async fn new_with_timestamps(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        width: u32,
        height: u32,
        allow_timestamps: bool,
    ) -> anyhow::Result<Self> {
        Self::new_with_assets(
            instance,
            surface,
            width,
            height,
            allow_timestamps,
            reload::BUILTIN,
            false,
        )
        .await
    }

    /// Build the device from a coherent WGSL package. BC1 is optional even if requested.
    pub async fn new_with_assets(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        width: u32,
        height: u32,
        allow_timestamps: bool,
        shaders: [&str; 4],
        request_bc1: bool,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(
            width > 0 && height > 0 && width <= MAX_SOURCE.0 && height <= MAX_SOURCE.1,
            "invalid internal resolution"
        );
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: surface,
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .context("no compatible GPU adapter for selected backend and surface")?;
        let info = format!("{:?}", adapter.get_info());
        let (required_limits, mut required_features, timestamp_status) = capability::negotiate(
            adapter.limits(),
            adapter.features(),
            allow_timestamps,
            |format| adapter.get_texture_format_features(format),
        )
        .with_context(|| format!("renderer capability mismatch: {info}"))?;
        if request_bc1
            && adapter
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            required_features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
        }
        let timestamps = required_features.contains(wgpu::Features::TIMESTAMP_QUERY);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Rita renderer"),
                required_features,
                required_limits,
                ..Default::default()
            })
            .await
            .with_context(|| format!("request_device failed ({timestamp_status}): {info}"))?;
        let errors = Arc::new(Mutex::new(Vec::new()));
        let callback_errors = errors.clone();
        device.on_uncaptured_error(Arc::new(move |error| {
            let mut errors = callback_errors.lock().unwrap();
            if errors.len() < 16 {
                errors.push(format!("{error}"));
            }
        }));
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let targets = create_targets(&device, width, height)?;
        let reload::ScenePipelines {
            room: pipeline,
            shadow: shadow_pipeline,
            blend: blend_pipeline,
            outline: outline_pipeline,
            grade: grade_pipeline,
        } = reload::scene_pipelines(&device, shaders);
        let grade_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grading parameters"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Report the original validation/compiler/driver error before querying an invalid layout.
        if let Some(error) = error_scope.pop().await {
            anyhow::bail!("room pipeline initialization failed: {error}");
        }
        let startup_errors = errors.lock().unwrap().join("\n");
        anyhow::ensure!(
            startup_errors.is_empty(),
            "room pipeline initialization failed: {startup_errors}"
        );
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera"),
            size: 256,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_map = texture(
            &device,
            1024,
            1024,
            wgpu::TextureFormat::Depth32Float,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        )
        .create_view(&Default::default());
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow camera"),
            layout: &shadow_pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_map),
                },
            ],
        });
        let outline_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline parameters"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let outline_bind = bind_outline(&device, &outline_pipeline, &outline_uniform, &targets);
        let scene = cache::SceneCache::new(&device, &pipeline);
        let queries = timestamps.then(|| {
            (
                device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("room and scene timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 4,
                }),
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("timestamp resolve"),
                    size: 256,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
            )
        });
        if let Some(error) = error_scope.pop().await {
            anyhow::bail!("{error}");
        }
        Ok(Self {
            adapter,
            device,
            queue,
            width,
            height,
            frame_id: 0,
            target_generation: 1,
            shader_revision: 0,
            surface_generation: 0,
            timestamp_status,
            upscale_source: shaders[3].into(),
            info,
            targets,
            last_output: None,
            pick: None,
            blend_pipeline,
            grade_pipeline,
            grade_uniform,
            outline_pipeline,
            outline_bind,
            outline_uniform,
            shadow_pipeline,
            shadow_map,
            shadow_bind,
            shadow: None,
            lighting: pack_lighting(&rita_render::Lighting::default()),
            pipeline,
            camera,
            camera_bind,
            scene,
            present: None,
            queries,
            errors,
        })
    }

    /// Replace size-dependent targets on the same device; discard old pending readbacks.
    pub fn resize_targets(&mut self, width: u32, height: u32) -> anyhow::Result<bool> {
        self.check_errors()?;
        if (width, height) == (self.width, self.height) {
            return Ok(false);
        }
        let targets = create_targets(&self.device, width, height)?;
        self.check_errors()?;
        if let Some((pipeline, bind, rect, _)) = &mut self.present {
            *bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("resized upscale source"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&targets.color_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: rect.as_entire_binding(),
                    },
                ],
            });
        }
        self.outline_bind = bind_outline(
            &self.device,
            &self.outline_pipeline,
            &self.outline_uniform,
            &targets,
        );
        self.targets = targets;
        self.last_output = None;
        self.pick = None;
        self.target_generation += 1;
        self.width = width;
        self.height = height;
        self.check_errors()?;
        Ok(true)
    }

    /// Create the surface composite, returning shader/driver errors before querying its layout.
    pub fn configure_present(&mut self, format: wgpu::TextureFormat) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(
                format,
                wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb
            ),
            "unsupported surface format {format:?}"
        );
        let pipeline = reload::upscale_pipeline(&self.device, &self.upscale_source, format);
        self.check_errors()?;
        let rect = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("physical viewport"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("upscale source"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.targets.color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: rect.as_entire_binding(),
                },
            ],
        });
        self.check_errors()?;
        if self.present.is_some() {
            self.release_surface();
        }
        self.present = Some((pipeline, bind, rect, format));
        self.surface_generation += 1;
        Ok(())
    }

    /// Borrow an internal texture only for the last successful submission on this renderer.
    pub fn attachment(&self, output: RenderOutput, role: Attachment) -> Option<&wgpu::Texture> {
        if Some(output) != self.last_output {
            return None;
        }
        Some(
            match role {
                Attachment::Color => &self.targets.color_view,
                Attachment::Normal => &self.targets.normal,
                Attachment::ShadowDepth if self.shadow.is_some() => &self.shadow_map,
                Attachment::Depth => &self.targets.depth,
                Attachment::ObjectId => &self.targets.object_id,
                _ => return None,
            }
            .texture(),
        )
    }

    /// Resolve an ID only while its corresponding frame and target set remain current.
    pub fn object_id(&self, output: RenderOutput, index: u32) -> Option<u128> {
        self.attachment(output, Attachment::ObjectId)?;
        self.scene.object_id(index)
    }

    /// Request one current-frame ID texel. Reject stale, outside or overlapping requests.
    pub fn request_pick(
        &mut self,
        output: RenderOutput,
        plan: ViewportPlan,
        point: (u32, u32),
    ) -> bool {
        if self.pick.is_some() {
            return false;
        }
        let Some(texel) = output.pick_texel(plan, point) else {
            return false;
        };
        let Some(ids) = self.attachment(output, Attachment::ObjectId) else {
            return false;
        };
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pick id"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: texel.0,
                    y: texel.1,
                    z: 0,
                },
                ..ids.as_image_copy()
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: Default::default(),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (tx, ready) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        self.pick = Some(PendingPick {
            output,
            texel,
            buffer,
            ready,
        });
        true
    }

    /// Poll once without blocking. New submissions and target replacement cancel outstanding picks.
    pub fn take_pick(&mut self) -> anyhow::Result<Option<rita_render::PickResult>> {
        let Some(pick) = self.pick.as_ref() else {
            return Ok(None);
        };
        self.device.poll(wgpu::PollType::Poll)?;
        let status = pick.ready.try_recv();
        if matches!(status, Err(mpsc::TryRecvError::Empty)) {
            return Ok(None);
        }
        let pick = self.pick.take().expect("pending pick");
        status??;
        let index = u32::from_le_bytes(pick.buffer.get_mapped_range(..)?[..].try_into()?);
        pick.buffer.unmap();
        if self.last_output != Some(pick.output) {
            return Ok(None);
        }
        Ok(Some(rita_render::PickResult {
            output: pick.output,
            texel: pick.texel,
            object: self.object_id(pick.output, index),
        }))
    }

    /// Check the actual single-sample textures before changing scene bindings or encoding.
    fn validate_passes(
        &self,
        shadows: bool,
        outline: bool,
        blend: bool,
        grading: bool,
        grid: Option<PixelGrid>,
        output: Option<(&wgpu::TextureView, ViewportPlan)>,
    ) -> anyhow::Result<()> {
        let raster = (self.width, self.height);
        if let Some(value) = grid {
            anyhow::ensure!(value.raster_size() == raster, "overscan target mismatch");
        }
        let t = &self.targets;
        let bindings = [
            target(Attachment::Color, &t.color_view)?,
            target(Attachment::Depth, &t.depth)?,
            target(Attachment::Normal, &t.normal)?,
            target(Attachment::ObjectId, &t.object_id)?,
        ];
        let shadow = shadows
            .then(|| target(Attachment::ShadowDepth, &self.shadow_map))
            .transpose()?;
        let surface = if let Some((view, plan)) = output {
            let (_, _, _, format) = self
                .present
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("present pipeline missing"))?;
            anyhow::ensure!(
                view.texture().format() == *format,
                "surface format disagrees with pipeline"
            );
            let (x, y) = plan.origin;
            let (w, h) = plan.display;
            anyhow::ensure!(
                plan.source == grid.map_or(raster, PixelGrid::visible_size)
                    && (grid.is_none() || plan.mode == PreviewMode::Pixel)
                    && w > 0
                    && h > 0
                    && u64::from(x) + u64::from(w) <= u64::from(view.texture().width())
                    && u64::from(y) + u64::from(h) <= u64::from(view.texture().height()),
                "viewport and render target disagree"
            );

            Some(target(Attachment::Surface, view)?)
        } else {
            None
        };
        let mut order = [
            Pass::Shadow,
            Pass::OpaqueCutout,
            Pass::Upscale,
            Pass::Upscale,
            Pass::Upscale,
            Pass::Upscale,
        ];
        let mut len = 2;
        for (enabled, stage) in [
            (outline, Pass::Outline),
            (blend, Pass::Transparency),
            (grading, Pass::Grading),
            (surface.is_some(), Pass::Upscale),
        ] {
            if enabled {
                order[len] = stage;
                len += 1;
            }
        }
        passes::validate(
            &order[usize::from(!shadows)..len],
            (self.width, self.height),
            bindings.into_iter().chain(shadow).chain(surface),
        )
        .map_err(|error| anyhow::anyhow!("frame contract: {error:?}"))
    }

    /// Return allocated and outstanding asynchronous image slots for bridge diagnostics.
    pub fn bridge_slots(&self) -> (usize, usize) {
        (
            self.targets.slots.len(),
            self.targets
                .slots
                .iter()
                .filter(|s| s.pending.is_some())
                .count(),
        )
    }

    /// Count logical attachment payloads and allocated staging buffers, excluding driver overhead.
    pub fn target_bytes(&self) -> u64 {
        let layers = 4 + u64::from(self.targets.grade_input.is_some());
        let attachments = u64::from(self.width) * u64::from(self.height) * 4 * layers;
        let shadow = self.shadow_map.texture();
        attachments
            + u64::from(shadow.width()) * u64::from(shadow.height()) * 4
            + self
                .targets
                .slots
                .iter()
                .map(|slot| slot.buffer.size())
                .sum::<u64>()
    }

    /// 讀取此 device 的駐留、本幀剔除及上傳統計值。
    pub fn cache_stats(&self) -> CacheStats {
        self.scene.stats
    }

    /// 用新相機以一般光照重畫（不使用深度圖例）最後一份已提交的場景，尚未提交物件時只清背景。
    pub fn draw(
        &mut self,
        matrix: Mat4,
        output: Option<(&wgpu::TextureView, ViewportPlan)>,
        readback: bool,
    ) -> anyhow::Result<()> {
        self.validate_passes(
            self.shadow.is_some(),
            false,
            self.scene.has_blend(),
            false,
            None,
            output,
        )?;
        self.encode_frame(
            &matrix.to_cols_array(),
            DebugView::Shaded,
            &[0.; 4],
            (None, None, None),
            output,
            readback,
        )?;
        Ok(())
    }

    /// 同步本幀資產與物件版本，依快照的相機、深度映射與檢視模式提交場景。
    pub fn submit(
        &mut self,
        frame: &RenderFrame,
        output: Option<(&wgpu::TextureView, ViewportPlan)>,
        readback: bool,
    ) -> anyhow::Result<RenderOutput> {
        self.check_errors()?;
        if let Some(view) = frame.outline {
            view.validate_view().map_err(anyhow::Error::msg)?;
        }
        let grading = frame
            .grading
            .filter(|_| frame.debug_view == DebugView::Shaded);
        if let Some(g) = grading {
            g.validate_grading().map_err(anyhow::Error::msg)?;
        }
        let outline = frame
            .outline
            .filter(|view| view.settings.width > 0 && frame.debug_view == DebugView::Shaded);
        self.validate_passes(
            frame.shadow.enabled,
            outline.is_some(),
            frame
                .objects
                .iter()
                .any(|o| o.material.options.alpha == rita_render::AlphaMode::Blend),
            grading.is_some(),
            frame.grid,
            output,
        )?;
        frame.shadow.validate_shadow().map_err(anyhow::Error::msg)?;
        frame.lighting.validate().map_err(anyhow::Error::msg)?;
        self.last_output = None;
        self.pick = None;
        self.scene.prepare(&self.device, &self.queue, frame)?;
        self.lighting = pack_lighting(&frame.lighting);
        self.shadow = frame.shadow.enabled.then(|| {
            (
                light_matrix(frame.lighting.direction, frame.shadow),
                frame.shadow,
            )
        });
        self.encode_frame(
            &frame.view_projection,
            frame.debug_view,
            &frame.depth_intensity,
            (outline, frame.grid, grading),
            output,
            readback,
        )
    }

    /// 寫入相機、檢視模式及世界空間深度映射，編碼剔除後的索引繪製、可選 surface 合成與非同步讀回。
    fn encode_frame(
        &mut self,
        view_projection: &[f32; 16],
        debug_view: DebugView,
        depth_intensity: &[f32; 4],
        (outline, grid, grading): (
            Option<rita_render::OutlineView>,
            Option<PixelGrid>,
            Option<rita_render::Grading>,
        ),
        output: Option<(&wgpu::TextureView, ViewportPlan)>,
        readback: bool,
    ) -> anyhow::Result<RenderOutput> {
        self.check_errors()?;
        if let Some(g) = grading {
            self.prepare_grading(g);
        }
        let grade_input = grading.and(self.targets.grade_input.as_ref());
        let scene_color = grade_input.map_or(&self.targets.color_view, |(view, _)| view);
        let mut camera = [0u8; 256];
        camera[..64].copy_from_slice(&cache::floats(view_projection));
        camera[64..68].copy_from_slice(&(debug_view as u32).to_ne_bytes());
        camera[80..96].copy_from_slice(&cache::floats(depth_intensity));
        camera[96..176].copy_from_slice(&self.lighting);
        if let Some((matrix, settings)) = self.shadow {
            camera[176..240].copy_from_slice(&cache::floats(&matrix.to_cols_array()));
            camera[240..].copy_from_slice(&cache::floats(&[
                settings.extent,
                settings.bias / (4. * settings.extent),
                f32::from(settings.soft),
                0.,
            ]));
        }
        self.queue.write_buffer(&self.camera, 0, &camera);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let timed_scene = self.shadow.is_some() && grade_input.is_some() && self.queries.is_some();
        let boundary = |start: bool| {
            self.queries
                .as_ref()
                .filter(|_| timed_scene)
                .map(|(query_set, _)| wgpu::RenderPassTimestampWrites {
                    query_set,
                    beginning_of_pass_write_index: start.then_some(2),
                    end_of_pass_write_index: (!start).then_some(3),
                })
        };
        if let Some((matrix, _)) = self.shadow {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("directional shadow"),
                timestamp_writes: boundary(true),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_map,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind, &[]);
            self.scene.encode(&mut pass, matrix, Pass::Shadow);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("room"),
                color_attachments: &[
                    Some(color_attachment(scene_color, BACKGROUND)),
                    Some(color_attachment(
                        &self.targets.normal,
                        wgpu::Color::TRANSPARENT,
                    )),
                    Some(color_attachment(
                        &self.targets.object_id,
                        wgpu::Color::TRANSPARENT,
                    )),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self.queries.as_ref().map(|(query_set, _)| {
                    wgpu::RenderPassTimestampWrites {
                        query_set,
                        beginning_of_pass_write_index: Some(0),
                        end_of_pass_write_index: Some(1),
                    }
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind, &[]);
            self.scene.encode(
                &mut pass,
                Mat4::from_cols_array(view_projection),
                Pass::OpaqueCutout,
            );
        }
        if let Some(view) = outline {
            self.encode_outline(&mut encoder, view, scene_color);
        }
        if self.scene.has_blend() {
            let mut color = color_attachment(scene_color, BACKGROUND);
            color.ops.load = wgpu::LoadOp::Load;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sorted transparency"),
                color_attachments: &[Some(color)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.blend_pipeline);
            pass.set_bind_group(0, &self.camera_bind, &[]);
            self.scene.encode(
                &mut pass,
                Mat4::from_cols_array(view_projection),
                Pass::Transparency,
            );
        }
        if let Some((_, bind)) = grade_input {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pixel grading"),
                timestamp_writes: if output.is_none() {
                    boundary(false)
                } else {
                    None
                },
                color_attachments: &[Some(color_attachment(&self.targets.color_view, BACKGROUND))],
                ..Default::default()
            });
            pass.set_pipeline(&self.grade_pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some((view, plan)) = output {
            let (pipeline, bind, rect, _) = self.present.as_ref().expect("validated presentation");
            let (x, y) = plan.origin;
            let (w, h) = plan.display;
            let [sx, sy] = sample_axes((self.width, self.height), plan.display, grid);
            let mut uniforms = [0u8; 32];
            for (chunk, value) in uniforms.as_chunks_mut::<4>().0.iter_mut().zip([
                x,
                y,
                w,
                h,
                sx.source,
                sy.source,
                sx.bias as u32,
                sy.bias as u32,
            ]) {
                chunk.copy_from_slice(&value.to_ne_bytes());
            }
            self.queue.write_buffer(rect, 0, &uniforms);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("nearest composite"),
                timestamp_writes: boundary(false),
                color_attachments: &[Some(color_attachment(view, BACKGROUND))],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            pass.draw(0..3, 0..1);
        }
        // 直接呈現的 3D 預覽無須建立全尺寸 staging。僅在讀回時按需增至三槽。
        if readback
            && self.targets.slots.len() < 3
            && self.targets.slots.iter().all(|slot| slot.pending.is_some())
        {
            self.targets.slots.push(Slot {
                pending: None,
                buffer: self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("bounded staging"),
                    size: u64::from(self.targets.row_bytes) * u64::from(self.height) + 32,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
            });
        }
        let slot = if readback {
            self.targets.slots.iter_mut().find(|s| s.pending.is_none())
        } else {
            None
        };
        if let Some(slot) = &slot {
            encoder.copy_texture_to_buffer(
                self.targets.color_view.texture().as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &slot.buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(self.targets.row_bytes),
                        rows_per_image: Some(self.height),
                    },
                },
                wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
            );
            if let Some((query, resolved)) = &self.queries {
                let count = if timed_scene { 4 } else { 2 };
                encoder.resolve_query_set(query, 0..count, resolved, 0);
                encoder.copy_buffer_to_buffer(
                    resolved,
                    0,
                    &slot.buffer,
                    u64::from(self.targets.row_bytes) * u64::from(self.height),
                    u64::from(count) * 8,
                );
            }
        }
        self.queue.submit([encoder.finish()]);
        self.pick = None;
        self.frame_id += 1;
        if let Some(slot) = slot {
            let (tx, ready) = mpsc::channel();
            slot.buffer
                .map_async(wgpu::MapMode::Read, .., move |result| {
                    let _ = tx.send(result);
                });
            slot.pending = Some(Pending {
                timed_scene,
                grid,
                id: self.frame_id,
                started: Instant::now(),
                ready,
            });
        }
        let submitted = RenderOutput {
            grid,
            frame_id: self.frame_id,
            target_generation: self.target_generation,
            width: self.width,
            height: self.height,
        };
        self.last_output = Some(submitted);
        Ok(submitted)
    }

    /// Lazily allocate a separate pre-grade color target once per raster generation.
    fn prepare_grading(&mut self, grade: rita_render::Grading) {
        self.targets.grade_input.get_or_insert_with(|| {
            let view = texture(
                &self.device,
                self.width,
                self.height,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("grading input"),
                layout: &self.grade_pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.grade_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                ],
            });
            (view, bind)
        });
        let [r, g, b] = grade.gain;
        self.queue.write_buffer(
            &self.grade_uniform,
            0,
            &cache::floats(&[
                r,
                g,
                b,
                grade.saturation,
                (grade.levels - 1) as f32,
                f32::from(grade.dither),
                0.,
                0.,
            ]),
        );
    }

    /// Overwrite only edge pixels, retaining existing sRGB color elsewhere through Load/Store.
    fn encode_outline(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: rita_render::OutlineView,
        scene_color: &wgpu::TextureView,
    ) {
        let settings = view.settings;
        let mut values = [0f32; 12];
        values[..3].copy_from_slice(&settings.color);
        values[3] = settings.width as f32;
        values[4..6].copy_from_slice(&view.clip);
        values[6] = f32::from(view.perspective);
        values[7] = settings.depth_threshold;
        values[8] = settings.normal_cosine;
        self.queue
            .write_buffer(&self.outline_uniform, 0, &cache::floats(&values));
        let mut color = color_attachment(scene_color, BACKGROUND);
        color.ops.load = wgpu::LoadOp::Load;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pixel outline"),
            color_attachments: &[Some(color)],
            ..Default::default()
        });
        pass.set_pipeline(&self.outline_pipeline);
        pass.set_bind_group(0, &self.outline_bind, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Poll without blocking, retire all ready maps, and return only the newest owned frame.
    pub fn take_frame(&mut self) -> anyhow::Result<Option<Frame>> {
        self.device.poll(wgpu::PollType::Poll)?;
        self.check_errors()?;
        let mut newest: Option<Frame> = None;
        for slot in &mut self.targets.slots {
            let Some(pending) = &slot.pending else {
                continue;
            };
            match pending.ready.try_recv() {
                Err(mpsc::TryRecvError::Empty) => continue,
                Err(error) => anyhow::bail!("readback channel: {error}"),
                Ok(result) => result?,
            }
            let pending = slot.pending.take().unwrap();
            let mapped = slot.buffer.get_mapped_range(..)?;
            let image_bytes = (self.targets.row_bytes * self.height) as usize;
            let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
            for row in mapped[..image_bytes].chunks_exact(self.targets.row_bytes as usize) {
                rgba.extend_from_slice(&row[..self.width as usize * 4]);
            }
            let duration = |image_bytes: usize| {
                let begin =
                    u64::from_ne_bytes(mapped[image_bytes..image_bytes + 8].try_into().unwrap());
                let end = u64::from_ne_bytes(
                    mapped[image_bytes + 8..image_bytes + 16]
                        .try_into()
                        .unwrap(),
                );
                end.saturating_sub(begin) as f64 * f64::from(self.queue.get_timestamp_period())
                    / 1_000_000.0
            };
            let gpu_ms = self.queries.as_ref().map(|_| duration(image_bytes));
            let gpu_frame_ms = pending.timed_scene.then(|| duration(image_bytes + 16));
            drop(mapped);
            slot.buffer.unmap();
            let frame = Frame {
                grid: pending.grid,
                id: pending.id,
                target_generation: self.target_generation,
                width: self.width,
                height: self.height,
                rgba,
                readback_ms: pending.started.elapsed().as_secs_f64() * 1000.0,
                age: self.frame_id - pending.id,
                gpu_ms,
                gpu_frame_ms,
            };
            if newest.as_ref().is_none_or(|old| old.id < frame.id) {
                newest = Some(frame);
            }
        }
        Ok(newest)
    }

    /// Surface GPU validation errors to the host rather than silently losing the preview.
    pub fn check_errors(&self) -> anyhow::Result<()> {
        let errors = self.errors.lock().unwrap();
        anyhow::ensure!(errors.is_empty(), "GPU errors: {errors:?}");
        Ok(())
    }
}

/// Translate backend storage into a fresh, uninitialized frame binding.
fn target(role: Attachment, view: &wgpu::TextureView) -> anyhow::Result<Target> {
    let texture = view.texture();
    anyhow::ensure!(
        texture.sample_count() == 1
            && texture
                .usage()
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
        "invalid attachment {role:?}"
    );
    let format = match texture.format() {
        wgpu::TextureFormat::Rgba8UnormSrgb => Format::Rgba8Srgb,
        wgpu::TextureFormat::Bgra8UnormSrgb => Format::Bgra8Srgb,
        wgpu::TextureFormat::Depth32Float => Format::Depth32Float,
        wgpu::TextureFormat::Rgba8Unorm => Format::Rgba8Unorm,
        wgpu::TextureFormat::R32Uint => Format::R32Uint,
        other => anyhow::bail!("unsupported {role:?} format {other:?}"),
    };
    Ok(Target {
        role,
        format,
        size: (texture.width(), texture.height()),
        external: false,
    })
}

/// 建立有上限的四個場景 目標，預算對齊列寬，讀回槽延後配置。
fn create_targets(device: &wgpu::Device, width: u32, height: u32) -> anyhow::Result<Targets> {
    anyhow::ensure!(
        width > 0 && height > 0 && width <= MAX_SOURCE.0 && height <= MAX_SOURCE.1,
        "invalid internal resolution"
    );
    let create = |format| {
        texture(
            device,
            width,
            height,
            format,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default())
    };
    let row_bytes = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let slots = Vec::new();
    Ok(Targets {
        grade_input: None,
        color_view: create(wgpu::TextureFormat::Rgba8UnormSrgb),
        depth: create(wgpu::TextureFormat::Depth32Float),
        normal: create(wgpu::TextureFormat::Rgba8Unorm),
        object_id: create(wgpu::TextureFormat::R32Uint),
        slots,
        row_bytes,
    })
}

/// Allocate a 2D texture with the requested mip count; the owning view keeps its resource alive.
fn texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    mip_level_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Rita texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// Keep group layouts explicit so existing bindings work with every validated generation.
fn pass_layout(device: &wgpu::Device, stage: Pass) -> wgpu::PipelineLayout {
    use wgpu::{BindingType, ShaderStages as Stage, TextureSampleType as Sample};
    let uniform = BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let group = |entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries,
        })
    };
    if matches!(stage, Pass::Grading | Pass::Outline | Pass::Upscale) {
        let rgb = texture(Sample::Float { filterable: false });
        let slots = match stage {
            Pass::Outline => vec![
                uniform,
                texture(Sample::Depth),
                texture(Sample::Float { filterable: false }),
                texture(Sample::Uint),
            ],
            Pass::Grading => vec![uniform, rgb],
            _ => vec![rgb, uniform],
        };
        let entries: Vec<_> = slots
            .into_iter()
            .enumerate()
            .map(|(i, ty)| entry(i as u32, Stage::FRAGMENT, ty))
            .collect();
        return device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&group(&entries))],
            immediate_size: 0,
        });
    }
    let shadow = stage == Pass::Shadow;
    let camera = [
        entry(0, Stage::VERTEX_FRAGMENT, uniform),
        entry(1, Stage::FRAGMENT, texture(Sample::Depth)),
    ];
    let camera = group(if shadow { &camera[..1] } else { &camera });
    let model = group(&[entry(0, Stage::VERTEX, uniform)]);
    let material = group(&[
        entry(0, Stage::FRAGMENT, uniform),
        entry(
            1,
            Stage::FRAGMENT,
            texture(Sample::Float { filterable: true }),
        ),
        entry(
            2,
            Stage::FRAGMENT,
            BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ]);
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&camera), Some(&model), Some(&material)],
        immediate_size: 0,
    })
}

/// 陰影管線只寫深度，場景管線讀取位置、法線與 UV，合成管線使用無頂點緩衝的全螢幕三角形。
fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: Option<&str>,
    format: wgpu::TextureFormat,
    stage: Pass,
) -> wgpu::RenderPipeline {
    let depth = matches!(
        stage,
        Pass::Shadow | Pass::OpaqueCutout | Pass::Transparency
    );
    let layout = pass_layout(device, stage);
    let scene_buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: 32,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
    })];
    let targets = [
        Some(wgpu::ColorTargetState {
            format,
            blend: (stage == Pass::Transparency).then_some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::TextureFormat::Rgba8Unorm.into()),
        Some(wgpu::TextureFormat::R32Uint.into()),
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: if depth { &scene_buffers } else { &[] },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: if depth { Some(wgpu::Face::Back) } else { None },
            ..Default::default()
        },
        depth_stencil: depth.then_some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(stage != Pass::Transparency),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: match stage {
                Pass::Shadow => &[],
                Pass::OpaqueCutout => &targets,
                _ => &targets[..1],
            },
        }),
        multiview_mask: None,
        cache: None,
    })
}

const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.018,
    g: 0.025,
    b: 0.04,
    a: 1.0,
};

/// Clear each attachment to its own background value and retain all writes.
fn color_attachment(
    view: &wgpu::TextureView,
    clear: wgpu::Color,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: wgpu::StoreOp::Store,
        },
    }
}

/// Fit an integer upscale; use an explicit fractional shrink when the host is smaller.
pub fn fit_viewport(width: u32, height: u32, source_w: u32, source_h: u32) -> (f32, f32, f32, f32) {
    let Some(plan) = PreviewMode::Pixel.plan((source_w, source_h), (width, height)) else {
        return (0., 0., 0., 0.);
    };
    (
        plan.origin.0 as f32,
        plan.origin.1 as f32,
        plan.display.0 as f32,
        plan.display.1 as f32,
    )
}

impl FrameRenderer for Renderer {
    type Error = anyhow::Error;

    /// Submit to the current offscreen target and request asynchronous pixel readback.
    fn render(&mut self, frame: &RenderFrame) -> anyhow::Result<RenderOutput> {
        self.submit(frame, None, true)
    }
}
