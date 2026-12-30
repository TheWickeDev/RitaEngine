//! 僅由 Windows Editor 解析 glTF 2.0，不取得專案或 GPU 的可變參照。
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use bevy_math::{EulerRot, Mat4, Vec3};
use gltf::{
    Gltf,
    mesh::{Mode, Semantic},
};
use std::collections::HashSet;

/// 從 GLB、base64 或同資產樹的相對 .bin 取得資料，限制總量並核對 view 和 accessor。
fn buffers(
    root: &Path,
    path: &str,
    file: &Gltf,
    deps: &mut BTreeMap<String, String>,
) -> Result<Vec<Vec<u8>>> {
    let mut data = Vec::new();
    let mut budget = 16 << 20;
    for buffer in file.buffers() {
        ensure!(
            buffer.length() > 0 && buffer.length() <= budget,
            "invalid buffer length or total exceeds 16 MiB"
        );
        let bytes = match buffer.source() {
            gltf::buffer::Source::Bin => file.blob.clone().context("missing GLB binary")?,
            gltf::buffer::Source::Uri(uri) => {
                if let Some(encoded) = uri
                    .strip_prefix("data:application/octet-stream;base64,")
                    .or_else(|| uri.strip_prefix("data:application/gltf-buffer;base64,"))
                {
                    STANDARD.decode(encoded)?
                } else {
                    ensure!(
                        uri.ends_with(".bin")
                            && !uri.contains(['%', '?', '#', ':', '\\'])
                            && !uri.starts_with('/'),
                        "unsupported buffer URI {uri}"
                    );
                    let key = path
                        .rsplit_once('/')
                        .map_or_else(|| uri.to_owned(), |(dir, _)| format!("{dir}/{uri}"));
                    let bytes = read(&resolve(root, &key)?, budget as u64)?;
                    let hash = digest(&bytes);
                    if let Some(prev) = deps.insert(key, hash.clone()) {
                        ensure!(prev == hash, "buffer changed during import")
                    }
                    bytes
                }
            }
        };
        ensure!(
            bytes.len() >= buffer.length() && bytes.len() <= budget,
            "truncated or oversized buffer"
        );
        budget -= bytes.len();
        data.push(bytes);
    }
    for v in file.views() {
        ensure!(
            v.offset()
                .checked_add(v.length())
                .is_some_and(|n| n <= v.buffer().length()),
            "bufferView outside buffer"
        );
    }
    for a in file.accessors() {
        let v = a.view().context("missing accessor view")?;
        let stride = v.stride().unwrap_or(a.size());
        ensure!(
            a.sparse().is_none()
                && a.count() > 0
                && stride >= a.size()
                && (a.count() - 1)
                    .checked_mul(stride)
                    .and_then(|n| n.checked_add(a.size()))
                    .and_then(|n| n.checked_add(a.offset()))
                    .is_some_and(|n| n <= v.length()),
            "sparse or out-of-bounds accessor {}",
            a.index()
        );
    }
    Ok(data)
}

/// 讀一個三角形 primitive，索引缺省時按順序建立，法線缺省時展開為逐面法線。
fn geometry(
    p: gltf::Primitive<'_>,
    buffers: &[Vec<u8>],
    part: &mut Part,
    budget: &mut usize,
) -> Result<()> {
    ensure!(
        p.mode() == Mode::Triangles && p.morph_targets().next().is_none(),
        "expected static TRIANGLES without morph targets"
    );
    for (semantic, _) in p.attributes() {
        ensure!(
            matches!(
                semantic,
                Semantic::Positions | Semantic::Normals | Semantic::TexCoords(0)
            ),
            "unsupported attribute {semantic:?}"
        );
    }
    let mat = p.material();
    let pbr = mat.pbr_metallic_roughness();
    ensure!(
        mat.alpha_mode() == gltf::material::AlphaMode::Opaque
            && !mat.double_sided()
            && mat.emissive_factor() == [0.; 3]
            && (mat.unlit() || (pbr.metallic_factor() == 1. && pbr.roughness_factor() == 1.)),
        "only opaque baseColorFactor and KHR_materials_unlit are supported"
    );
    part.base_color = pbr.base_color_factor();
    part.unlit = mat.unlit();
    let count = p
        .get(&Semantic::Positions)
        .context("missing POSITION")?
        .count();
    let size = p.indices().map_or(count, |a| a.count());
    ensure!(
        size.is_multiple_of(3) && size + count <= *budget,
        "invalid triangle count or model exceeds geometry budget"
    );
    *budget -= size + count;
    let r = p.reader(|b| Some(&buffers[b.index()]));
    let pos: Vec<_> = r.read_positions().context("invalid POSITION")?.collect();
    let normals = r.read_normals().map(|it| it.collect::<Vec<_>>());
    let uv = r
        .read_tex_coords(0)
        .map(|it| it.into_f32().collect::<Vec<_>>());
    ensure!(
        pos.len() == count
            && normals.as_ref().is_none_or(|v| v.len() == count)
            && uv.as_ref().is_none_or(|v| v.len() == count),
        "attribute count mismatch"
    );
    let indices: Vec<_> = if p.indices().is_some() {
        r.read_indices()
            .context("invalid indices")?
            .into_u32()
            .collect()
    } else {
        (0..count as u32).collect()
    };
    ensure!(
        indices.len() == size && indices.iter().all(|&i| (i as usize) < count),
        "triangle index out of bounds"
    );
    let vertex = |i: usize, [nx, ny, nz]: [f32; 3]| {
        let [x, y, z] = pos[i];
        let [u, v] = uv.as_ref().map_or([0.; 2], |t| t[i]);
        [x, y, z, nx, ny, nz, u, v]
    };
    if let Some(normals) = normals {
        part.vertices = normals
            .into_iter()
            .enumerate()
            .map(|(i, n)| vertex(i, n))
            .collect();
        part.indices = indices;
    } else {
        for tri in indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(pos[tri[k] as usize]));
            let n = (b - a)
                .cross(c - a)
                .try_normalize()
                .context("degenerate triangle without normals")?
                .to_array();
            part.vertices
                .extend(tri.iter().map(|&i| vertex(i as usize, n)));
        }
        part.indices = (0..size as u32).collect();
    }
    Ok(())
}

