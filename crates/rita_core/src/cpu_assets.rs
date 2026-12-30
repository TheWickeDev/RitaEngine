//! CPU 幾何、線性材質與 sRGB 貼圖。資料可在任何 renderer 建立前完成載入。

use crate::identity::AssetGuid;
use anyhow::Result;
use bevy_asset::Asset;
use bevy_ecs::prelude::Component;
use bevy_math::Vec3;
use bevy_reflect::TypePath;
#[cfg(feature = "png-source")]
use image::{ImageFormat, ImageReader, Limits};
pub use rita_render::Vertex;
use rita_render::{AssetKey, RenderMaterial, RenderMesh, RenderObject, RenderTexture};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// 為新發佈的 CPU 資產給予本程序唯一版本，避免舊 World 的快取被誤用。
pub(crate) fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Asset, TypePath, Debug)]
pub struct MeshAsset {
    pub key: AssetKey,
    pub vertices: Arc<[Vertex]>,
    pub indices: Arc<[u32]>,
}

impl MeshAsset {
    /// 產生半邊長為 1 的立方體，每面獨立法線與 UV，從外側看採逆時針繞序。
    pub fn cube() -> Self {
        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);
        for (normal, right) in [
            (Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_X, Vec3::Z),
            (Vec3::Y, Vec3::X),
            (Vec3::NEG_Y, Vec3::X),
            (Vec3::Z, Vec3::X),
            (Vec3::NEG_Z, Vec3::NEG_X),
        ] {
            let up = normal.cross(right);
            let base = vertices.len() as u32;
            for [u, v] in [[0., 1.], [1., 1.], [1., 0.], [0., 0.]] {
                let position = normal + right * (2. * u - 1.) + up * (1. - 2. * v);
                vertices.push(Vertex {
                    position: position.to_array(),
                    normal: normal.to_array(),
                    uv: [u, v],
                });
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Self {
            key: AssetKey { id: 1, revision: 1 },
            vertices: vertices.into(),
            indices: indices.into(),
        }
    }
}

#[derive(Asset, TypePath, Debug)]
pub struct TextureAsset {
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    /// 由左上起逐列排列，RGB 採 sRGB，alpha 為直通值。
    pub rgba8: Arc<[u8]>,
    pub bc1: Option<Arc<[u8]>>,
}

impl TextureAsset {
    /// Consume a checked cooked texture. Source PNG support belongs to development builds only.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        #[cfg(feature = "png-source")]
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Self::decode_png(bytes);
        }
        let t = rita_render::cooked::unpack(bytes)
            .ok_or_else(|| anyhow::anyhow!("invalid RTX1 texture"))?;
        Ok(Self {
            revision: next_revision(),
            width: t.width,
            height: t.height,
            rgba8: t.rgba.into(),
            bc1: t.bc1.map(Arc::from),
        })
    }

    /// 以明確的 PNG 解碼器及尺寸上限載入第一張影像，統一輸出 RGBA8。
    #[cfg(feature = "png-source")]
    pub fn decode_png(bytes: &[u8]) -> Result<Self> {
        anyhow::ensure!(bytes.len() <= 16 * 1024 * 1024, "PNG exceeds 16 MiB");
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(128 * 1024 * 1024);
        let mut reader = ImageReader::with_format(std::io::Cursor::new(bytes), ImageFormat::Png);
        reader.limits(limits);
        let image = reader.decode()?.into_rgba8();
        Ok(Self {
            revision: next_revision(),
            width: image.width(),
            height: image.height(),
            rgba8: image.into_raw().into(),
            bc1: None,
        })
    }

    /// 提供缺檔或格式錯誤時共用的紫黑棋盤格。
    pub fn missing() -> Self {
        Self {
            revision: next_revision(),
            width: 2,
            height: 2,
            bc1: None,
            rgba8: vec![
                255, 0, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 0, 255, 255,
            ]
            .into(),
        }
    }
}

#[derive(Asset, TypePath, Debug, Clone)]
pub struct MaterialAsset {
    pub revision: u64,
    pub options: rita_render::MaterialOptions,
    pub base_color: [f32; 4],
    pub uv_scale: [f32; 2],
    pub texture: Option<Arc<TextureAsset>>,
}

/// 場景節點保留資產識別及共享的 CPU 資料，供後續 render extraction 取用。
#[derive(Component, Clone, Debug)]
pub struct MeshInstance {
    /// 非零可見性遮罩，由遊戲選取要抽取的層。
    pub layers: u32,
    pub mesh: Arc<MeshAsset>,
    pub material_id: AssetGuid,
    pub material: Arc<MaterialAsset>,
}

impl MeshInstance {
    /// Extract immutable render data identically for the live world and read-only scene preview.
    pub fn render_object(
        &self,
        id: crate::identity::SceneEntityId,
        model: [f32; 16],
    ) -> RenderObject {
        let material = &self.material;
        RenderObject {
            id: u128::from_be_bytes(id.0),
            model,
            mesh: RenderMesh {
                key: self.mesh.key,
                vertices: self.mesh.vertices.clone(),
                indices: self.mesh.indices.clone(),
            },
            material: RenderMaterial {
                key: AssetKey {
                    id: u128::from_be_bytes(self.material_id.0),
                    revision: material.revision,
                },
                base_color: material.base_color,
                options: material.options,
                uv_scale: material.uv_scale,
                texture: material.texture.as_ref().map(|image| RenderTexture {
                    revision: image.revision,
                    width: image.width,
                    height: image.height,
                    rgba8: image.rgba8.clone(),
                    bc1: image.bc1.clone(),
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 檢查所有三角形索引、面法線、外向繞序、UV 及立方體尺寸。
    #[test]
    fn cube_faces_point_outward() {
        let mesh = MeshAsset::cube();
        assert_eq!((mesh.vertices.len(), mesh.indices.len()), (24, 36));
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| &mesh.vertices[index as usize]);
            let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.position));
            assert_eq!((q - p).cross(r - p).normalize(), Vec3::from(a.normal));
            for vertex in [a, b, c] {
                assert_eq!(vertex.normal, a.normal);
                assert_eq!(
                    Vec3::from(vertex.normal).dot(Vec3::from(vertex.position)),
                    1.
                );
                assert!(vertex.uv.iter().all(|v| (0.0..=1.0).contains(v)));
            }
        }
    }
}
