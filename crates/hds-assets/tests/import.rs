//! End-to-end importer tests on small files written by the tests.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use glam::DVec3;
use hds_assets::files::TempDir;
use hds_assets::library::{AssetPatch, ImportMeta, Library, License};
use hds_assets::{import_file, thumbnail, AssetError, Converters, ImportOptions, Model, Units};

fn png_2x2() -> Vec<u8> {
    // Red, green / blue, white.
    thumbnail::encode_png(
        2,
        2,
        &[
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
}

fn no_converters() -> ImportOptions {
    ImportOptions {
        units: Units::Auto,
        converters: Converters::default(),
    }
}

/// A SketchUp-style COLLADA file: Z-up, inches, a textured top
/// (polylist) and a component instanced twice, once mirrored.
const CHAIR_DAE: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1">
  <asset>
    <contributor><author>Jane Modeler</author><authoring_tool>SketchUp 23.1.340</authoring_tool></contributor>
    <unit meter="0.0254" name="inch"/>
    <up_axis>Z_UP</up_axis>
  </asset>
  <library_images><image id="ID6"><init_from>chair/wood%20grain.png</init_from></image></library_images>
  <library_effects>
    <effect id="ID4">
      <profile_COMMON>
        <newparam sid="ID7"><surface type="2D"><init_from>ID6</init_from></surface></newparam>
        <newparam sid="ID8"><sampler2D><source>ID7</source></sampler2D></newparam>
        <technique sid="COMMON"><lambert><diffuse><texture texture="ID8" texcoord="UVSET0"/></diffuse></lambert></technique>
      </profile_COMMON>
    </effect>
    <effect id="ID31">
      <profile_COMMON><technique sid="COMMON"><lambert>
        <diffuse><color>0.2 0.3 0.4 1</color></diffuse>
        <transparent opaque="A_ONE"><color>1 1 1 1</color></transparent>
        <transparency><float>0.5</float></transparency>
      </lambert></technique></profile_COMMON>
    </effect>
  </library_effects>
  <library_materials>
    <material id="ID5" name="Wood"><instance_effect url="#ID4"/></material>
    <material id="ID30" name="Tinted glass"><instance_effect url="#ID31"/></material>
  </library_materials>
  <library_geometries>
    <geometry id="ID3"><mesh>
      <source id="ID3-pos"><float_array id="ID3-pos-a" count="12">0 0 30 40 0 30 40 20 30 0 20 30</float_array>
        <technique_common><accessor source="#ID3-pos-a" count="4" stride="3"><param name="X" type="float"/><param name="Y" type="float"/><param name="Z" type="float"/></accessor></technique_common></source>
      <source id="ID3-nrm"><float_array id="ID3-nrm-a" count="3">0 0 1</float_array>
        <technique_common><accessor source="#ID3-nrm-a" count="1" stride="3"/></technique_common></source>
      <source id="ID3-uv"><float_array id="ID3-uv-a" count="8">0 0 2 0 2 1 0 1</float_array>
        <technique_common><accessor source="#ID3-uv-a" count="4" stride="2"/></technique_common></source>
      <vertices id="ID3-vtx"><input semantic="POSITION" source="#ID3-pos"/></vertices>
      <polylist count="1" material="Material2">
        <input semantic="VERTEX" source="#ID3-vtx" offset="0"/>
        <input semantic="NORMAL" source="#ID3-nrm" offset="1"/>
        <input semantic="TEXCOORD" source="#ID3-uv" offset="2" set="0"/>
        <vcount>4</vcount>
        <p>0 0 0 1 0 1 2 0 2 3 0 3</p>
      </polylist>
      <lines count="1" material="Edge"><input semantic="VERTEX" source="#ID3-vtx" offset="0"/><p>0 1</p></lines>
    </mesh></geometry>
    <geometry id="ID20"><mesh>
      <source id="ID20-pos"><float_array id="ID20-pos-a" count="9">0 0 0 2 0 0 0 0 29</float_array>
        <technique_common><accessor source="#ID20-pos-a" count="3" stride="3"/></technique_common></source>
      <source id="ID20-nrm"><float_array id="ID20-nrm-a" count="3">0 -1 0</float_array>
        <technique_common><accessor source="#ID20-nrm-a" count="1" stride="3"/></technique_common></source>
      <vertices id="ID20-vtx"><input semantic="POSITION" source="#ID20-pos"/><input semantic="NORMAL" source="#ID20-nrm"/></vertices>
      <triangles count="1" material="Material2"><input semantic="VERTEX" source="#ID20-vtx" offset="0"/><p>0 1 2</p></triangles>
    </mesh></geometry>
  </library_geometries>
  <library_nodes>
    <node id="ID10" name="leg">
      <instance_geometry url="#ID20"><bind_material><technique_common><instance_material symbol="Material2" target="#ID30"/></technique_common></bind_material></instance_geometry>
    </node>
  </library_nodes>
  <library_visual_scenes>
    <visual_scene id="ID1"><node name="SketchUp">
      <instance_geometry url="#ID3"><bind_material><technique_common><instance_material symbol="Material2" target="#ID5"/></technique_common></bind_material></instance_geometry>
      <node name="leg1"><matrix>1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1</matrix><instance_node url="#ID10"/></node>
      <node name="leg2"><matrix>-1 0 0 40 0 1 0 0 0 0 1 0 0 0 0 1</matrix><instance_node url="#ID10"/></node>
    </node></visual_scene>
  </library_visual_scenes>
  <scene><instance_visual_scene url="#ID1"/></scene>
</COLLADA>
"##;

fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn assert_near(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-6, "{a:?} != {b:?}");
    }
}

