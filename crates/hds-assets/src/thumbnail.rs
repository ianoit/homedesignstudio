//! Thumbnails: a small CPU rasteriser (z-buffer, Lambert shading, texture
//! sampling) that draws a model from the front-right, encoded as PNG.
//! Runs anywhere, without a GPU or a window.
use glam::{DVec2, DVec3};

use crate::model::Model;

/// Decoded RGBA8 image.
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Decode PNG or JPEG bytes (other formats return `None`).
pub fn decode_image(bytes: &[u8]) -> Option<Image> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width as usize, info.height as usize);
        let px = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => px.to_vec(),
            png::ColorType::Rgb => px
                .chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => px
                .chunks_exact(2)
                .flat_map(|c| [c[0], c[0], c[0], c[1]])
                .collect(),
            png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::Indexed => return None,
        };
        return Some(Image {
            width: w,
            height: h,
            rgba,
        });
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        use zune_jpeg::zune_core::bytestream::ZCursor;
        use zune_jpeg::zune_core::colorspace::ColorSpace;
        use zune_jpeg::zune_core::options::DecoderOptions;
        let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
        let rgba = dec.decode().ok()?;
        let (w, h) = dec.dimensions()?;
        if rgba.len() != w * h * 4 {
            return None;
        }
        return Some(Image {
            width: w,
            height: h,
            rgba,
        });
    }
    None
}

/// Encode RGBA8 pixels as PNG.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("PNG header to memory");
        w.write_image_data(rgba).expect("PNG data to memory");
    }
    out
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn linear_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Render `model` into a `size`×`size` PNG with a transparent background.
pub fn render_png(model: &Model, size: u32) -> Vec<u8> {
    let rgba = render(model, size as usize);
    encode_png(size, size, &rgba)
}