/// 迭代走訪唯一場景，將純群組折入最近可繪節點，拒絕重訪、鏡射和不可表達的剪切。
pub(super) fn parse(
    root: &Path,
    model: &mut Model,
    previous: &BTreeMap<String, String>,
) -> Result<()> {
    let bytes = read(&resolve(root, &model.path)?, 16 << 20)?;
    model.digest = digest(&bytes);
    let file = Gltf::from_slice(&bytes).context("invalid glTF 2.0")?;
    ensure!(
        file.as_json().asset.version == "2.0" && file.scenes().len() == 1,
        "expected glTF 2.0 with one scene"
    );
    for ext in file.extensions_used() {
        ensure!(ext == "KHR_materials_unlit", "unsupported extension {ext}")
    }
    ensure!(
        file.animations().len() == 0
            && file.skins().len() == 0
            && file.cameras().len() == 0
            && file.images().len() == 0
            && file.textures().len() == 0,
        "animations, skins, cameras and textures are unsupported"
    );
    let buffers = buffers(root, &model.path, &file, &mut model.dependencies)?;
    let mut stack: Vec<_> = file
        .scenes()
        .next()
        .unwrap()
        .nodes()
        .map(|n| (n, None, Mat4::IDENTITY))
        .collect();
    let mut seen = HashSet::new();
    let single = file.nodes().filter(|n| n.mesh().is_some()).count() == 1;
    let mut budget = 500_000;
    while let Some((node, mut parent, group)) = stack.pop() {
        ensure!(
            seen.len() < 1024 && seen.insert(node.index()),
            "cycle, shared node or too many nodes"
        );
        let mut local = group * Mat4::from_cols_array_2d(&node.transform().matrix());
        ensure!(
            local.is_finite() && local.determinant() > 0. && local.determinant().is_finite(),
            "invalid or reflected transform"
        );
        if let Some(mesh) = node.mesh() {
            ensure!(
                model.parts.len() < 64 && mesh.primitives().len() == 1,
                "expected up to 64 mesh nodes with one primitive each"
            );
            let name = node
                .name()
                .or(mesh.name())
                .or(single.then_some("#single"))
                .context("multiple meshes require unique stable names")?
                .to_owned();
            let (s, q, t) = local.to_scale_rotation_translation();
            ensure!(
                Mat4::from_scale_rotation_translation(s, q, t).abs_diff_eq(local, 0.0001),
                "unsupported shear on {name}"
            );
            let (x, y, z) = q.to_euler(EulerRot::XYZ);
            let mut part = Part {
                guid: previous.get(&name).cloned().unwrap_or_else(new_id),
                name: name.clone(),
                parent,
                translation: t.to_array(),
                scale: s.to_array(),
                rotation_degrees: [x, y, z].map(f32::to_degrees),
                base_color: [1.; 4],
                unlit: false,
                vertices: vec![],
                indices: vec![],
            };
            geometry(
                mesh.primitives().next().unwrap(),
                &buffers,
                &mut part,
                &mut budget,
            )
            .with_context(|| format!("mesh {name}"))?;
            model.parts.push(part);
            local = Mat4::IDENTITY;
            parent = Some(name);
        }
        stack.extend(node.children().map(|n| (n, parent.clone(), local)));
    }
    ensure!(
        !model.parts.is_empty() && seen.len() == file.nodes().len(),
        "empty or unreachable nodes"
    );
    ensure!(
        previous
            .keys()
            .all(|key| model.parts.iter().any(|p| &p.name == key)),
        "removed or renamed part: import as a new model"
    );
    Ok(())
}
