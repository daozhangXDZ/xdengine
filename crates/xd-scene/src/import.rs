//! Bounded, memory-only GLB loading. No URI fetches or implicit filesystem reads.
use crate::{Address, Image, Material, Mesh, Model, Primitive, Sampling, Vertex, valid_color};
use glam::Mat4;
use gltf::{
    Gltf, Semantic,
    accessor::{DataType, Dimensions},
};
use std::io::Cursor;

pub const MAX_GLB_BYTES: usize = 32 * 1024 * 1024;

pub fn load_glb(bytes: &[u8]) -> Result<Model, String> {
    if bytes.len() > MAX_GLB_BYTES
        || bytes.len() < 12
        || &bytes[0..4] != b"glTF"
        || u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize != bytes.len()
    {
        return Err("expected GLB with valid length up to 32 MiB".into());
    }
    let gltf = Gltf::from_slice(bytes).map_err(|e| format!("GLB: {e}"))?;
    let doc = &gltf.document;
    let data = gltf.blob.as_deref().ok_or("GLB: missing BIN chunk")?;
    if let Some(ext) = doc
        .extensions_required()
        .find(|name| *name != "KHR_materials_unlit")
    {
        return Err(format!("unsupported required extension {ext}"));
    }
    let buffer = doc.buffers().next().ok_or("missing buffer")?;
    if doc.buffers().len() != 1
        || !matches!(buffer.source(), gltf::buffer::Source::Bin)
        || buffer.length() > data.len()
    {
        return Err("expected one embedded buffer".into());
    }
    for v in doc.views() {
        if v.offset()
            .checked_add(v.length())
            .is_none_or(|end| end > buffer.length())
        {
            return Err(format!("bufferViews[{}]: outside BIN", v.index()));
        }
    }
    for a in doc.accessors() {
        let v = a
            .view()
            .ok_or_else(|| format!("accessors[{}]: expected bufferView", a.index()))?;
        let stride = v.stride().unwrap_or(a.size());
        let end = a
            .count()
            .checked_sub(1)
            .and_then(|x| x.checked_mul(stride))
            .and_then(|x| x.checked_add(a.size()))
            .and_then(|x| x.checked_add(a.offset()));
        if a.sparse().is_some()
            || stride < a.size()
            || stride > 252
            || end.is_none_or(|e| e > v.length())
        {
            return Err(format!(
                "accessors[{}]: invalid count/stride/range or sparse input",
                a.index()
            ));
        }
    }

    let mut model = Model::default();
    let mut pixels = 0u64;
    for image in doc.images() {
        let gltf::image::Source::View { view, mime_type } = image.source() else {
            return Err("expected embedded images".into());
        };
        let format = match mime_type {
            "image/png" => image::ImageFormat::Png,
            "image/jpeg" => image::ImageFormat::Jpeg,
            _ => return Err(format!("images[{}]: expected PNG/JPEG", image.index())),
        };
        let slice = &data[view.offset()..view.offset() + view.length()];
        let reader = || image::ImageReader::with_format(Cursor::new(slice), format);
        let err = |e| format!("images[{}]: {e}", image.index());
        let (width, height) = reader().into_dimensions().map_err(err)?;
        pixels += u64::from(width) * u64::from(height);
        if width > 4096 || height > 4096 || pixels > 16_777_216 {
            return Err(format!("images[{}]: image budget exceeded", image.index()));
        }
        let rgba = reader().decode().map_err(err)?.into_rgba8().into_raw();
        model.images.push(Image {
            width,
            height,
            rgba,
        });
    }

    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or("missing scene")?;
    let mut stack: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    stack.reverse();
    let mut seen = vec![false; doc.nodes().len()];
    let mut lookup = vec![None; doc.meshes().len()];
    let mut vertices = 0;
    let mut indices = 0;
    let mut instances = 0;
    while let Some((node, parent)) = stack.pop() {
        if std::mem::replace(&mut seen[node.index()], true) {
            return Err(format!(
                "nodes[{}]: cyclic or multiply parented",
                node.index()
            ));
        }
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if !world.is_finite() || !world.inverse().is_finite() || node.skin().is_some() {
            return Err(format!(
                "nodes[{}]: invalid transform or unsupported skin",
                node.index()
            ));
        }
        // Push in reverse so instance order follows the authored child order.
        let start = stack.len();
        stack.extend(node.children().map(|n| (n, world)));
        stack[start..].reverse();
        let Some(mesh) = node.mesh() else { continue };
        let range = if let Some((start, end)) = lookup[mesh.index()] {
            start..end
        } else {
            let start = model.primitives.len();
            for p in mesh.primitives() {
                let count = p
                    .get(&Semantic::Positions)
                    .ok_or("missing POSITION")?
                    .count();
                vertices += count;
                indices += p.indices().map_or(count, |a| a.count());
                if vertices > 1_000_000 || indices > 3_000_000 || model.primitives.len() >= 1024 {
                    return Err("GLB mesh budget exceeded".into());
                }
                let label = format!("meshes[{}].primitives[{}]", mesh.index(), p.index());
                model
                    .primitives
                    .push(primitive(p, data, count).map_err(|e| format!("{label}: {e}"))?);
            }
            let end = model.primitives.len();
            lookup[mesh.index()] = Some((start, end));
            start..end
        };
        instances += range.len();
        if instances > 8192 {
            return Err("GLB primitive instance budget exceeded".into());
        }
        for i in range {
            model.primitives[i].transforms.push(world);
        }
    }
    if model.primitives.is_empty() {
        return Err("no triangle primitives in scene".into());
    }
    Ok(model)
}