/// Every stored normal agrees with its triangle's winding.
fn assert_consistent_winding(m: &Model) {
    for p in &m.parts {
        let pos = |i: u32| {
            DVec3::new(
                p.mesh.positions[i as usize * 3] as f64,
                p.mesh.positions[i as usize * 3 + 1] as f64,
                p.mesh.positions[i as usize * 3 + 2] as f64,
            )
        };
        let nrm = |i: u32| {
            DVec3::new(
                p.mesh.normals[i as usize * 3] as f64,
                p.mesh.normals[i as usize * 3 + 1] as f64,
                p.mesh.normals[i as usize * 3 + 2] as f64,
            )
        };
        for t in p.mesh.indices.chunks_exact(3) {
            let face = (pos(t[1]) - pos(t[0])).cross(pos(t[2]) - pos(t[0]));
            assert!(face.dot(nrm(t[0])) > 0.0, "normal disagrees with winding");
        }
    }
}

#[test]
fn warehouse_collada_zip_with_textures_and_components() {
    let t = TempDir::new("hds-test").unwrap();
    let zip = t.path().join("Modern Chair.zip");
    write_zip(
        &zip,
        &[
            ("Modern Chair.dae", CHAIR_DAE.as_bytes()),
            ("chair/wood grain.png", &png_2x2()),
            ("__MACOSX/._x.dae", b"junk"),
        ],
    );
    let imp = import_file(&zip, &no_converters()).unwrap();
    let (m, info) = (&imp.model, &imp.info);
    assert_eq!(info.format, "dae");
    assert_eq!(info.container.as_deref(), Some("zip"));
    assert_eq!(info.units, Units::Inches);
    assert!(info.units_from_file);
    assert_eq!(info.authoring_tool.as_deref(), Some("SketchUp 23.1.340"));
    assert_eq!(info.author.as_deref(), Some("Jane Modeler"));
    // 40 × 20 × 30 inches.
    assert_near(m.size, [1.016, 0.508, 0.762]);
    assert_eq!(m.triangle_count(), 4, "quad top + two leg instances");
    assert_eq!(m.materials.len(), 2);
    let wood = m.materials.iter().find(|x| x.name == "Wood").unwrap();
    assert!(
        wood.texture.is_some(),
        "texture found despite the URL-encoded path"
    );
    assert_eq!(m.textures.len(), 1);
    assert!(m.textures[0].file.ends_with(".png"));
    let glass = m
        .materials
        .iter()
        .find(|x| x.name == "Tinted glass")
        .unwrap();
    assert!((glass.color[3] - 0.5).abs() < 1e-6);
    assert!((glass.color[0] - 0.2).abs() < 1e-6);
    assert_consistent_winding(m);
    // The legs face the front (−Y in SketchUp → +Z here), mirrored one too.
    let legs = m
        .parts
        .iter()
        .find(|p| m.materials[p.material as usize].name == "Tinted glass")
        .unwrap();
    for n in legs.mesh.normals.chunks_exact(3) {
        assert!(n[2] > 0.99, "leg normal {n:?}");
    }
    // Plan: three separate pieces (top and two legs that stop short of it).
    assert_eq!(m.plan.len(), 3);
    assert!(info.warnings.is_empty(), "{:?}", info.warnings);
}

