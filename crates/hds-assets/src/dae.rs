//! COLLADA (`.dae`) importer: the format 3D Warehouse offers as
//! "Collada File" and SketchUp exports. Supports `<triangles>`,
//! `<polylist>` and `<polygons>`; node hierarchies with `matrix`,
//! `translate`, `rotate` and `scale`; component instances
//! (`instance_node` → `library_nodes`); lambert/phong/blinn/constant
//! materials with colours, transparency and image textures; `<unit>` and
//! `<up_axis>`.
use std::collections::HashMap;

use glam::{DMat4, DVec3};
use roxmltree::{Document, Node};

use crate::files::Files;
use crate::model::{transform_normal, ModelMaterial, ModelTexture, RawModel, RawVertex, UpAxis};
use crate::AssetError;

/// Largest number of triangles accepted after instancing.
pub const MAX_TRIANGLES: usize = 4_000_000;

#[derive(Debug, Clone, Default)]
pub struct DaeInfo {
    /// Metres per unit (from `<unit meter>`), if the file says.
    pub unit: Option<f64>,
    pub up: Option<UpAxis>,
    pub author: Option<String>,
    pub tool: Option<String>,
}

#[derive(Clone, Copy)]
struct Corner {
    p: DVec3,
    n: Option<DVec3>,
    uv: [f32; 2],
}

struct Prim {
    symbol: String,
    corners: Vec<Corner>,
}

struct Source {
    data: Vec<f64>,
    stride: usize,
    offset: usize,
}

impl Source {
    fn get(&self, i: usize, c: usize) -> Option<f64> {
        self.data.get(self.offset + i * self.stride + c).copied()
    }
}

fn name<'a>(n: &Node<'a, 'a>) -> &'a str {
    n.tag_name().name()
}

fn child<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.is_element() && name(c) == tag)
}

fn kids<'a>(n: Node<'a, 'a>, tag: &'a str) -> impl Iterator<Item = Node<'a, 'a>> + 'a {
    n.children()
        .filter(move |c| c.is_element() && name(c) == tag)
}

fn text<'a>(n: Node<'a, 'a>) -> &'a str {
    n.text().unwrap_or("")
}

fn floats(s: &str) -> Vec<f64> {
    s.split_ascii_whitespace()
        .filter_map(|t| t.parse::<f64>().ok())
        .collect()
}

fn ints(s: &str) -> Vec<usize> {
    s.split_ascii_whitespace()
        .filter_map(|t| t.parse::<usize>().ok())
        .collect()
}

fn url_id(u: &str) -> &str {
    u.strip_prefix('#').unwrap_or(u)
}