/// Render RGBA8 pixels (2×2 supersampled).
pub fn render(model: &Model, size: usize) -> Vec<u8> {
    const SS: usize = 2;
    let n = size * SS;
    let textures: Vec<Option<Image>> = model
        .textures
        .iter()
        .map(|t| decode_image(&t.bytes))
        .collect();
    // View from the front-right, a little above.
    let (az, el) = (32f64.to_radians(), 24f64.to_radians());
    let eye = DVec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos());
    let right = DVec3::Y.cross(eye).normalize();
    let up = eye.cross(right);
    let light = DVec3::new(0.45, 0.85, 0.55).normalize();
    let fill = DVec3::new(-0.6, 0.3, 0.2).normalize();

    // Fit the bounding box.
    let [w, d, h] = model.size;
    let corners = [
        (-0.5, 0.0, -0.5),
        (0.5, 0.0, -0.5),
        (0.5, 0.0, 0.5),
        (-0.5, 0.0, 0.5),
        (-0.5, 1.0, -0.5),
        (0.5, 1.0, -0.5),
        (0.5, 1.0, 0.5),
        (-0.5, 1.0, 0.5),
    ]
    .map(|(x, y, z)| DVec3::new(x * w, y * h, z * d));
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for c in corners {
        let s = DVec2::new(c.dot(right), c.dot(up));
        lo = lo.min(s);
        hi = hi.max(s);
    }
    let extent = (hi - lo).max_element().max(1e-6);
    let scale = n as f64 * 0.88 / extent;
    let mid = (lo + hi) * 0.5;
    let to_screen = |p: DVec3| -> DVec3 {
        let s = DVec2::new(p.dot(right), p.dot(up)) - mid;
        DVec3::new(
            n as f64 * 0.5 + s.x * scale,
            n as f64 * 0.5 - s.y * scale,
            p.dot(eye),
        )
    };

    let mut color = vec![[0f64; 4]; n * n];
    let mut depth = vec![f64::NEG_INFINITY; n * n];
    // Opaque parts first, then transparent ones blended without depth writes.
    for pass in 0..2 {
        for part in &model.parts {
            let Some(mat) = model.materials.get(part.material as usize) else {
                continue;
            };
            let transparent = mat.color[3] < 0.98;
            if (pass == 1) != transparent {
                continue;
            }
            let tex = mat
                .texture
                .and_then(|t| textures.get(t as usize))
                .and_then(Option::as_ref);
            let base = DVec3::new(
                srgb_to_linear(mat.color[0] as f64),
                srgb_to_linear(mat.color[1] as f64),
                srgb_to_linear(mat.color[2] as f64),
            );
            let m = &part.mesh;
            let pos = |i: u32| {
                DVec3::new(
                    m.positions[i as usize * 3] as f64,
                    m.positions[i as usize * 3 + 1] as f64,
                    m.positions[i as usize * 3 + 2] as f64,
                )
            };
            let nrm = |i: u32| {
                DVec3::new(
                    m.normals[i as usize * 3] as f64,
                    m.normals[i as usize * 3 + 1] as f64,
                    m.normals[i as usize * 3 + 2] as f64,
                )
            };
            let uv = |i: u32| {
                DVec2::new(
                    m.uvs[i as usize * 2] as f64,
                    m.uvs[i as usize * 2 + 1] as f64,
                )
            };
            for t in m.indices.chunks_exact(3) {
                let s = [
                    to_screen(pos(t[0])),
                    to_screen(pos(t[1])),
                    to_screen(pos(t[2])),
                ];
                let area =
                    (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[1].y - s[0].y) * (s[2].x - s[0].x);
                if area.abs() < 1e-12 {
                    continue;
                }
                let x0 = s
                    .iter()
                    .map(|p| p.x)
                    .fold(f64::INFINITY, f64::min)
                    .floor()
                    .max(0.0) as usize;
                let x1 = (s
                    .iter()
                    .map(|p| p.x)
                    .fold(f64::NEG_INFINITY, f64::max)
                    .ceil() as usize)
                    .min(n - 1);
                let y0 = s
                    .iter()
                    .map(|p| p.y)
                    .fold(f64::INFINITY, f64::min)
                    .floor()
                    .max(0.0) as usize;
                let y1 = (s
                    .iter()
                    .map(|p| p.y)
                    .fold(f64::NEG_INFINITY, f64::max)
                    .ceil() as usize)
                    .min(n - 1);
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                let (n0, n1, n2) = (nrm(t[0]), nrm(t[1]), nrm(t[2]));
                let (u0, u1, u2) = (uv(t[0]), uv(t[1]), uv(t[2]));
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                        let w0 =
                            ((s[1].x - px) * (s[2].y - py) - (s[1].y - py) * (s[2].x - px)) / area;
                        let w1 =
                            ((s[2].x - px) * (s[0].y - py) - (s[2].y - py) * (s[0].x - px)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                            continue;
                        }
                        let z = w0 * s[0].z + w1 * s[1].z + w2 * s[2].z;
                        let k = y * n + x;
                        if z <= depth[k] {
                            continue;
                        }
                        let mut nn = (n0 * w0 + n1 * w1 + n2 * w2).normalize_or_zero();
                        if nn.dot(eye) < 0.0 {
                            nn = -nn;
                        }
                        let mut c = base;
                        let mut alpha = mat.color[3] as f64;
                        if let Some(img) = tex {
                            let u = u0 * w0 + u1 * w1 + u2 * w2;
                            let (tx, ty) = (u.x.rem_euclid(1.0), (1.0 - u.y).rem_euclid(1.0));
                            let ix = ((tx * img.width as f64) as usize).min(img.width - 1);
                            let iy = ((ty * img.height as f64) as usize).min(img.height - 1);
                            let p = &img.rgba[(iy * img.width + ix) * 4..][..4];
                            c *= DVec3::new(
                                srgb_to_linear(p[0] as f64 / 255.0),
                                srgb_to_linear(p[1] as f64 / 255.0),
                                srgb_to_linear(p[2] as f64 / 255.0),
                            );
                            alpha *= p[3] as f64 / 255.0;
                            if alpha < 0.3 && !transparent {
                                continue; // cut-out (leaves, fences)
                            }
                        }
                        let shade =
                            0.28 + 0.62 * nn.dot(light).max(0.0) + 0.18 * nn.dot(fill).max(0.0);
                        let lit = c * shade;
                        if transparent {
                            let a = alpha.clamp(0.15, 1.0);
                            let dst = color[k];
                            color[k] = [
                                dst[0] * (1.0 - a) + lit.x * a,
                                dst[1] * (1.0 - a) + lit.y * a,
                                dst[2] * (1.0 - a) + lit.z * a,
                                dst[3] + (1.0 - dst[3]) * a,
                            ];
                        } else {
                            color[k] = [lit.x, lit.y, lit.z, 1.0];
                            depth[k] = z;
                        }
                    }
                }
            }
        }
    }
    // Downsample (premultiplied average) and convert to sRGB.
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0f64; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let c = color[(y * SS + sy) * n + x * SS + sx];
                    acc[0] += c[0] * c[3];
                    acc[1] += c[1] * c[3];
                    acc[2] += c[2] * c[3];
                    acc[3] += c[3];
                }
            }
            let a = acc[3] / (SS * SS) as f64;
            let o = &mut out[(y * size + x) * 4..][..4];
            if a > 0.0 {
                for i in 0..3 {
                    o[i] = (linear_to_srgb(acc[i] / acc[3]) * 255.0).round() as u8;
                }
            }
            o[3] = (a * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{normalize, ModelMaterial, RawModel, RawVertex, UpAxis};

    fn cube(color: [f32; 4]) -> Model {
        let mut raw = RawModel::default();
        let m = raw.add_material(ModelMaterial {
            name: "Red".into(),
            color,
            texture: None,
            double_sided: false,
        });
        let p = |x: f64, y: f64, z: f64| RawVertex {
            p: DVec3::new(x, y, z),
            n: None,
            uv: [0.0, 0.0],
        };
        let c = [
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(1., 0., 1.),
            p(1., 1., 1.),
            p(0., 1., 1.),
        ];
        for f in [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [1, 2, 6, 5],
            [0, 4, 7, 3],
        ] {
            raw.push_tri(m, [c[f[0]], c[f[1]], c[f[2]]]);
            raw.push_tri(m, [c[f[0]], c[f[2]], c[f[3]]]);
        }
        normalize(raw, UpAxis::Y, 1.0).unwrap().0
    }

    #[test]
    fn renders_the_model_centred_with_shading() {
        let px = render(&cube([0.8, 0.1, 0.1, 1.0]), 64);
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0, "transparent background");
        assert_eq!(at(32, 32)[3], 255, "model in the middle");
        assert!(at(32, 32)[0] > at(32, 32)[1] * 2, "red");
        // Three visible faces have different brightness.
        let top = at(32, 14);
        let left = at(22, 40);
        let right = at(44, 40);
        assert!(top[3] == 255 && left[3] == 255 && right[3] == 255);
        assert!(
            top[0] != left[0] || left[0] != right[0],
            "lit faces differ: {top:?} {left:?} {right:?}"
        );
        let png = render_png(&cube([0.2, 0.6, 0.2, 1.0]), 32);
        let img = decode_image(&png).unwrap();
        assert_eq!((img.width, img.height), (32, 32));
    }
}