fn primitive(p: gltf::Primitive<'_>, data: &[u8], count: usize) -> Result<Primitive, String> {
    use DataType::*;
    use Dimensions::*;
    if p.mode() != gltf::mesh::Mode::Triangles || p.morph_targets().len() != 0 {
        return Err("expected static triangles".into());
    }
    let mat = p.material();

    for (sem, a) in p.attributes() {
        let ok = match sem {
            Semantic::Positions | Semantic::Normals => {
                a.dimensions() == Vec3 && a.data_type() == F32
            }
            Semantic::Tangents => a.dimensions() == Vec4 && a.data_type() == F32,
            Semantic::TexCoords(0) => {
                a.dimensions() == Vec2
                    && (a.data_type() == F32
                        || (a.normalized() && matches!(a.data_type(), U8 | U16)))
            }
            _ => true,
        };
        if !ok || a.count() != count {
            return Err(format!("invalid vertex attribute {sem:?}"));
        }
    }
    if p.indices()
        .is_some_and(|a| a.dimensions() != Scalar || !matches!(a.data_type(), U8 | U16 | U32))
    {
        return Err("invalid index component".into());
    }
    let reader = p.reader(|_| Some(data));
    let mut vertices: Vec<_> = reader
        .read_positions()
        .ok_or("missing positions")?
        .map(|position| Vertex {
            position,
            normal: [0.; 3],
            uv: [0.; 2],
            tangent: [0.; 4],
        })
        .collect();
    if let Some(it) = reader.read_normals() {
        for (v, n) in vertices.iter_mut().zip(it) {
            v.normal = n;
        }
    }
    if let Some(it) = reader.read_tangents() {
        for (v, t) in vertices.iter_mut().zip(it) {
            v.tangent = t;
        }
    }
    if let Some(it) = reader.read_tex_coords(0) {
        for (v, uv) in vertices.iter_mut().zip(it.into_f32()) {
            v.uv = uv;
        }
    }
    let indices = reader
        .read_indices()
        .map_or_else(|| (0..count as u32).collect(), |i| i.into_u32().collect());
    let pbr = mat.pbr_metallic_roughness();
    let [r, g, b, opacity] = pbr.base_color_factor();
    let cutoff = mat.alpha_cutoff().unwrap_or(0.5);
    if !(0.0..=1.0).contains(&opacity) || !cutoff.is_finite() || cutoff < 0. {
        return Err("invalid alpha factor or cutoff".into());
    }
    use gltf::material::AlphaMode;
    let alpha = match mat.alpha_mode() {
        AlphaMode::Opaque => crate::Alpha::Opaque,
        AlphaMode::Blend => crate::Alpha::Blend(opacity),
        AlphaMode::Mask => crate::Alpha::Mask(if cutoff == 0. {
            0.
        } else if opacity < cutoff {
            2.
        } else {
            cutoff / opacity
        }),
    };
    let material = Material::new([r, g, b], pbr.roughness_factor(), pbr.metallic_factor());
    if !valid_color(material.base_color)
        || !(0.0..=1.0).contains(&material.roughness)
        || !(0.0..=1.0).contains(&material.metallic)
    {
        return Err("invalid material factor".into());
    }
    let base = pbr.base_color_texture();
    let mr = pbr.metallic_roughness_texture();
    let normal = mat.normal_texture();
    let normal_scale = normal.as_ref().map_or(1., |n| n.scale());
    let mut textures = [None; 3];
    let mut samplers = [Sampling::default(); 3];
    for ((slot, spec), t) in textures.iter_mut().zip(&mut samplers).zip([
        base.map(|t| (t.tex_coord(), t.texture())),
        mr.map(|t| (t.tex_coord(), t.texture())),
        normal.map(|t| (t.tex_coord(), t.texture())),
    ]) {
        if let Some((uv, texture)) = t {
            if uv != 0 || p.get(&Semantic::TexCoords(0)).is_none() {
                return Err("texture needs TEXCOORD_0".into());
            }
            use gltf::texture::{MagFilter, MinFilter as Min, WrappingMode as Wrap};
            let sampler = texture.sampler();
            let min = sampler.min_filter().unwrap_or(Min::LinearMipmapLinear);
            *spec = Sampling {
                wrap: [sampler.wrap_s(), sampler.wrap_t()].map(|w| match w {
                    Wrap::Repeat => Address::Repeat,
                    Wrap::MirroredRepeat => Address::Mirror,
                    Wrap::ClampToEdge => Address::Clamp,
                }),
                nearest_mag: sampler.mag_filter() == Some(MagFilter::Nearest),
                nearest_min: matches!(
                    min,
                    Min::Nearest | Min::NearestMipmapNearest | Min::NearestMipmapLinear
                ),
                nearest_mip: matches!(min, Min::NearestMipmapNearest | Min::LinearMipmapNearest),
                no_mips: matches!(min, Min::Nearest | Min::Linear),
            };
            *slot = Some(texture.source().index());
        }
    }
    Ok(Primitive {
        alpha,
        material_name: mat.name().map(str::to_owned),
        has_uv: p.get(&Semantic::TexCoords(0)).is_some(),
        mesh: Mesh::new(vertices, indices)?,
        material,
        transforms: Vec::new(),
        textures,
        samplers,
        normal_scale,
        unlit: mat.unlit(),
        double_sided: mat.double_sided(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    const CAMERA: &[u8] = include_bytes!("../../../web/scenes/camera.glb");
    fn edit(mutate: impl FnOnce(&mut Value)) -> Vec<u8> {
        let end = 20 + u32::from_le_bytes(CAMERA[12..16].try_into().unwrap()) as usize;
        let mut header: Value = serde_json::from_slice(&CAMERA[20..end]).unwrap();
        mutate(&mut header);
        let mut json = serde_json::to_vec(&header).unwrap();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut bytes = CAMERA[..20].to_vec();
        bytes[12..16].copy_from_slice(&(json.len() as u32).to_le_bytes());
        bytes.extend(json);
        bytes.extend_from_slice(&CAMERA[end..]);
        let n = bytes.len() as u32;
        bytes[8..12].copy_from_slice(&n.to_le_bytes());
        bytes
    }
    #[test]
    fn interleaved_glb_loads_once_for_multiple_nodes() {
        let glb = edit(|j| {
            j["nodes"][0]["children"] = json!([1, 2]);
            j["nodes"][0]["translation"] = json!([0, 1, 0]);
            j["nodes"]
                .as_array_mut()
                .unwrap()
                .push(json!({"mesh":0,"scale":[-2,3,1]}));
        });
        let model = load_glb(&glb).unwrap();
        assert_eq!(model.images.len(), 3);
        assert_eq!(model.primitives.len(), 11);
        for p in model.primitives {
            assert_eq!(p.transforms.len(), 2);
            assert_eq!(p.transforms[1].w_axis.y, 1.);
            assert_eq!(p.transforms[1].determinant(), -6.);
        }
    }
    #[test]
    fn invalid_glb_reports_location() {
        let bad = |glb: Vec<u8>| load_glb(&glb).err().expect("expected invalid input");
        assert!(bad(CAMERA[..50].to_vec()).contains("length"));
        assert!(
            bad(edit(|j| j["bufferViews"][0]["byteOffset"] = json!(7000000)))
                .contains("bufferViews")
        );
        assert!(bad(edit(|j| j["accessors"][0]["count"] = json!(900000))).contains("accessors"));
        assert!(bad(edit(|j| j["nodes"][1]["children"] = json!([0]))).contains("cyclic"));
        assert!(
            bad(edit(|j| j["extensionsRequired"] = json!(["XD_unknown"]))).contains("XD_unknown")
        );
        let mut bytes = CAMERA.to_vec();
        let parsed = Gltf::from_slice(&bytes).unwrap();
        let index = parsed
            .meshes()
            .next()
            .unwrap()
            .primitives()
            .next()
            .unwrap()
            .indices()
            .unwrap();
        let offset =
            bytes.len() - parsed.blob.as_ref().unwrap().len() + index.view().unwrap().offset();
        bytes[offset..offset + 2].copy_from_slice(&[255, 255]);
        assert!(bad(bytes).contains("triangle index"));
    }
}