pub fn import(bytes: &[u8], files: &Files) -> Result<(RawModel, DaeInfo), AssetError> {
    let text_src = String::from_utf8_lossy(bytes);
    let opts = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: u32::MAX,
        ..Default::default()
    };
    let doc = Document::parse_with_options(&text_src, opts)
        .map_err(|e| AssetError::Parse(format!("invalid COLLADA XML ({e})")))?;
    let root = doc.root_element();
    if name(&root) != "COLLADA" {
        return Err(AssetError::Parse("not a COLLADA document".into()));
    }
    let mut ids: HashMap<&str, Node> = HashMap::new();
    for n in root.descendants().filter(|n| n.is_element()) {
        if let Some(id) = n.attribute("id") {
            ids.entry(id).or_insert(n);
        }
    }
    let mut info = DaeInfo::default();
    let mut raw = RawModel::default();
    if let Some(asset) = child(root, "asset") {
        info.unit = child(asset, "unit")
            .and_then(|u| u.attribute("meter"))
            .and_then(|m| m.trim().parse::<f64>().ok())
            .filter(|m| *m > 0.0);
        info.up = child(asset, "up_axis").map(|a| match text(a).trim() {
            "Z_UP" => UpAxis::Z,
            "X_UP" => {
                raw.warn("X-up COLLADA files are imported as Y-up; rotate the item if it lies on its side.");
                UpAxis::Y
            }
            _ => UpAxis::Y,
        });
        if let Some(c) = child(asset, "contributor") {
            info.author = child(c, "author")
                .map(|a| text(a).trim().to_string())
                .filter(|s| !s.is_empty());
            info.tool = child(c, "authoring_tool")
                .map(|a| text(a).trim().to_string())
                .filter(|s| !s.is_empty());
        }
    }

    let mut ctx = Ctx {
        ids: &ids,
        files,
        raw,
        sources: HashMap::new(),
        geoms: HashMap::new(),
        materials: HashMap::new(),
        images: HashMap::new(),
        tri_count: 0,
    };

    let scene = child(root, "scene")
        .and_then(|s| child(s, "instance_visual_scene"))
        .and_then(|i| i.attribute("url"))
        .and_then(|u| ids.get(url_id(u)).copied())
        .or_else(|| {
            root.descendants()
                .find(|n| n.is_element() && name(n) == "visual_scene")
        });
    match scene {
        Some(vs) => {
            for n in kids(vs, "node") {
                ctx.node(n, DMat4::IDENTITY, 0)?;
            }
        }
        None => {
            // No scene: take every geometry once, untransformed.
            let geoms: Vec<Node> = root
                .descendants()
                .filter(|n| n.is_element() && name(n) == "geometry")
                .collect();
            for g in geoms {
                if let Some(id) = g.attribute("id") {
                    ctx.instance(id, DMat4::IDENTITY, &HashMap::new())?;
                }
            }
        }
    }
    Ok((ctx.raw, info))
}

struct Ctx<'a, 'f> {
    ids: &'f HashMap<&'a str, Node<'a, 'a>>,
    files: &'f Files,
    raw: RawModel,
    sources: HashMap<String, std::rc::Rc<Source>>,
    geoms: HashMap<String, std::rc::Rc<Vec<Prim>>>,
    /// COLLADA material id → model material index.
    materials: HashMap<String, u32>,
    /// Image id → texture index (None when the file is missing).
    images: HashMap<String, Option<u32>>,
    tri_count: usize,
}

