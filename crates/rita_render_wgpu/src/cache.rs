//! 每個 wgpu device 獨有的駐留資源。快取只保存 GPU 物件、版本與局部包圍盒。

use anyhow::{Result, ensure};
use bevy_math::{Mat4, Vec3};
use rita_render::{AlphaMode, passes::Pass};
use rita_render::{AssetKey, RenderFrame, RenderMesh, RenderObject, RenderTexture};
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

/// 局部空間的軸對齊包圍盒，同一版本的所有實例共用。
struct Bounds {
    center: Vec3,
    half: Vec3,
}

impl Bounds {
    /// 把 WebGPU 的六個裁切平面拉回局部空間，僅在整盒位於某平面外時剔除。
    fn outside(&self, clip: Mat4) -> bool {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| clip.row(i));
        // x、y 為 ±w，z 為 0..w。保留貼邊和可能因浮點誤差跨面的物件。
        [w + x, w - x, w + y, w - y, z, w - z]
            .into_iter()
            .any(|plane| {
                let n = plane.truncate();
                let radius = n.abs().dot(self.half);
                let tolerance = 8.
                    * f32::EPSILON
                    * (1. + n.abs().dot(self.center.abs()) + plane.w.abs() + radius);
                n.dot(self.center) + plane.w + radius < -tolerance
            })
    }
}

struct Geometry {
    bounds: Bounds,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Instance {
    transform: [f32; 16],
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct MaterialKey {
    asset: AssetKey,
    texture: Option<(u64, bool)>,
    options: rita_render::MaterialOptions,
}

#[derive(PartialEq)]
struct Draw {
    object: u128,
    mesh: AssetKey,
    material: MaterialKey,
}

impl Draw {
    /// 只保留 GPU 資源選擇所需的識別與版本，讓相機或矩陣變更沿用原繪製清單。
    fn from_object(object: &RenderObject) -> Self {
        Self {
            object: object.id,
            mesh: object.mesh.key,
            material: MaterialKey {
                asset: object.material.key,
                options: object.material.options,
                texture: object
                    .material
                    .texture
                    .as_ref()
                    .map(|image| (image.revision, object.material.options.mipmaps)),
            },
        }
    }
}

/// 駐留筆數、本幀剔除數及累計上傳次數，供實機驗收共用、修改、刪除的生命週期。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CacheStats {
    pub meshes: usize,
    pub textures: usize,
    pub materials: usize,
    pub objects: usize,
    pub culled: usize,
    pub mesh_uploads: u64,
    pub texture_uploads: u64,
    pub bc1_uploads: u64,
    pub material_uploads: u64,
    pub transform_uploads: u64,
}

pub(super) struct SceneCache {
    meshes: HashMap<AssetKey, Geometry>,
    textures: HashMap<Option<(u64, bool)>, wgpu::TextureView>,
    materials: HashMap<MaterialKey, wgpu::BindGroup>,
    objects: HashMap<u128, Instance>,
    draws: Vec<Draw>,
    samplers: [wgpu::Sampler; 3],
    object_layout: wgpu::BindGroupLayout,
    transparent: Vec<(f32, u128, usize)>,
    material_layout: wgpu::BindGroupLayout,
    pub stats: CacheStats,
}

/// 以固定欄位順序封裝 f32，避免依賴 Rust 結構的記憶體布局。
pub(super) fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

/// 首次上傳網格版本時檢查索引及有限座標，在封裝頂點時求局部包圍盒。
fn upload_mesh(device: &wgpu::Device, mesh: &RenderMesh) -> Result<Geometry> {
    let limit = device.limits().max_buffer_size.min(isize::MAX as u64);
    ensure!(
        mesh.vertices.len() as u64 <= limit / 32 && mesh.indices.len() as u64 <= limit / 4,
        "mesh {:?} exceeds max_buffer_size {limit}",
        mesh.key
    );
    let count = u32::try_from(mesh.indices.len())?;
    ensure!(
        count > 0 && count.is_multiple_of(3),
        "invalid triangle count"
    );
    ensure!(
        mesh.indices
            .iter()
            .all(|i| (*i as usize) < mesh.vertices.len()),
        "mesh index out of bounds"
    );
    let mut vertices = Vec::with_capacity(mesh.vertices.len() * 32);
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.vertices.iter() {
        let point = Vec3::from_array(vertex.position);
        ensure!(point.is_finite(), "non-finite mesh position");
        min = min.min(point);
        max = max.max(point);
        for value in vertex
            .position
            .into_iter()
            .chain(vertex.normal)
            .chain(vertex.uv)
        {
            vertices.extend_from_slice(&value.to_ne_bytes());
        }
    }
    let indices: Vec<_> = mesh.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
    Ok(Geometry {
        bounds: Bounds {
            center: min * 0.5 + max * 0.5,
            half: max * 0.5 - min * 0.5,
        },
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene vertices"),
            contents: &vertices,
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene indices"),
            contents: &indices,
            usage: wgpu::BufferUsages::INDEX,
        }),
        count,
    })
}

