//! wgpu-specific requirements and diagnostics. No windowing or platform services.
use super::{MAX_SOURCE, Renderer};
use anyhow::{Result, ensure};
use wgpu::{
    Features, Limits, TextureFormat as Format, TextureFormatFeatureFlags as Flags,
    TextureFormatFeatures, TextureUsages as Uses,
};

const ATTACHMENTS: [Format; 4] = [
    Format::Rgba8UnormSrgb,
    Format::Rgba8Unorm,
    Format::R32Uint,
    Format::Depth32Float,
];

/// Check the formats actually bound by the seven passes and choose device limits and optional queries.
pub(super) fn negotiate(
    available: Limits,
    features: Features,
    allow_timestamps: bool,
    inspect: impl Fn(Format) -> TextureFormatFeatures,
) -> Result<(Limits, Features, &'static str)> {
    for format in ATTACHMENTS {
        let actual = inspect(format);
        let mut uses = Uses::TEXTURE_BINDING | Uses::RENDER_ATTACHMENT | Uses::COPY_SRC;
        let mut flags = Flags::empty();
        if format == Format::Rgba8UnormSrgb {
            uses |= Uses::COPY_DST;
            flags |= Flags::FILTERABLE | Flags::BLENDABLE;
        }
        ensure!(
            actual.allowed_usages.contains(uses) && actual.flags.contains(flags),
            "{format:?} missing usages {:?}, flags {:?}",
            uses - actual.allowed_usages,
            flags - actual.flags
        );
    }
    // This limits preset avoids requiring storage buffers or compute for a graphics-only renderer.
    // It does not enable a GLES backend. Retain the existing desktop asset ceiling when possible.
    let pitch = (MAX_SOURCE.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let staging = u64::from(pitch) * u64::from(MAX_SOURCE.1) + 32;
    let required = Limits {
        max_texture_dimension_2d: available.max_texture_dimension_2d.clamp(MAX_SOURCE.0, 8192),
        max_buffer_size: available.max_buffer_size.clamp(staging, 256 << 20),
        max_color_attachments: 3,
        // wgpu accounts for both RGBA8 render targets at eight bytes and R32Uint at four.
        max_color_attachment_bytes_per_sample: 20,
        ..Limits::downlevel_webgl2_defaults().using_alignment(available.clone())
    };
    let mut missing = Vec::new();
    required.check_limits_with_fail_fn(&available, false, |name, need, have| {
        missing.push(format!("{name} required={need} available={have}"));
    });
    ensure!(missing.is_empty(), "GPU limits: {}", missing.join(", "));
    let (optional, status) = if !allow_timestamps {
        (Features::empty(), "disabled_by_host")
    } else if features.contains(Features::TIMESTAMP_QUERY) {
        (Features::TIMESTAMP_QUERY, "enabled")
    } else {
        (Features::empty(), "unsupported_by_adapter")
    };
    Ok((required, optional, status))
}

/// Select a verified SDR surface profile in adapter preference order, including on recovery.
fn surface_config(
    caps: &wgpu::SurfaceCapabilities,
    limit: u32,
    width: u32,
    height: u32,
) -> Result<wgpu::SurfaceConfiguration> {
    ensure!(
        (1..=limit).contains(&width) && (1..=limit).contains(&height),
        "invalid surface {width}x{height}, max_texture_dimension_2d={limit}"
    );
    ensure!(
        caps.usages.contains(Uses::RENDER_ATTACHMENT),
        "surface lacks RENDER_ATTACHMENT"
    );
    ensure!(
        caps.present_modes.contains(&wgpu::PresentMode::Fifo),
        "surface lacks FIFO vsync: {:?}",
        caps.present_modes
    );
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| matches!(f, Format::Rgba8UnormSrgb | Format::Bgra8UnormSrgb))
        .ok_or_else(|| anyhow::anyhow!("no RGBA8/BGRA8 sRGB surface format: {:?}", caps.formats))?;
    let alpha_mode = caps
        .alpha_modes
        .first()
        .copied()
        .ok_or_else(|| anyhow::anyhow!("surface has no alpha mode"))?;
    Ok(wgpu::SurfaceConfiguration {
        usage: Uses::RENDER_ATTACHMENT,
        format,
        width,
        height,
        alpha_mode,
        color_space: wgpu::SurfaceColorSpace::Auto,
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        view_formats: vec![],
    })
}

impl Renderer {
    /// Retire frame references and pending maps even when the next surface has identical dimensions.
    pub fn release_surface(&mut self) {
        if self.present.is_none()
            && self.last_output.is_none()
            && self.pick.is_none()
            && self.targets.slots.is_empty()
        {
            return;
        }
        self.present = None;
        self.targets.slots.clear();
        self.pick = None;
        self.last_output = None;
        self.target_generation += 1;
    }

    /// Re-query the surface, publish a new generation only after successful configuration.
    pub fn configure_surface(
        &mut self,
        surface: &wgpu::Surface<'_>,
        width: u32,
        height: u32,
    ) -> Result<wgpu::SurfaceConfiguration> {
        self.check_errors()?;
        let caps = surface.get_capabilities(&self.adapter);
        let config = surface_config(
            &caps,
            self.device.limits().max_texture_dimension_2d,
            width,
            height,
        )?;
        self.release_surface();
        surface.configure(&self.device, &config);
        self.check_errors()?;
        self.configure_present(config.format)?;
        Ok(config)
    }