#[test]
fn missing_textures_are_reported_not_fatal() {
    let t = TempDir::new("hds-test").unwrap();
    let dae = t.path().join("chair.dae");
    fs::write(&dae, CHAIR_DAE).unwrap();
    let imp = import_file(&dae, &no_converters()).unwrap();
    assert!(
        imp.info
            .warnings
            .iter()
            .any(|w| w.contains("Texture not found")),
        "{:?}",
        imp.info.warnings
    );
    assert!(imp.model.materials.iter().all(|m| m.texture.is_none()));
}

fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut j = json.as_bytes().to_vec();
    while !j.len().is_multiple_of(4) {
        j.push(b' ');
    }
    let mut b = bin.to_vec();
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    let total = 12 + 8 + j.len() + 8 + b.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(j.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    out.extend_from_slice(&j);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E4942u32.to_le_bytes());
    out.extend_from_slice(&b);
    out
}

fn triangle_bin() -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
        bin.extend_from_slice(&v.to_le_bytes());
    }
    for v in [0f32, 0., 1., 0., 0., 1.] {
        bin.extend_from_slice(&v.to_le_bytes());
    }
    for i in [0u16, 1, 2] {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    bin.extend_from_slice(&[0, 0]);
    bin
}

const TRIANGLE_JSON: &str = r#"{
  "asset": {"version": "2.0", "generator": "hds test", "copyright": "CC0 1.0 — test author"},
  "scene": 0, "scenes": [{"nodes": [0]}],
  "nodes": [{"children": [1], "translation": [5, 0, 0]}, {"mesh": 0, "scale": [2, 2, 2]}],
  "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
  "materials": [{"name": "Paint", "doubleSided": true, "pbrMetallicRoughness": {"baseColorFactor": [0.214, 0.214, 0.214, 1], "baseColorTexture": {"index": 0}}}],
  "textures": [{"source": 0}],
  "images": [IMAGE],
  "accessors": [
    {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0,0,0], "max": [1,1,0]},
    {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"},
    {"bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR"}
  ],
  "bufferViews": [
    {"buffer": 0, "byteOffset": 0, "byteLength": 36},
    {"buffer": 0, "byteOffset": 36, "byteLength": 24},
    {"buffer": 0, "byteOffset": 60, "byteLength": 6}
    VIEWS
  ],
  "buffers": [BUFFER]
}"#;

