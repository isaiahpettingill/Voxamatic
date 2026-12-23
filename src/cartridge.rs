//! The archive is read in memory. No archive path is ever extracted.
use crate::{
    display::{Frame, View, H, W},
    model::Scene,
    script::Game,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
pub const MAX_FILE: usize = 32 << 20;
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Metadata {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub license: String,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    #[serde(flatten)]
    meta: Metadata,
    entry: String,
    cover: String,
    scene: String,
}
pub struct Cartridge {
    pub scene: Scene,
    pub wasm: Vec<u8>,
    pub cover: Vec<u8>,
}
pub(crate) fn check_cover(bytes: &[u8]) -> Result<()> {
    ensure!(bytes.len() <= 4 << 20, "Cover exceeds 4 MiB");
    let mut reader = png::Decoder::new(bytes).read_info()?;
    let info = reader.info();
    ensure!(
        info.width <= 2048 && info.height <= 2048,
        "Cover exceeds 2048 px"
    );
    reader.next_frame(&mut vec![0; reader.output_buffer_size()])?;
    Ok(())
}
pub fn preview(scene: &Scene) -> Result<Vec<u8>> {
    let assets = scene.compile()?;
    let mut frame = Frame::new(View {
        center: scene.camera.map(|v| v as f32),
        ..Default::default()
    });
    for (i, o) in scene.objects.iter().enumerate() {
        frame.draw(
            &o.transform
                .orient(&assets[o.asset], scene.assets[o.asset].size),
            o.at.map(|v| v as f32),
            i + 1,
            false,
        );
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, W as u32, H as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header()?.write_image_data(
        &frame
            .image
            .pixels
            .iter()
            .flat_map(|v| v.to_array())
            .collect::<Vec<_>>(),
    )?;
    Ok(out)
}
impl Cartridge {
    pub fn pack(scene: &Scene, wasm: &[u8], cover: &[u8]) -> Result<Vec<u8>> {
        check_cover(cover)?;
        Game::new(scene, wasm)?;
        let manifest = Manifest {
            format: 1,
            meta: scene.meta.clone(),
            entry: "game.wasm".into(),
            cover: "cover.png".into(),
            scene: "scene.json".into(),
        };
        let data = serde_json::to_vec(scene)?;
        let json = serde_json::to_vec_pretty(&manifest)?;
        ensure!(
            data.len() <= 24 << 20 && json.len() <= 16384,
            "Scene or manifest too large"
        );
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            ("manifest.json", json.as_slice()),
            ("game.wasm", wasm),
            ("scene.json", &data),
            ("cover.png", cover),
        ] {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            zip.write_all(bytes)?;
        }
        let out = zip.finish()?.into_inner();
        ensure!(out.len() <= MAX_FILE, "Cartridge too large");
        Ok(out)
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_FILE, "Cartridge exceeds 32 MiB");
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        ensure!(zip.len() == 4, "Expected four files");
        let mut file = |name: &str, limit: u64| -> Result<Vec<u8>> {
            let f = zip.by_name(name)?;
            ensure!(f.size() <= limit, "{name} too large");
            let mut buf = vec![];
            f.take(limit + 1).read_to_end(&mut buf)?;
            ensure!(buf.len() as u64 <= limit, "{name} too large");
            Ok(buf)
        };
        let m: Manifest = serde_json::from_slice(&file("manifest.json", 16384)?)?;
        ensure!(
            m.format == 1
                && m.entry == "game.wasm"
                && m.cover == "cover.png"
                && m.scene == "scene.json",
            "Unsupported manifest"
        );
        let mut scene: Scene = serde_json::from_slice(&file("scene.json", 24 << 20)?)?;
        scene.meta = m.meta;
        let wasm = file("game.wasm", 4 << 20)?;
        let cover = file("cover.png", 4 << 20)?;
        check_cover(&cover)?;
        Game::new(&scene, &wasm)?;
        Ok(Self { scene, wasm, cover })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let mut bytes = vec![];
        std::fs::File::open(path)?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::read(&bytes)
    }
}