    /// Summarize negotiated device limits separately from hardware maxima and the current surface.
    pub fn capability_report(&self) -> serde_json::Value {
        let info = self.adapter.get_info();
        let supported = self.adapter.features();
        let limits = |l: Limits| {
            serde_json::json!({
                "max_texture_dimension_2d": l.max_texture_dimension_2d,
                "max_color_attachments": l.max_color_attachments,
                "max_color_attachment_bytes_per_sample": l.max_color_attachment_bytes_per_sample,
                "max_buffer_size": l.max_buffer_size, "max_bind_groups": l.max_bind_groups,
                "max_uniform_buffer_binding_size": l.max_uniform_buffer_binding_size,
            })
        };
        serde_json::json!({
            "backend": format!("{:?}",info.backend), "adapter": info.name,
            "driver":info.driver_info, "adapter_limits": limits(self.adapter.limits()),
            "device_limits": limits(self.device.limits()), "timestamps":self.timestamp_status,
            "timestamp_supported":supported.contains(Features::TIMESTAMP_QUERY),
            "bc1_enabled":self.device.features().contains(Features::TEXTURE_COMPRESSION_BC),
            "bc1_uploads":self.cache_stats().bc1_uploads,
            "compression_supported":{
                "bc":supported.contains(Features::TEXTURE_COMPRESSION_BC),
                "etc2":supported.contains(Features::TEXTURE_COMPRESSION_ETC2),
                "astc":supported.contains(Features::TEXTURE_COMPRESSION_ASTC)
            },
            "attachments": ATTACHMENTS.map(|f|format!("{f:?}")),
            "surface_generation":self.surface_generation, "target_generation": self.target_generation,
            "present_format":self.present.as_ref().map(|p|format!("{:?}",p.3))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reject missing rendering, sampling or copy support and report the specific offending format.
    #[test]
    fn required_formats() {
        for broken in ATTACHMENTS {
            let err = negotiate(Limits::default(), Features::empty(), true, |format| {
                let mut caps = format.guaranteed_format_features(Features::empty());
                if format == broken {
                    caps.allowed_usages.remove(Uses::COPY_SRC);
                }
                caps
            })
            .unwrap_err();
            assert!(err.to_string().contains(&format!("{broken:?}")));
            assert!(err.to_string().contains("COPY_SRC"));
        }
        for missing in [Flags::BLENDABLE, Flags::FILTERABLE] {
            assert!(
                negotiate(Limits::default(), Features::empty(), true, |format| {
                    let mut caps = format.guaranteed_format_features(Features::empty());
                    caps.flags.remove(missing);
                    caps
                })
                .is_err()
            );
        }
    }

    /// Check precise limit diagnostics, lower capacity devices, unsupported and disabled queries.
    #[test]
    fn profile_limits_and_queries() {
        let inspect = |format: Format| format.guaranteed_format_features(Features::empty());
        let low = Limits {
            max_color_attachments: 2,
            max_color_attachment_bytes_per_sample: 19,
            max_texture_dimension_2d: 3839,
            max_buffer_size: 3840 * 2160 * 4 + 31,
            ..Limits::default()
        };
        let err = negotiate(low, Features::empty(), true, inspect)
            .unwrap_err()
            .to_string();
        for field in [
            "max_color_attachments",
            "max_color_attachment_bytes_per_sample",
            "max_texture_dimension_2d",
            "max_buffer_size",
        ] {
            assert!(err.contains(field), "{err}");
        }
        let limits = Limits {
            max_texture_dimension_2d: 4096,
            max_buffer_size: 64 << 20,
            ..Limits::default()
        };
        let (request, features, status) =
            negotiate(limits, Features::empty(), true, inspect).unwrap();
        assert_eq!(request.max_texture_dimension_2d, 4096);
        assert_eq!(request.max_buffer_size, 64 << 20);
        assert_eq!(
            (features, status),
            (Features::empty(), "unsupported_by_adapter")
        );
        for allow in [false, true] {
            let (_, features, status) =
                negotiate(Limits::default(), Features::TIMESTAMP_QUERY, allow, inspect).unwrap();
            assert_eq!(features.contains(Features::TIMESTAMP_QUERY), allow);
            assert_eq!(status, if allow { "enabled" } else { "disabled_by_host" });
        }
    }

    /// Refuse incompatible or empty surfaces and never choose an unrelated sRGB texture format.
    #[test]
    fn surface_negotiation() {
        let mut caps = wgpu::SurfaceCapabilities {
            formats: vec![
                Format::Rgba8Unorm,
                Format::Bgra8UnormSrgb,
                Format::Rgba8UnormSrgb,
            ],
            present_modes: vec![wgpu::PresentMode::Fifo],
            ..Default::default()
        };
        let choose = |c: &wgpu::SurfaceCapabilities| surface_config(c, 4096, 1280, 720);
        assert_eq!(choose(&caps).unwrap().format, Format::Bgra8UnormSrgb);
        for size in [0, 4097] {
            assert!(surface_config(&caps, 4096, size, 720).is_err());
        }
        caps.formats.truncate(1);
        assert!(choose(&caps).is_err());
        caps.formats.push(Format::Rgba8UnormSrgb);
        assert_eq!(choose(&caps).unwrap().format, Format::Rgba8UnormSrgb);
        caps.usages = Uses::COPY_SRC;
        assert!(choose(&caps).is_err());
        caps.usages = Uses::RENDER_ATTACHMENT;
        caps.present_modes.clear();
        assert!(choose(&caps).is_err());
        caps.present_modes.push(wgpu::PresentMode::Fifo);
        caps.alpha_modes.clear();
        assert!(choose(&caps).is_err());
    }
}