impl<'a> Ctx<'a, '_> {
    fn node(&mut self, n: Node<'a, 'a>, parent: DMat4, depth: usize) -> Result<(), AssetError> {
        if depth > 64 {
            self.raw
                .warn("Very deep or recursive node hierarchy was cut off.");
            return Ok(());
        }
        let mut m = parent;
        for c in n.children().filter(|c| c.is_element()) {
            let v = floats(text(c));
            match name(&c) {
                "matrix" if v.len() == 16 => {
                    let mut a = [0.0; 16];
                    a.copy_from_slice(&v);
                    // COLLADA writes matrices row by row.
                    m *= DMat4::from_cols_array(&a).transpose();
                }
                "translate" if v.len() == 3 => {
                    m *= DMat4::from_translation(DVec3::new(v[0], v[1], v[2]))
                }
                "rotate" if v.len() == 4 => {
                    let axis = DVec3::new(v[0], v[1], v[2]);
                    if axis.length_squared() > 0.0 {
                        m *= DMat4::from_axis_angle(axis.normalize(), v[3].to_radians());
                    }
                }
                "scale" if v.len() == 3 => m *= DMat4::from_scale(DVec3::new(v[0], v[1], v[2])),
                "lookat" | "skew" => self
                    .raw
                    .warn("Camera-style transforms (lookat/skew) are ignored."),
                _ => {}
            }
        }
        for c in n.children().filter(|c| c.is_element()) {
            match name(&c) {
                "instance_geometry" => {
                    if let Some(url) = c.attribute("url") {
                        let bind = bindings(c);
                        self.instance(url_id(url), m, &bind)?;
                    }
                }
                "instance_controller" => {
                    let skin_geom = c
                        .attribute("url")
                        .and_then(|u| self.ids.get(url_id(u)).copied())
                        .and_then(|ctrl| child(ctrl, "skin").or_else(|| child(ctrl, "morph")))
                        .and_then(|s| s.attribute("source"))
                        .map(|s| url_id(s).to_string());
                    if let Some(g) = skin_geom {
                        self.raw
                            .warn("Skinned or morphed meshes are imported in their bind pose.");
                        let bind = bindings(c);
                        self.instance(&g, m, &bind)?;
                    }
                }
                "instance_node" => {
                    if let Some(target) = c
                        .attribute("url")
                        .and_then(|u| self.ids.get(url_id(u)).copied())
                    {
                        self.node(target, m, depth + 1)?;
                    }
                }
                "node" => self.node(c, m, depth + 1)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn instance(
        &mut self,
        geom_id: &str,
        m: DMat4,
        bind: &HashMap<String, String>,
    ) -> Result<(), AssetError> {
        let prims = match self.geoms.get(geom_id) {
            Some(p) => p.clone(),
            None => {
                let Some(g) = self.ids.get(geom_id).copied() else {
                    return Ok(());
                };
                let p = std::rc::Rc::new(self.geometry(g)?);
                self.geoms.insert(geom_id.to_string(), p.clone());
                p
            }
        };
        let flip = m.determinant() < 0.0;
        for prim in prims.iter() {
            let target = bind
                .get(&prim.symbol)
                .cloned()
                .unwrap_or_else(|| prim.symbol.clone());
            let mat = self.material(&target);
            self.tri_count += prim.corners.len() / 3;
            if self.tri_count > MAX_TRIANGLES {
                return Err(AssetError::TooLarge(self.tri_count));
            }
            for t in prim.corners.chunks_exact(3) {
                let tv = |c: &Corner| RawVertex {
                    p: m.transform_point3(c.p),
                    n: c.n.map(|n| transform_normal(&m, n)),
                    uv: c.uv,
                };
                let (a, b, c) = (tv(&t[0]), tv(&t[1]), tv(&t[2]));
                self.raw
                    .push_tri(mat, if flip { [a, c, b] } else { [a, b, c] });
            }
        }
        Ok(())
    }

    fn source(&mut self, id: &str) -> Option<std::rc::Rc<Source>> {
        if let Some(s) = self.sources.get(id) {
            return Some(s.clone());
        }
        let n = self.ids.get(id).copied()?;
        let data = floats(text(child(n, "float_array")?));
        let acc = child(n, "technique_common").and_then(|t| child(t, "accessor"));
        let stride = acc
            .and_then(|a| a.attribute("stride"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(1usize)
            .max(1);
        let offset = acc
            .and_then(|a| a.attribute("offset"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0usize);
        let s = std::rc::Rc::new(Source {
            data,
            stride,
            offset,
        });
        self.sources.insert(id.to_string(), s.clone());
        Some(s)
    }

    fn geometry(&mut self, g: Node<'a, 'a>) -> Result<Vec<Prim>, AssetError> {
        let Some(mesh) = child(g, "mesh") else {
            if child(g, "convex_mesh").is_some()
                || child(g, "spline").is_some()
                || child(g, "brep").is_some()
            {
                self.raw
                    .warn("Non-mesh geometry (splines, B-reps) is skipped.");
            }
            return Ok(Vec::new());
        };
        // <vertices> id → (semantic → source id)
        let mut vertices: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
        for v in kids(mesh, "vertices") {
            if let Some(id) = v.attribute("id") {
                let inputs = kids(v, "input")
                    .filter_map(|i| {
                        Some((i.attribute("semantic")?, url_id(i.attribute("source")?)))
                    })
                    .collect();
                vertices.insert(id, inputs);
            }
        }
        let mut prims = Vec::new();
        for p in mesh.children().filter(|c| c.is_element()) {
            let kind = name(&p);
            if !matches!(
                kind,
                "triangles" | "polylist" | "polygons" | "trifans" | "tristrips"
            ) {
                continue;
            }
            // Gather inputs: (offset, semantic, source, set)
            let mut pos: Option<(usize, std::rc::Rc<Source>)> = None;
            let mut nrm: Option<(usize, std::rc::Rc<Source>)> = None;
            let mut tex: Option<(usize, std::rc::Rc<Source>, i64)> = None;
            let mut max_off = 0usize;
            for i in kids(p, "input") {
                let (Some(sem), Some(src)) = (i.attribute("semantic"), i.attribute("source"))
                else {
                    continue;
                };
                let off: usize = i
                    .attribute("offset")
                    .and_then(|o| o.parse().ok())
                    .unwrap_or(0);
                max_off = max_off.max(off);
                let set: i64 = i.attribute("set").and_then(|s| s.parse().ok()).unwrap_or(0);
                if sem == "VERTEX" {
                    for (vs, vsrc) in vertices.get(url_id(src)).cloned().unwrap_or_default() {
                        let Some(s) = self.source(vsrc) else { continue };
                        match vs {
                            "POSITION" => pos = Some((off, s)),
                            "NORMAL" if nrm.is_none() => nrm = Some((off, s)),
                            "TEXCOORD" if tex.is_none() => tex = Some((off, s, -1)),
                            _ => {}
                        }
                    }
                    continue;
                }
                let Some(s) = self.source(url_id(src)) else {
                    continue;
                };
                match sem {
                    "NORMAL" => nrm = Some((off, s)),
                    "TEXCOORD" if tex.as_ref().is_none_or(|t| t.2 >= 0 && set < t.2) => {
                        tex = Some((off, s, set))
                    }
                    _ => {}
                }
            }
            let Some((pos_off, pos_src)) = pos else {
                continue;
            };
            let stride = max_off + 1;
            let corner = |idx: &[usize]| -> Option<Corner> {
                let pi = *idx.get(pos_off)?;
                let p = DVec3::new(
                    pos_src.get(pi, 0)?,
                    pos_src.get(pi, 1)?,
                    pos_src.get(pi, 2)?,
                );
                let n = nrm.as_ref().and_then(|(o, s)| {
                    let i = *idx.get(*o)?;
                    Some(DVec3::new(s.get(i, 0)?, s.get(i, 1)?, s.get(i, 2)?))
                });
                let uv = tex
                    .as_ref()
                    .and_then(|(o, s, _)| {
                        let i = *idx.get(*o)?;
                        Some([s.get(i, 0)? as f32, s.get(i, 1).unwrap_or(0.0) as f32])
                    })
                    .unwrap_or([0.0, 0.0]);
                Some(Corner { p, n, uv })
            };
            let mut corners = Vec::new();
            let mut bad = false;
            let emit_polygon = |verts: &[Corner], corners: &mut Vec<Corner>| {
                for k in 1..verts.len().saturating_sub(1) {
                    corners.extend([verts[0], verts[k], verts[k + 1]]);
                }
            };
            let read = |list: &[usize], bad: &mut bool| -> Vec<Corner> {
                list.chunks_exact(stride)
                    .filter_map(|c| {
                        let r = corner(c);
                        if r.is_none() {
                            *bad = true;
                        }
                        r
                    })
                    .collect()
            };
            match kind {
                "triangles" => {
                    let list = kids(p, "p").flat_map(|n| ints(text(n))).collect::<Vec<_>>();
                    let v = read(&list, &mut bad);
                    corners.extend(v.chunks_exact(3).flatten().copied());
                }
                "polylist" => {
                    let counts = child(p, "vcount")
                        .map(|v| ints(text(v)))
                        .unwrap_or_default();
                    let list = child(p, "p").map(|n| ints(text(n))).unwrap_or_default();
                    let v = read(&list, &mut bad);
                    let mut at = 0;
                    for c in counts {
                        if at + c > v.len() {
                            bad = true;
                            break;
                        }
                        emit_polygon(&v[at..at + c], &mut corners);
                        at += c;
                    }
                }
                "polygons" | "trifans" => {
                    for pn in kids(p, "p") {
                        let v = read(&ints(text(pn)), &mut bad);
                        emit_polygon(&v, &mut corners);
                    }
                    if kids(p, "ph").next().is_some() {
                        self.raw
                            .warn("Polygon holes in COLLADA <ph> elements are filled.");
                        for ph in kids(p, "ph") {
                            if let Some(pn) = child(ph, "p") {
                                let v = read(&ints(text(pn)), &mut bad);
                                emit_polygon(&v, &mut corners);
                            }
                        }
                    }
                }
                "tristrips" => {
                    for pn in kids(p, "p") {
                        let v = read(&ints(text(pn)), &mut bad);
                        for k in 0..v.len().saturating_sub(2) {
                            if k % 2 == 0 {
                                corners.extend([v[k], v[k + 1], v[k + 2]]);
                            } else {
                                corners.extend([v[k + 1], v[k], v[k + 2]]);
                            }
                        }
                    }
                }
                _ => {}
            }
            if bad {
                self.raw
                    .warn("Some faces referenced missing vertex data and were skipped.");
            }
            prims.push(Prim {
                symbol: p.attribute("material").unwrap_or("").to_string(),
                corners,
            });
        }
        Ok(prims)
    }

    /// Model material index of a COLLADA material id.
    fn material(&mut self, id: &str) -> u32 {
        if let Some(&i) = self.materials.get(id) {
            return i;
        }
        let i = match self.ids.get(id).copied().filter(|n| name(n) == "material") {
            Some(m) => {
                let effect = child(m, "instance_effect")
                    .and_then(|e| e.attribute("url"))
                    .and_then(|u| self.ids.get(url_id(u)).copied());
                let label = m
                    .attribute("name")
                    .or(m.attribute("id"))
                    .unwrap_or("Material")
                    .to_string();
                let mat = match effect {
                    Some(e) => self.effect(e, label),
                    None => ModelMaterial {
                        name: label,
                        color: [0.8, 0.8, 0.8, 1.0],
                        texture: None,
                        double_sided: true,
                    },
                };
                self.raw.add_material(mat)
            }
            None => self.raw.default_material(),
        };
        self.materials.insert(id.to_string(), i);
        i
    }

    fn effect(&mut self, e: Node<'a, 'a>, label: String) -> ModelMaterial {
        let mut out = ModelMaterial {
            name: label,
            color: [0.8, 0.8, 0.8, 1.0],
            texture: None,
            double_sided: true,
        };
        let Some(profile) = child(e, "profile_COMMON") else {
            return out;
        };
        let Some(tech) = child(profile, "technique") else {
            return out;
        };
        let Some(shader) = tech.children().find(|c| {
            c.is_element() && matches!(name(c), "lambert" | "phong" | "blinn" | "constant")
        }) else {
            return out;
        };
        let slot = child(shader, "diffuse")
            .or_else(|| child(shader, "emission").filter(|_| name(&shader) == "constant"));
        if let Some(d) = slot {
            if let Some(c) = child(d, "color") {
                let v = floats(text(c));
                if v.len() >= 3 {
                    out.color = [v[0] as f32, v[1] as f32, v[2] as f32, 1.0];
                }
            }
            if let Some(t) = child(d, "texture").and_then(|t| t.attribute("texture")) {
                if let Some(img) = resolve_image(profile, t, self.ids) {
                    out.texture = self.image(img);
                    if out.texture.is_some() {
                        out.color = [1.0, 1.0, 1.0, 1.0];
                    }
                }
            }
        }
        // Opacity from <transparent> × <transparency>.
        let factor = child(shader, "transparency")
            .and_then(|t| child(t, "float"))
            .and_then(|f| text(f).trim().parse::<f64>().ok());
        let transparent = child(shader, "transparent");
        let mut opacity = 1.0;
        if let Some(tr) = transparent {
            let mode = tr.attribute("opaque").unwrap_or("A_ONE");
            let c = child(tr, "color")
                .map(|c| floats(text(c)))
                .unwrap_or_default();
            let f = factor.unwrap_or(1.0);
            if c.len() >= 3 {
                opacity = match mode {
                    "RGB_ZERO" => 1.0 - (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) * f,
                    "RGB_ONE" => (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) * f,
                    "A_ZERO" => 1.0 - c.get(3).copied().unwrap_or(1.0) * f,
                    _ => c.get(3).copied().unwrap_or(1.0) * f,
                };
            }
        } else if let Some(f) = factor {
            // Without <transparent>, the factor alone is the opacity.
            opacity = f;
        }
        // Some exporters write the inverse; a fully invisible material is
        // never what was meant.
        if opacity < 0.05 {
            opacity = 1.0;
        }
        out.color[3] = opacity.clamp(0.0, 1.0) as f32;
        if let Some(ds) = e
            .descendants()
            .find(|n| n.is_element() && name(n) == "double_sided")
        {
            out.double_sided = text(ds).trim() != "0";
        }
        out
    }

    fn image(&mut self, img: Node<'a, 'a>) -> Option<u32> {
        let id = img.attribute("id").unwrap_or("").to_string();
        if let Some(t) = self.images.get(&id) {
            return *t;
        }
        let path = child(img, "init_from")
            .map(|i| {
                child(i, "ref")
                    .map(text)
                    .unwrap_or_else(|| text(i))
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        let t = match self.files.read(&path) {
            Some(bytes) => {
                self.raw.textures.push(ModelTexture {
                    file: crate::files::clean_reference(&path)
                        .rsplit('/')
                        .next()
                        .unwrap_or("texture")
                        .to_string(),
                    bytes,
                });
                Some((self.raw.textures.len() - 1) as u32)
            }
            None => {
                self.raw.warn(format!("Texture not found: {path}"));
                None
            }
        };
        self.images.insert(id, t);
        t
    }
}

/// `instance_material symbol → target material id` of an instance.
fn bindings(inst: Node) -> HashMap<String, String> {
    inst.descendants()
        .filter(|n| n.is_element() && name(n) == "instance_material")
        .filter_map(|n| {
            Some((
                n.attribute("symbol")?.to_string(),
                url_id(n.attribute("target")?).to_string(),
            ))
        })
        .collect()
}

/// Follow sampler → surface → image (COLLADA 1.4) or sampler →
/// instance_image (1.5); some exporters reference the image id directly.
fn resolve_image<'a>(
    profile: Node<'a, 'a>,
    sid: &str,
    ids: &HashMap<&str, Node<'a, 'a>>,
) -> Option<Node<'a, 'a>> {
    let mut cur = sid.to_string();
    for _ in 0..4 {
        let np = profile.descendants().find(|n| {
            n.is_element() && name(n) == "newparam" && n.attribute("sid") == Some(cur.as_str())
        });
        match np {
            Some(np) => {
                if let Some(s) = child(np, "sampler2D") {
                    if let Some(ii) = child(s, "instance_image").and_then(|i| i.attribute("url")) {
                        return ids.get(url_id(ii)).copied();
                    }
                    cur = child(s, "source").map(|x| text(x).trim().to_string())?;
                } else if let Some(s) = child(np, "surface") {
                    let init = child(s, "init_from").map(|x| text(x).trim().to_string())?;
                    return ids.get(init.as_str()).copied();
                } else {
                    return None;
                }
            }
            None => {
                return ids
                    .get(cur.as_str())
                    .copied()
                    .filter(|n| name(n) == "image")
            }
        }
    }
    None
}
