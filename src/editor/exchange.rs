// Models are imported as new, independent assets. The VOX subset deliberately
// rejects multi-model files instead of silently dropping additional models.
use super::*;
use anyhow::{ensure, Result};
use std::io::{Cursor, Read};

fn side(n: i32) -> Result<i32> {
    SIZES
        .into_iter()
        .find(|&s| s >= n)
        .ok_or_else(|| anyhow::anyhow!("Model exceeds 64 voxels"))
}
fn png_asset(data: &[u8]) -> Result<Asset> {
    let mut decoder = png::Decoder::new(data);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let (w, h) = reader.info().size();
    ensure!(w <= 64 && h <= 64, "PNG must fit 64 × 64 pixels");
    let mut buf = vec![0; reader.output_buffer_size()];
    let out = reader.next_frame(&mut buf)?;
    let mut asset = Asset::new("Image", side(w.max(h) as i32)?, false);
    for (i, pixel) in buf[..out.buffer_size()]
        .chunks_exact(out.color_type.samples())
        .enumerate()
    {
        let (rgb, alpha) = match pixel {
            [r, g, b, a] => ([*r, *g, *b], *a),
            [r, g, b] => ([*r, *g, *b], 255),
            [l, a] => ([*l; 3], *a),
            [l] => ([*l; 3], 255),
            _ => anyhow::bail!("Unsupported PNG"),
        };
        if alpha > 0 {
            asset
                .paint
                .push(([(i as u32 % w) as i32, 0, (i as u32 / w) as i32], rgb));
        }
    }
    Ok(asset)
}
fn png_slice(cells: &Cells, n: i32, axis: usize, layer: i32) -> Result<Vec<u8>> {
    let mut pixels = vec![0; n as usize * n as usize * 4];
    for (&[x, y, z], &[r, g, b]) in cells {
        let (u, v, k) = match axis {
            0 => (z, n - 1 - y, x),
            1 => (x, z, y),
            _ => (x, n - 1 - y, z),
        };
        if k == layer {
            let i = ((v * n + u) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    let mut bytes = vec![];
    let mut enc = png::Encoder::new(&mut bytes, n as u32, n as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header()?.write_image_data(&pixels)?;
    Ok(bytes)
}
fn vox_asset(data: &[u8]) -> Result<Asset> {
    let word = |p: &[u8]| u32::from_le_bytes(p[..4].try_into().unwrap()) as usize;
    ensure!(
        data.len() >= 20 && &data[..4] == b"VOX " && &data[8..12] == b"MAIN",
        "Invalid VOX header"
    );
    let mut chunks = Cursor::new(&data[20..]);
    let mut size = None;
    let mut points = None;
    let mut palette = None;
    while chunks.position() < (data.len() - 20) as u64 {
        let mut header = [0; 12];
        chunks.read_exact(&mut header)?;
        let len = word(&header[4..]);
        let start = chunks.position() as usize;
        ensure!(len <= data.len() - 20 - start, "Truncated VOX chunk");
        let part = &data[20 + start..20 + start + len];
        chunks.set_position((start + len) as u64);
        match &header[..4] {
            b"SIZE" => {
                ensure!(len == 12 && size.is_none(), "Use a single VOX model");
                let dims = [word(part), word(&part[4..]), word(&part[8..])];
                ensure!(
                    dims.iter().all(|v| (1..=64).contains(v)),
                    "VOX must fit 64³"
                );
                size = Some(dims);
            }
            b"XYZI" => {
                ensure!(
                    points.is_none()
                        && len >= 4
                        && len % 4 == 0
                        && word(part) == len / 4 - 1
                        && word(part) <= 64 * 64 * 64,
                    "Invalid VOX cells"
                );
                points = Some(&part[4..]);
            }
            b"RGBA" => {
                ensure!(len == 1024, "Invalid palette");
                palette = Some(part);
            }
            _ => {}
        }
    }
    let dims = size.ok_or_else(|| anyhow::anyhow!("Missing VOX size"))?;
    let mut asset = Asset::new("Model", side(*dims.iter().max().unwrap() as i32)?, false);
    let palette =
        palette.ok_or_else(|| anyhow::anyhow!("Save VOX with an explicit RGBA palette"))?;
    for p in points
        .ok_or_else(|| anyhow::anyhow!("Missing VOX cells"))?
        .chunks_exact(4)
    {
        ensure!(
            p[3] != 0 && (0..3).all(|i| (p[i] as usize) < dims[i]),
            "Invalid VOX coordinate or color"
        );
        let start = (p[3] as usize - 1) * 4;
        asset.paint.push((
            [p[0] as i32, p[2] as i32, p[1] as i32],
            palette[start..start + 3].try_into()?,
        ));
    }
    Ok(asset)
}
fn vox_bytes(cells: &Cells, n: i32) -> Result<Vec<u8>> {
    let mut colors = std::collections::BTreeMap::new();
    let mut palette = [0; 1024];
    let mut points = (cells.len() as u32).to_le_bytes().to_vec();
    for (&[x, y, z], rgb) in cells {
        let next = colors.len() + 1;
        let index = *colors.entry(*rgb).or_insert(next);
        ensure!(index <= 255, "VOX supports at most 255 colors");
        let k = (index - 1) * 4;
        palette[k..k + 3].copy_from_slice(rgb);
        palette[k + 3] = 255;
        points.extend([x as u8, z as u8, y as u8, index as u8]);
    }
    let mut bytes = b"VOX ".to_vec();
    bytes.extend(150u32.to_le_bytes());
    bytes.extend(b"MAIN");
    bytes.extend([0; 8]);
    let dims = n.to_le_bytes().repeat(3);
    for (tag, data) in [
        (b"SIZE", dims.as_slice()),
        (b"XYZI", &points),
        (b"RGBA", &palette),
    ] {
        bytes.extend(tag);
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(data);
    }
    let len = (bytes.len() - 20) as u32;
    bytes[16..20].copy_from_slice(&len.to_le_bytes());
    Ok(bytes)
}
impl Studio {
    pub fn import_model(&mut self, bytes: &[u8], name: &str) -> Result<()> {
        ensure!(bytes.len() <= 4 << 20, "Model file exceeds 4 MiB");
        let mut a = if bytes.starts_with(b"VOX ") {
            vox_asset(bytes)?
        } else {
            png_asset(bytes)?
        };
        a.name = name.chars().take(64).collect();
        self.stop();
        self.tracker.active = false;
        self.source.active = false;
        self.asset = self.scene.assets.len();
        self.snap = a.size;
        self.scene.assets.push(a);
        self.design = true;
        self.selected = None;
        self.layer = 0;
        self.axis = 1;
        self.touch.sheet = Sheet::Canvas;
        self.touch.nav = Navigation::Edit;
        self.touch.slice = !bytes.starts_with(b"VOX ");
        self.brush = Brush::Paint;
        self.commit(false);
        Ok(())
    }
    pub(super) fn exchange(&mut self, ui: &mut Ui) {
        let a = &self.scene.assets[self.asset];
        let cells = &self.cache[self.asset];
        #[cfg(target_arch = "wasm32")]
        if ui.button("Import .vox or .png").clicked() {
            crate::web::open();
        }
        #[cfg(not(target_arch = "wasm32"))]
        ui.label("Drop a .vox or .png onto Studio to import.");
        for (name, button) in [
            ("model.vox", "Export VOX"),
            ("slice.png", "Export slice PNG"),
        ] {
            if !ui.button(button).clicked() {
                continue;
            }
            let result = if name == "model.vox" {
                vox_bytes(cells, a.size)
            } else {
                png_slice(cells, a.size, self.axis, self.layer)
            };
            self.status = match result.and_then(|bytes| {
                #[cfg(target_arch = "wasm32")]
                crate::web::download_model(&bytes, name);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    use std::io::Write;
                    let target = self.path.with_file_name(name);
                    std::fs::File::create_new(&target)?.write_all(&bytes)?;
                    return Ok(format!("Exported {}", target.display()));
                }
                #[cfg(target_arch = "wasm32")]
                Ok(format!("Downloaded {name}"))
            }) {
                Ok(msg) => msg,
                Err(e) => e.to_string(),
            };
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange_coordinates_and_colors() {
        let cells = Cells::from([([1, 0, 3], [0, 12, 233]), ([7, 0, 5], [222, 11, 33])]);
        for model in [
            vox_asset(&vox_bytes(&cells, 8).unwrap()).unwrap(),
            png_asset(&png_slice(&cells, 8, 1, 0).unwrap()).unwrap(),
        ] {
            assert_eq!(model.paint.into_iter().collect::<Cells>(), cells);
        }
        assert!(vox_asset(b"VOX ").is_err());
    }
}
