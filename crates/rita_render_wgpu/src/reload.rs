//! Device-local, single-generation shader replacement. No filesystem or host UI dependencies.
use super::{Renderer, pipeline};
use anyhow::{Context, Result, ensure};
use rita_render::passes::Pass;
use wgpu::{Device, RenderPipeline, TextureFormat, naga};

pub const SHADER_FILES: [&str; 4] = ["room.wgsl", "outline.wgsl", "grading.wgsl", "upscale.wgsl"];
pub(super) const BUILTIN: [&str; 4] = [
    include_str!("room.wgsl"),
    include_str!("outline.wgsl"),
    include_str!("grading.wgsl"),
    include_str!("upscale.wgsl"),
];

pub struct ShaderCompiler {
    device: Device,
    revision: u64,
    surface_generation: u64,
    format: Option<TextureFormat>,
}

pub struct ShaderUpdate {
    compiler: ShaderCompiler,
    scene: ScenePipelines,
    upscale: RenderPipeline,
    source: String,
}

pub(super) struct ScenePipelines {
    pub room: RenderPipeline,
    pub shadow: RenderPipeline,
    pub blend: RenderPipeline,
    pub outline: RenderPipeline,
    pub grade: RenderPipeline,
}

/// Compare uniform layout by field, never by arena handles from unrelated modules.
fn compatible(
    a: &naga::Module,
    at: naga::Handle<naga::Type>,
    b: &naga::Module,
    bt: naga::Handle<naga::Type>,
) -> bool {
    use naga::TypeInner::{Array, Struct};
    match (&a.types[at].inner, &b.types[bt].inner) {
        (
            Struct {
                members: x,
                span: s,
            },
            Struct {
                members: y,
                span: t,
            },
        ) => {
            s == t
                && x.len() == y.len()
                && x.iter().zip(y).all(|(l, r)| {
                    l.offset == r.offset && l.name == r.name && compatible(a, l.ty, b, r.ty)
                })
        }
        (
            Array {
                base: x,
                size: s,
                stride: u,
            },
            Array {
                base: y,
                size: t,
                stride: v,
            },
        ) => s == t && u == v && compatible(a, *x, b, *y),
        (x, y) => x == y,
    }
}

/// Freeze the published resource interface, including inactive bindings and uniform offsets.
fn check_interface(original: &str, source: &str) -> Result<()> {
    let parse = |text: &str| {
        naga::front::wgsl::parse_str(text)
            .map_err(|error| anyhow::anyhow!("{}", error.emit_to_string(text)))
    };
    let a = parse(original)?;
    let b = parse(source)?;
    let count = |m: &naga::Module| {
        m.global_variables
            .iter()
            .filter(|(_, g)| g.binding.is_some())
            .count()
    };
    ensure!(
        count(&a) == count(&b),
        "pipeline layout: binding count changed"
    );
    for (_, expected) in a.global_variables.iter() {
        if let Some(slot) = expected.binding {
            ensure!(
                b.global_variables
                    .iter()
                    .any(|(_, g)| g.binding == Some(slot)
                        && g.space == expected.space
                        && compatible(&a, expected.ty, &b, g.ty)),
                "pipeline layout: incompatible group {} binding {}",
                slot.group,
                slot.binding
            );
        }
    }
    Ok(())
}

/// Build all scene passes together, using the same entry points at startup and during reload.
pub(super) fn scene_pipelines(device: &Device, source: [&str; 4]) -> ScenePipelines {
    let module = |i: usize| {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(SHADER_FILES[i]),
            source: wgpu::ShaderSource::Wgsl(source[i].into()),
        })
    };
    let room = module(0);
    let color = TextureFormat::Rgba8UnormSrgb;
    ScenePipelines {
        room: pipeline(
            device,
            &room,
            "room_vertex",
            Some("room_fragment"),
            color,
            Pass::OpaqueCutout,
        ),
        blend: pipeline(
            device,
            &room,
            "room_vertex",
            Some("blend_fragment"),
            color,
            Pass::Transparency,
        ),
        shadow: pipeline(
            device,
            &room,
            "shadow_vertex",
            Some("shadow_fragment"),
            TextureFormat::Depth32Float,
            Pass::Shadow,
        ),
        outline: pipeline(
            device,
            &module(1),
            "outline_vertex",
            Some("outline_fragment"),
            color,
            Pass::Outline,
        ),
        grade: pipeline(
            device,
            &module(2),
            "grade_vertex",
            Some("grade_fragment"),
            color,
            Pass::Grading,
        ),
    }
}

/// Validate the presentation stage even for an editor with no surface.
pub(super) fn upscale_pipeline(
    device: &Device,
    source: &str,
    format: TextureFormat,
) -> RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(SHADER_FILES[3]),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    pipeline(
        device,
        &shader,
        "blit_vertex",
        Some("blit_fragment"),
        format,
        Pass::Upscale,
    )
}

impl ShaderCompiler {
    /// Isolate candidate failures on the compiling thread and never query a failed layout.
    pub async fn compile(self, sources: [String; 4]) -> Result<ShaderUpdate> {
        for (i, source) in sources.iter().enumerate() {
            check_interface(BUILTIN[i], source).context(SHADER_FILES[i])?;
        }
        let device = &self.device;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let scene = scene_pipelines(device, sources.each_ref().map(String::as_str));
        let [_, _, _, source] = sources;
        let upscale = upscale_pipeline(
            device,
            &source,
            self.format.unwrap_or(TextureFormat::Rgba8UnormSrgb),
        );
        let errors = [
            validation.pop().await,
            internal.pop().await,
            oom.pop().await,
        ];
        if let Some(error) = errors.into_iter().flatten().next() {
            anyhow::bail!("shader pipeline: {error}");
        }
        Ok(ShaderUpdate {
            compiler: self,
            scene,
            upscale,
            source,
        })
    }
}

impl Renderer {
    /// Snapshot only compilation dependencies so the host can keep rendering on the current set.
    pub fn shader_compiler(&self) -> ShaderCompiler {
        ShaderCompiler {
            device: self.device.clone(),
            revision: self.shader_revision,
            surface_generation: self.surface_generation,
            format: self.present.as_ref().map(|p| p.3),
        }
    }

    /// Commit a complete matching set before the next frame; drop all obsolete pending reads.
    pub fn install_shaders(&mut self, update: ShaderUpdate) -> Result<u64> {
        let current = self.shader_compiler();
        ensure!(
            update.compiler.device == current.device
                && update.compiler.revision == current.revision
                && update.compiler.surface_generation == current.surface_generation
                && update.compiler.format == current.format,
            "stale shader update or incompatible renderer"
        );
        let revision = self
            .shader_revision
            .checked_add(1)
            .context("shader revisions exhausted")?;
        self.pipeline = update.scene.room;
        self.shadow_pipeline = update.scene.shadow;
        self.blend_pipeline = update.scene.blend;
        self.outline_pipeline = update.scene.outline;
        self.grade_pipeline = update.scene.grade;
        self.upscale_source = update.source;
        if let Some(present) = &mut self.present {
            present.0 = update.upscale;
        }
        self.targets.slots.clear();
        self.pick = None;
        self.last_output = None;
        self.shader_revision = revision;
        Ok(revision)
    }
}