use rita_render::cooked::{bc1_len, next_mip};

/// Upload an sRGB albedo, optionally building all levels. Missing albedo shares a white pixel.
fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: Option<&RenderTexture>,
    mipmaps: bool,
) -> Result<wgpu::TextureView> {
    let (width, height, rgba): (u32, u32, &[u8]) = match image {
        Some(image) => (image.width, image.height, &image.rgba8),
        None => (1, 1, &[255; 4]),
    };
    let limit = device.limits().max_texture_dimension_2d;
    ensure!(
        (1..=limit).contains(&width)
            && (1..=limit).contains(&height)
            && u64::from(width) * u64::from(height) * 4 == rgba.len() as u64,
        "invalid RGBA dimensions"
    );
    let levels = if mipmaps {
        width.max(height).ilog2() + 1
    } else {
        1
    };
    let mut compressed = image.and_then(|i| i.bc1.as_deref()).filter(|_| {
        device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    });
    if let Some(data) = compressed {
        ensure!(
            Some(data.len()) == bc1_len(width, height)
                && rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "invalid BC1 chain"
        );
    }
    let format = if compressed.is_some() {
        wgpu::TextureFormat::Bc1RgbaUnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8UnormSrgb
    };
    let texture = super::texture(
        device,
        width,
        height,
        format,
        levels,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let mut pixels = std::borrow::Cow::Borrowed(rgba);
    let (mut w, mut h) = (width, height);
    for level in 0..levels {
        let (data, pitch, extent_w, extent_h) = if let Some(rest) = compressed {
            let pitch = w.div_ceil(4) * 8;
            let (block, tail) = rest.split_at((pitch * h.div_ceil(4)) as usize);
            compressed = Some(tail);
            (block, pitch, w.next_multiple_of(4), h.next_multiple_of(4))
        } else {
            (pixels.as_ref(), w * 4, w, h)
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..texture.as_image_copy()
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: extent_w,
                height: extent_h,
                depth_or_array_layers: 1,
            },
        );
        if level + 1 < levels {
            if compressed.is_none() {
                pixels = std::borrow::Cow::Owned(next_mip(&pixels, w, h));
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
    }
    Ok(texture.create_view(&Default::default()))
}

impl SceneCache {
    /// 綁定 room pipeline 的兩組布局與 nearest／linear repeat 取樣器。
    pub fn new(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline) -> Self {
        Self {
            meshes: HashMap::new(),
            textures: HashMap::new(),
            materials: HashMap::new(),
            objects: HashMap::new(),
            draws: Vec::new(),
            stats: CacheStats::default(),
            samplers: {
                use wgpu::FilterMode::{Linear, Nearest};
                [(Nearest, Nearest), (Nearest, Linear), (Linear, Linear)].map(|(mag, min)| {
                    device.create_sampler(&wgpu::SamplerDescriptor {
                        mag_filter: mag,
                        min_filter: min,
                        mipmap_filter: if min == wgpu::FilterMode::Linear {
                            wgpu::MipmapFilterMode::Linear
                        } else {
                            wgpu::MipmapFilterMode::Nearest
                        },
                        address_mode_u: wgpu::AddressMode::Repeat,
                        address_mode_v: wgpu::AddressMode::Repeat,
                        ..Default::default()
                    })
                })
            },
            object_layout: pipeline.get_bind_group_layout(1),
            transparent: Vec::new(),
            material_layout: pipeline.get_bind_group_layout(2),
        }
    }

    /// 先驗證整幀，再依版本補齊資產、更新移動物件，最後釋放失去引用的快取。
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &RenderFrame,
    ) -> Result<()> {
        anyhow::ensure!(
            frame.objects.len() < u32::MAX as usize,
            "object ID range exhausted"
        );
        if self.draws.len() == frame.objects.len()
            && self
                .draws
                .iter()
                .zip(&frame.objects)
                .all(|(draw, object)| *draw == Draw::from_object(object))
        {
            self.update_transforms(queue, frame);
            return Ok(());
        }
        let mut objects = HashSet::new();
        let mut meshes = HashSet::new();
        let mut materials = HashSet::new();
        let mut textures = HashSet::new();
        let mut draws = Vec::with_capacity(frame.objects.len());
        for object in &frame.objects {
            ensure!(
                objects.insert(object.id),
                "duplicate render object {:032x}",
                object.id
            );
            let draw = Draw::from_object(object);
            meshes.insert(draw.mesh);
            materials.insert(draw.material);
            textures.insert(draw.material.texture);
            draws.push(draw);
        }
        // 先暫存可能失敗的上傳，壞的輸入不會改動上一份可用的繪製清單。
        let mut new_meshes = HashMap::new();
        let mut new_textures = HashMap::new();
        for (object, draw) in frame.objects.iter().zip(&draws) {
            if !self.meshes.contains_key(&draw.mesh)
                && let std::collections::hash_map::Entry::Vacant(entry) =
                    new_meshes.entry(draw.mesh)
            {
                entry.insert(upload_mesh(device, &object.mesh)?);
            }
            if !self.textures.contains_key(&draw.material.texture)
                && let std::collections::hash_map::Entry::Vacant(entry) =
                    new_textures.entry(draw.material.texture)
            {
                entry.insert(upload_texture(
                    device,
                    queue,
                    object.material.texture.as_ref(),
                    draw.material.options.mipmaps,
                )?);
            }
        }
        self.stats.mesh_uploads += new_meshes.len() as u64;
        self.stats.texture_uploads += new_textures.len() as u64;
        self.stats.bc1_uploads += new_textures
            .values()
            .filter(|view| view.texture().format() == wgpu::TextureFormat::Bc1RgbaUnormSrgb)
            .count() as u64;
        self.meshes.extend(new_meshes);
        self.textures.extend(new_textures);
        for (object, draw) in frame.objects.iter().zip(&draws) {
            self.materials.entry(draw.material).or_insert_with(|| {
                self.stats.material_uploads += 1;
                let mut values = [0.; 12];
                values[..4].copy_from_slice(&object.material.base_color);
                values[4..6].copy_from_slice(&object.material.uv_scale);
                values[6] = f32::from(draw.material.options.unlit);
                values[7] = f32::from(draw.material.options.no_outline);
                if let AlphaMode::Cutout(threshold) = draw.material.options.alpha {
                    values[8] = f32::from(threshold) / 255.;
                }
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("material"),
                    contents: &floats(&values),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("material"),
                    layout: &self.material_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(
                                &self.textures[&draw.material.texture],
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(
                                &self.samplers[if draw.material.options.linear_filter {
                                    2
                                } else {
                                    usize::from(draw.material.options.smooth_minification)
                                }],
                            ),
                        },
                    ],
                })
            });
            self.objects.entry(object.id).or_insert_with(|| {
                self.stats.transform_uploads += 1;
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("model"),
                    contents: &floats(&object.model),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
                let bind_model = |layout| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("model"),
                        layout,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buffer.as_entire_binding(),
                        }],
                    })
                };
                let bind = bind_model(&self.object_layout);
                Instance {
                    transform: object.model,
                    buffer,
                    bind,
                }
            });
        }
        self.update_transforms(queue, frame);
        self.objects.retain(|id, _| objects.contains(id));
        self.materials.retain(|key, _| materials.contains(key));
        self.textures.retain(|key, _| textures.contains(key));
        self.meshes.retain(|key, _| meshes.contains(key));
        self.stats.culled = 0;
        self.stats.objects = self.objects.len();
        self.stats.meshes = self.meshes.len();
        self.stats.textures = self.textures.len();
        self.stats.materials = self.materials.len();
        self.draws = draws;
        Ok(())
    }

    /// 同步有變動的世界矩陣，每個移動中的物件最多寫入一次。
    fn update_transforms(&mut self, queue: &wgpu::Queue, frame: &RenderFrame) {
        for object in &frame.objects {
            let instance = self
                .objects
                .get_mut(&object.id)
                .expect("prepared scene object");
            if instance.transform != object.model {
                self.stats.transform_uploads += 1;
                queue.write_buffer(&instance.buffer, 0, &floats(&object.model));
                instance.transform = object.model;
            }
        }
    }

    /// Decode a one-based, pre-culling draw index; zero denotes the background.
    pub fn object_id(&self, index: u32) -> Option<u128> {
        self.draws
            .get(index.checked_sub(1)? as usize)
            .map(|draw| draw.object)
    }

    /// 檢查當前快照是否需要透明階段，供沿用場景的 draw 驗證。
    pub fn has_blend(&self) -> bool {
        self.draws
            .iter()
            .any(|d| d.material.options.alpha == AlphaMode::Blend)
    }

    /// 相機剔除時保留透明項的原始索引，依包圍盒中心投影深度由遠至近畫出。
    pub fn encode(&mut self, pass: &mut wgpu::RenderPass<'_>, view_projection: Mat4, stage: Pass) {
        if stage == Pass::Transparency {
            self.transparent
                .sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for &(_, _, index) in &self.transparent {
                self.encode_object(pass, index);
            }
            return;
        }
        let shadow = stage == Pass::Shadow;
        if !shadow {
            self.stats.culled = 0;
            self.transparent.clear();
        }
        for (index, draw) in self.draws.iter().enumerate() {
            let blend = draw.material.options.alpha == AlphaMode::Blend;
            if shadow && blend {
                continue;
            }
            let bounds = &self.meshes[&draw.mesh].bounds;
            let matrix =
                view_projection * Mat4::from_cols_array(&self.objects[&draw.object].transform);
            if bounds.outside(matrix) {
                if !shadow {
                    self.stats.culled += 1;
                }
                continue;
            }
            if blend {
                let center = matrix * bounds.center.extend(1.);
                self.transparent
                    .push((center.z / center.w.max(f32::EPSILON), draw.object, index));
            } else {
                self.encode_object(pass, index);
            }
        }
    }

    /// 三個幾何階段共用模型與材質布局，ID 始終使用快照的一基序號。
    fn encode_object(&self, pass: &mut wgpu::RenderPass<'_>, index: usize) {
        let draw = &self.draws[index];
        let mesh = &self.meshes[&draw.mesh];
        pass.set_bind_group(1, &self.objects[&draw.object].bind, &[]);
        pass.set_bind_group(2, &self.materials[&draw.material], &[]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        let id = index as u32 + 1;
        pass.draw_indexed(0..mesh.count, 0, id..id + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 六面都拒絕完全在外的盒子，貼邊保留，近平面採 WebGPU 的 z = 0。
    #[test]
    fn clip_planes_keep_touching_bounds() {
        let bounds = Bounds {
            center: Vec3::ZERO,
            half: Vec3::splat(0.125),
        };
        let middle = Vec3::Z * 0.5;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let edge = if axis == Vec3::Z { 0.5 } else { 1. };
            for sign in [-1., 1.] {
                let shift = axis * sign;
                let touching = middle + shift * (edge + 0.125);
                assert!(!bounds.outside(Mat4::from_translation(touching)));
                assert!(bounds.outside(Mat4::from_translation(touching + shift * 0.01)));
            }
        }
    }

    /// 驗證非原點包圍盒、旋轉與非均勻縮放，及透視相機背後和包住相機的情況。
    #[test]
    fn transformed_boxes_cross_frustum() {
        let bounds = Bounds {
            center: Vec3::Y,
            half: Vec3::new(0.1, 0.5, 0.1),
        };
        let model = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
            * Mat4::from_scale(Vec3::new(1., 2., 1.));
        assert!(!bounds.outside(Mat4::from_translation(Vec3::Z * 0.5) * model));
        assert!(bounds.outside(Mat4::from_translation(Vec3::new(-0.2, 0., 0.5)) * model));
        let projection = bevy_math::proj::perspective(1., 1., 0.1, 100.);
        assert!(bounds.outside(projection * Mat4::from_translation(Vec3::Z * 2.)));
        let room = Bounds {
            center: Vec3::ZERO,
            half: Vec3::splat(200.),
        };
        assert!(!room.outside(projection));
    }
}
