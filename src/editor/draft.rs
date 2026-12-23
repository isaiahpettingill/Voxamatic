// Editable projects do not need a successful build. Binary-only cartridges
// retain their module until the user explicitly imports replacement source.
use super::*;
use crate::cartridge::MAX_FILE;
use anyhow::{ensure, Result};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

impl Studio {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn portable(path: &std::path::Path) -> Result<Self> {
        let mut bytes = vec![];
        std::fs::File::open(path)?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)?;
        let mut studio = Self::read_project(&bytes)?;
        studio.path = path.into();
        Ok(studio)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save_portable(&mut self) -> bool {
        let result = self.project_bytes().and_then(|bytes| {
            let mut temp = tempfile::NamedTempFile::new_in(
                self.path.parent().unwrap_or(std::path::Path::new(".")),
            )?;
            temp.write_all(&bytes)?;
            temp.persist(&self.path)?;
            Ok(())
        });
        if let Err(e) = result {
            self.status = e.to_string();
            return false;
        }
        self.saved = self.scene.clone();
        self.source.saved = self.source.text.clone();
        self.status = "Saved editable project".into();
        true
    }
    pub fn project_bytes(&self) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, data: &[u8], limit: usize| -> Result<()> {
            ensure!(data.len() <= limit, "{name} is too large");
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            zip.write_all(data)?;
            Ok(())
        };
        add("format", b"voxamatic-project-1", 64)?;
        add("scene.json", &serde_json::to_vec(&self.scene)?, 24 << 20)?;
        if self.source.available() {
            add("main.ts", self.source.text.as_bytes(), 1 << 20)?;
        } else {
            add("game.wasm", &self.bytes()?, 4 << 20)?;
        }
        if let Some(cover) = &self.cover {
            add("cover.png", cover, 4 << 20)?;
        }
        let out = zip.finish()?.into_inner();
        ensure!(out.len() <= MAX_FILE, "Project exceeds 32 MiB");
        Ok(out)
    }
    pub fn read_project(data: &[u8]) -> Result<Self> {
        ensure!(data.len() <= MAX_FILE, "Project exceeds 32 MiB");
        let mut zip = ZipArchive::new(Cursor::new(data))?;
        let source = zip.index_for_name("main.ts").is_some();
        let cover = zip.index_for_name("cover.png").is_some();
        ensure!(
            zip.len() == 3 + usize::from(cover),
            "Unexpected project entries"
        );
        let mut read = |name: &str, max: u64| -> Result<Vec<u8>> {
            let mut bytes = vec![];
            zip.by_name(name)?.take(max + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 <= max, "{name} too large");
            Ok(bytes)
        };
        ensure!(
            read("format", 64)? == b"voxamatic-project-1",
            "Unknown project format"
        );
        let mut s = Self::from_scene(serde_json::from_slice(&read("scene.json", 24 << 20)?)?)?;
        if source {
            s.source = Source::new(
                "main.ts".into(),
                String::from_utf8(read("main.ts", 1 << 20)?)?,
                false,
            );
        } else {
            s.source = Source::empty();
            s.embedded = Some(read("game.wasm", 4 << 20)?);
        }
        if cover {
            let bytes = read("cover.png", 4 << 20)?;
            crate::cartridge::check_cover(&bytes)?;
            s.cover = Some(bytes);
        }
        Ok(s)
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn new_template(kind: &str) -> Result<Self> {
        let mut s = match kind {
            "snake" => Self::from_scene(Scene::snake())?,
            "pier" | "rules" => Self::from_scene(Scene::sample())?,
            "blank" => {
                let mut scene = Scene::sample();
                scene.assets = vec![Asset::new("Sprite", 8, false)];
                scene.objects.clear();
                scene.camera = [0; 3];
                scene.meta.title = "Untitled".into();
                Self::from_scene(scene)?
            }
            _ => anyhow::bail!("Unknown template"),
        };
        if kind == "rules" {
            s.scene.meta.title = "Rules".into();
            s.saved = s.scene.clone();
            s.last = s.scene.clone();
            s.source = Source::new("main.ts".into(), rules::starter(), false);
            s.source.active = true;
        } else if kind != "snake" {
            let text = if kind == "pier" {
                include_str!("../../examples/pier.ts")
            } else {
                "import { body, held, pressed, A, R1, text } from \"./vox\";\n\nexport function update(): void {\n  // Add your game here.\n}\n"
            };
            s.source = Source::new("main.ts".into(), text.into(), false);
        }
        if kind == "blank" {
            s.design = true;
            s.touch.slice = true;
        }
        Ok(s)
    }
    #[cfg(target_arch = "wasm32")]
    fn send_draft(&self, bytes: &[u8], manual: bool) {
        let n = self.scene.assets[self.asset].size as usize;
        let mut icon = vec![0u8; n * n * 4];
        for (&[x, _, z], rgb) in self.cache[self.asset].iter() {
            let start = (x as usize + n * z as usize) * 4;
            icon[start..start + 3].copy_from_slice(rgb);
            icon[start + 3] = 255;
        }
        crate::web::save_draft(bytes, &self.scene.meta.title, manual, &icon);
    }
    #[cfg(target_arch = "wasm32")]
    pub(super) fn save_project(&mut self) -> bool {
        match self.project_bytes() {
            Ok(data) => {
                self.send_draft(&data, true);
                self.recovery_pending = false;
                self.recovery_text.clone_from(&self.source.text);
                self.saved = self.scene.clone();
                self.source.saved = self.source.text.clone();
                self.status = "Downloaded editable project".into();
                true
            }
            Err(e) => {
                self.status = e.to_string();
                crate::web::warn(&self.status);
                false
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn autosave(&mut self, ctx: &Context) {
        if self.recovery_text != self.source.text {
            self.recovery_text.clone_from(&self.source.text);
            self.recovery_pending = true;
        }
        if !self.recovery_pending
            || ctx.input(|i| i.pointer.any_down())
            || self.recovery_time.elapsed().as_millis() < 900
        {
            return;
        }
        self.recovery_time = Instant::now();
        self.recovery_pending = false;
        match self.project_bytes() {
            Ok(bytes) => self.send_draft(&bytes, false),
            Err(e) => crate::web::warn(&e.to_string()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_recovers_broken_source_and_scene() {
        let mut s = Studio::from_scene(Scene::snake()).unwrap();
        s.source.text = "export function broken(".into();
        s.scene.objects.remove(2);
        let bytes = s.project_bytes().unwrap();
        let loaded = Studio::read_project(&bytes).unwrap();
        assert_eq!(loaded.scene, s.scene);
        assert_eq!(loaded.source.text, s.source.text);
        assert!(Studio::read_project(&bytes[..50]).is_err());
    }
}