#[test]
fn glb_with_embedded_texture_and_node_transforms() {
    let t = TempDir::new("hds-test").unwrap();
    let png = png_2x2();
    let mut bin = triangle_bin();
    let img_off = bin.len();
    bin.extend_from_slice(&png);
    let json = TRIANGLE_JSON
        .replace("IMAGE", r#"{"bufferView": 3, "mimeType": "image/png"}"#)
        .replace(
            "VIEWS",
            &format!(
                r#", {{"buffer": 0, "byteOffset": {img_off}, "byteLength": {}}}"#,
                png.len()
            ),
        )
        .replace("BUFFER", &format!(r#"{{"byteLength": {}}}"#, bin.len()));
    let path = t.path().join("lamp.glb");
    fs::write(&path, glb(&json, &bin)).unwrap();
    let imp = import_file(&path, &no_converters()).unwrap();
    let m = &imp.model;
    assert_near(m.size, [2.0, 0.0, 2.0]);
    assert_eq!(
        imp.info.license_text.as_deref(),
        Some("CC0 1.0 — test author")
    );
    assert_eq!(m.textures.len(), 1);
    assert!(m.materials[0].double_sided);
    assert!(
        (m.materials[0].color[0] - 0.5).abs() < 0.01,
        "linear factor stored as sRGB"
    );
    // UV v is flipped to the bottom-left origin: the bottom-left corner
    // (uv 0,0 in glTF) becomes v = 1.
    let mesh = &m.parts[0].mesh;
    let i = (0..3)
        .find(|&i| mesh.positions[i * 3] < -0.9 && mesh.positions[i * 3 + 1] < 0.1)
        .unwrap();
    assert_eq!([mesh.uvs[i * 2], mesh.uvs[i * 2 + 1]], [0.0, 1.0]);
    assert_consistent_winding(m);
}

#[test]
fn gltf_with_external_buffer_and_image() {
    let t = TempDir::new("hds-test").unwrap();
    let bin = triangle_bin();
    fs::write(t.path().join("tri.bin"), &bin).unwrap();
    fs::create_dir_all(t.path().join("textures")).unwrap();
    fs::write(t.path().join("textures/paint.png"), png_2x2()).unwrap();
    let json = TRIANGLE_JSON
        .replace("IMAGE", r#"{"uri": "textures/paint.png"}"#)
        .replace("VIEWS", "")
        .replace(
            "BUFFER",
            &format!(r#"{{"byteLength": {}, "uri": "tri.bin"}}"#, bin.len()),
        );
    let path = t.path().join("tri.gltf");
    fs::write(&path, json).unwrap();
    let imp = import_file(&path, &no_converters()).unwrap();
    assert_eq!(imp.model.textures.len(), 1);
    assert_eq!(imp.model.textures[0].file, "paint.png");
}

#[test]
fn obj_with_mtl_texture_and_guessed_units() {
    let t = TempDir::new("hds-test").unwrap();
    fs::write(
        t.path().join("table.obj"),
        "mtllib table.mtl\nv 0 0 0\nv 120 0 0\nv 120 75 0\nv 0 75 0\nv 0 0 80\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvn 0 0 1\nusemtl Top\nf 1/1/1 2/2/1 3/3/1 4/4/1\nusemtl Leg\nf 1 2 5\n",
    )
    .unwrap();
    fs::write(
        t.path().join("table.mtl"),
        "newmtl Top\nKd 0.5 0.4 0.3\nmap_Kd oak.png\nnewmtl Leg\nKd 0.1 0.1 0.1\nd 0.8\n",
    )
    .unwrap();
    fs::write(t.path().join("oak.png"), png_2x2()).unwrap();
    let imp = import_file(&t.path().join("table.obj"), &no_converters()).unwrap();
    assert_eq!(
        imp.info.units,
        Units::Centimetres,
        "120 units wide → centimetres"
    );
    assert!(!imp.info.units_from_file);
    assert!(imp
        .info
        .warnings
        .iter()
        .any(|w| w.contains("centimetres were assumed")));
    assert_near(imp.model.size, [1.2, 0.8, 0.75]);
    assert_eq!(imp.model.triangle_count(), 3);
    let top = imp
        .model
        .materials
        .iter()
        .find(|m| m.name == "Top")
        .unwrap();
    assert!(top.texture.is_some());
    let leg = imp
        .model
        .materials
        .iter()
        .find(|m| m.name == "Leg")
        .unwrap();
    assert!((leg.color[3] - 0.8).abs() < 1e-6);
    // Explicit units win.
    let imp = import_file(
        &t.path().join("table.obj"),
        &ImportOptions {
            units: Units::Millimetres,
            ..no_converters()
        },
    )
    .unwrap();
    assert_near(imp.model.size, [0.12, 0.08, 0.075]);
}

#[test]
fn stl_ascii_and_binary_in_millimetres() {
    let t = TempDir::new("hds-test").unwrap();
    let ascii = "solid part\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 100 0 0\nvertex 0 50 0\nendloop\nendfacet\nfacet normal 0 -1 0\nouter loop\nvertex 0 0 0\nvertex 100 0 0\nvertex 0 0 200\nendloop\nendfacet\nendsolid part\n";
    fs::write(t.path().join("a.stl"), ascii).unwrap();
    let a = import_file(&t.path().join("a.stl"), &no_converters()).unwrap();
    assert_near(a.model.size, [0.1, 0.05, 0.2]);
    assert_eq!(a.info.units, Units::Millimetres);
    // Same triangles in binary form.
    let mut bin = vec![0u8; 80];
    bin.extend_from_slice(&2u32.to_le_bytes());
    for tri in [
        [[0f32, 0., 0.], [100., 0., 0.], [0., 50., 0.]],
        [[0., 0., 0.], [100., 0., 0.], [0., 0., 200.]],
    ] {
        bin.extend_from_slice(&[0u8; 12]);
        for v in tri {
            for c in v {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        bin.extend_from_slice(&[0, 0]);
    }
    fs::write(t.path().join("b.stl"), bin).unwrap();
    let b = import_file(&t.path().join("b.stl"), &no_converters()).unwrap();
    assert_near(b.model.size, a.model.size);
    assert_eq!(b.model.triangle_count(), 2);
}

#[test]
fn sketchup_files_explain_the_export_workflow() {
    let t = TempDir::new("hds-test").unwrap();
    let skp = t.path().join("sofa.skp");
    fs::write(&skp, b"\xff\xfe\xffSketchUp Model").unwrap();
    let e = import_file(&skp, &no_converters()).err().unwrap();
    assert!(matches!(e, AssetError::SketchUp));
    assert!(e.to_string().contains("Collada File (.dae)"));
    let zip = t.path().join("sofa.zip");
    write_zip(&zip, &[("sofa.skp", b"x"), ("readme.txt", b"hello")]);
    assert!(matches!(
        import_file(&zip, &no_converters()),
        Err(AssetError::SketchUp)
    ));
    let zip = t.path().join("empty.zip");
    write_zip(&zip, &[("notes.txt", b"x")]);
    assert!(matches!(
        import_file(&zip, &no_converters()),
        Err(AssetError::NothingInArchive)
    ));
    let other = t.path().join("model.xyz");
    fs::write(&other, b"x").unwrap();
    assert!(matches!(
        import_file(&other, &no_converters()),
        Err(AssetError::Unsupported(_))
    ));
    let fbx = t.path().join("model.fbx");
    fs::write(&fbx, b"x").unwrap();
    assert!(matches!(
        import_file(&fbx, &no_converters()),
        Err(AssetError::NoConverter(_))
    ));
}

#[test]
fn archives_cannot_write_outside_their_folder() {
    let t = TempDir::new("hds-test").unwrap();
    let zip = t.path().join("evil.zip");
    write_zip(
        &zip,
        &[
            ("../escape.dae", CHAIR_DAE.as_bytes()),
            ("ok/chair.dae", CHAIR_DAE.as_bytes()),
        ],
    );
    let imp = import_file(&zip, &no_converters()).unwrap();
    assert_eq!(imp.info.model_file, "ok/chair.dae");
    assert!(!t.path().join("escape.dae").exists());
}

/// Converts with the Blender installed on this computer, if any.
#[test]
fn fbx_through_blender_when_installed() {
    let conv = Converters::detect();
    let Some(blender) = conv.blender.clone() else {
        eprintln!("Blender not installed: conversion test skipped");
        return;
    };
    let t = TempDir::new("hds-test").unwrap();
    let fbx = t.path().join("box.fbx");
    let status = std::process::Command::new(&blender)
        .args([
            "--background",
            "--factory-startup",
            "--python-exit-code",
            "3",
            "--python-expr",
            "import bpy,sys\nbpy.ops.wm.read_factory_settings(use_empty=True)\nbpy.ops.mesh.primitive_cube_add(size=1)\nbpy.context.object.scale=(2,1,0.5)\nbpy.ops.export_scene.fbx(filepath=sys.argv[-1])",
            "--",
        ])
        .arg(&fbx)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(
        status.success() && fbx.is_file(),
        "Blender could not write the test FBX"
    );
    let imp = import_file(
        &fbx,
        &ImportOptions {
            units: Units::Auto,
            converters: conv,
        },
    )
    .unwrap();
    assert_eq!(imp.info.converted_with.as_deref(), Some("Blender"));
    assert_eq!(imp.info.format, "fbx");
    // Blender is Z-up: 2 wide (x), 1 deep (y), 0.5 tall (z).
    assert_near(imp.model.size, [2.0, 1.0, 0.5]);
    assert_eq!(imp.model.triangle_count(), 12);

    // Real exporter output: textured glTF (separate files), OBJ+MTL and PLY.
    let png = t.path().join("checker.png");
    fs::write(&png, png_2x2()).unwrap();
    let script = r#"
import bpy, sys
out, png = sys.argv[-2], sys.argv[-1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cube_add(size=1)
ob = bpy.context.object
ob.scale = (2, 1, 0.5)
bpy.ops.object.transform_apply(scale=True)
mat = bpy.data.materials.new('Checker')
mat.use_nodes = True
tex = mat.node_tree.nodes.new('ShaderNodeTexImage')
tex.image = bpy.data.images.load(png)
mat.node_tree.links.new(tex.outputs['Color'], mat.node_tree.nodes['Principled BSDF'].inputs['Base Color'])
ob.data.materials.append(mat)
bpy.ops.export_scene.gltf(filepath=out + '/sep.gltf', export_format='GLTF_SEPARATE')
bpy.ops.wm.obj_export(filepath=out + '/box.obj', path_mode='COPY')
bpy.ops.wm.ply_export(filepath=out + '/box.ply')
"#;
    let status = std::process::Command::new(&blender)
        .args([
            "--background",
            "--factory-startup",
            "--python-exit-code",
            "3",
            "--python-expr",
            script,
            "--",
        ])
        .arg(t.path())
        .arg(&png)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let opts = ImportOptions {
        units: Units::Auto,
        converters: Converters::detect(),
    };
    for file in ["sep.gltf", "box.obj", "box.ply"] {
        let imp =
            import_file(&t.path().join(file), &opts).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_near(imp.model.size, [2.0, 1.0, 0.5]);
        assert_eq!(imp.model.triangle_count(), 12, "{file}");
        assert_consistent_winding(&imp.model);
        if file != "box.ply" {
            assert_eq!(imp.model.textures.len(), 1, "{file} texture");
        }
    }
}

#[test]
fn library_import_dedup_metadata_folders_and_rebuild() {
    let t = TempDir::new("hds-test").unwrap();
    let zip = t.path().join("modern_chair-02.zip");
    write_zip(
        &zip,
        &[
            ("model.dae", CHAIR_DAE.as_bytes()),
            ("chair/wood grain.png", &png_2x2()),
            ("LICENSE.txt", b"3D Warehouse General Model License"),
        ],
    );
    let root = t.path().join("library");
    let mut lib = Library::open(&root).unwrap();
    let out = lib
        .import(
            &zip,
            &no_converters(),
            ImportMeta {
                source_url: Some("https://3dwarehouse.sketchup.com/model/abc".into()),
                license: Some(License::Warehouse3d),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!out.duplicate);
    let e = out.entry.clone();
    assert_eq!(e.name, "Modern chair 02");
    assert_eq!(e.category, "Furniture");
    assert_eq!(e.license, License::Warehouse3d);
    assert_eq!(
        e.license_note.as_deref(),
        Some("3D Warehouse General Model License")
    );
    assert_eq!(e.author.as_deref(), Some("Jane Modeler"));
    assert_eq!(e.file_size, fs::metadata(&zip).unwrap().len());
    assert_eq!((e.triangles, e.materials, e.textures), (4, 2, 1));
    let thumb = lib.thumbnail(&e.id).unwrap();
    let img = thumbnail::decode_image(&thumb).unwrap();
    assert_eq!((img.width, img.height), (256, 256));
    assert!(
        img.rgba.chunks_exact(4).any(|p| p[3] == 255),
        "thumbnail shows the model"
    );
    assert!(lib.source_file(&e.id).is_some(), "original kept");
    assert_eq!(lib.model(&e.id).unwrap().triangle_count(), 4);

    // Same file again: duplicate, nothing added.
    let copy = t.path().join("copy.zip");
    fs::copy(&zip, &copy).unwrap();
    let again = lib
        .import(&copy, &no_converters(), ImportMeta::default())
        .unwrap();
    assert!(again.duplicate);
    assert_eq!(again.entry.id, e.id);
    assert_eq!(lib.entries().len(), 1);

    // Metadata edits, units, folders, recently used.
    let u = lib
        .update(
            &e.id,
            AssetPatch {
                tags: Some(vec!["Chair".into(), " wood ".into(), "chair".into()]),
                favorite: Some(true),
                folder: Some("Dining".into()),
                units: Some(Units::Centimetres),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(u.tags, vec!["chair", "wood"]);
    assert!(u.favorite);
    assert_near(u.size, [0.4, 0.2, 0.3]);
    assert!(lib
        .update(
            &e.id,
            AssetPatch {
                size: Some([0.0, 1.0, 1.0]),
                ..Default::default()
            }
        )
        .is_err());
    lib.touch(&e.id).unwrap();
    lib.add_folder("Outdoor").unwrap();
    assert_eq!(lib.folders(), vec!["Dining", "Outdoor"]);
    lib.rename_folder("Dining", Some("Dining room")).unwrap();
    assert_eq!(
        lib.entry(&e.id).unwrap().folder.as_deref(),
        Some("Dining room")
    );

    // The index survives reopening, and is rebuilt if lost.
    let reopened = Library::open(&root).unwrap();
    assert_eq!(reopened.entries(), lib.entries());
    fs::write(root.join("index.json"), b"{broken").unwrap();
    let rebuilt = Library::open(&root).unwrap();
    assert_eq!(rebuilt.entries().len(), 1);
    assert!(rebuilt.entries()[0].last_used_unix.is_some());

    lib.delete(&e.id).unwrap();
    assert!(lib.entries().is_empty());
    assert!(!root.join("assets").join(&e.id).exists());
    let _: PathBuf = root;
}
