//! A project references editable assets and an external build product.
//! Opening a project never runs a build script.
use crate::{
    cartridge::{preview, Cartridge, Metadata},
    model::Scene,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};
#[derive(Serialize, Deserialize)]
pub struct Project {
    #[serde(skip)]
    pub root: PathBuf,
    #[serde(flatten, default)]
    pub meta: Metadata,
    pub models: PathBuf,
    pub wasm: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
}
fn local(p: &Path) -> bool {
    !p.as_os_str().is_empty()
        && p.components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}
impl Project {
    pub fn load(root: &Path) -> Result<Self> {
        let mut p: Self = serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
        ensure!(
            local(&p.models) && local(&p.wasm) && p.source.as_deref().is_none_or(local),
            "Expected relative project paths"
        );
        p.root = root.to_owned();
        Ok(p)
    }
    pub fn scene_path(&self) -> PathBuf {
        self.root.join(&self.models).join("scene.json")
    }
    pub fn scene(&self) -> Result<Scene> {
        let mut s = if self.scene_path().try_exists()? {
            Scene::load(&self.scene_path())?
        } else {
            Scene {
                assets: vec![crate::model::Asset::new("Player", 8, false)],
                objects: vec![],
                camera: [0; 3],
                meta: Metadata::default(),
            }
        };
        s.meta = self.meta.clone();
        Ok(s)
    }
    pub fn save(&mut self, s: &Scene) -> Result<()> {
        fs::create_dir_all(self.root.join(&self.models))?;
        s.save(&self.scene_path())?;
        self.meta = s.meta.clone();
        let temp = self.root.join("manifest.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, self.root.join("manifest.json"))?;
        Ok(())
    }
    pub fn pack(&self, s: &Scene) -> Result<PathBuf> {
        let cover = self.root.join("cover.png");
        let png = if cover.try_exists()? {
            fs::read(cover)?
        } else {
            preview(s)?
        };
        let data = Cartridge::pack(s, &fs::read(self.root.join(&self.wasm))?, &png)?;
        let out = self.root.join("game.vxgame");
        let temp = out.with_added_extension("tmp");
        fs::write(&temp, data)?;
        fs::rename(temp, &out)?;
        Ok(out)
    }
    pub fn edit(&self) -> Result<()> {
        let path = self
            .root
            .join(
                self.source
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("Set source in manifest.json"))?,
            )
            .canonicalize()?;
        ensure!(
            path.starts_with(self.root.canonicalize()?)
                && matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("c" | "h" | "cpp" | "rs" | "txt" | "wat")
                ),
            "Expected source file in project"
        );
        if let Some(editor) = std::env::var_os("VOXAMATIC_EDITOR") {
            std::process::Command::new(editor).arg(path).spawn()?;
        } else {
            #[cfg(target_os = "macos")]
            std::process::Command::new("open")
                .arg("-t")
                .arg(path)
                .spawn()?;
            #[cfg(not(target_os = "macos"))]
            open::that_detached(path)?;
        }
        Ok(())
    }
    pub fn create(root: &Path, rust: bool) -> Result<Self> {
        fs::create_dir_all(root)?;
        ensure!(
            fs::read_dir(root)?.next().is_none(),
            "Choose an empty directory"
        );
        let mut p = Self {
            root: root.into(),
            models: "models".into(),
            wasm: "game.wasm".into(),
            source: Some(if rust { "src/lib.rs" } else { "main.c" }.into()),
            meta: Metadata::default(),
        };
        let mut scene = Scene::sample();
        scene.meta.title = root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        p.save(&scene)?;
        if rust {
            fs::create_dir_all(root.join("src"))?;
            fs::create_dir_all(root.join("sdk/src"))?;
            fs::write(
                root.join("sdk/src/lib.rs"),
                include_str!("../sdk/rust/src/lib.rs"),
            )?;
            fs::write(
                root.join("sdk/Cargo.toml"),
                include_str!("../sdk/rust/Cargo.toml"),
            )?;
            fs::write(
                root.join("src/lib.rs"),
                include_str!("../sdk/rust/examples/hop.rs"),
            )?;
            fs::write(
                root.join("Cargo.toml"),
                r#"[package]
name="game"
version="0.1.0"
edition="2021"
[workspace]
[lib]
crate-type=["cdylib"]
[dependencies]
voxamatic-sdk={path="sdk"}
"#,
            )?;
            fs::write(root.join("Makefile"),"build:\n\tcargo build --release --target wasm32-unknown-unknown\n\tcp target/wasm32-unknown-unknown/release/game.wasm game.wasm\n")?;
        } else {
            fs::create_dir_all(root.join("sdk"))?;
            fs::write(root.join("sdk/vox.h"), include_bytes!("../sdk/vox.h"))?;
            fs::write(root.join("main.c"), include_bytes!("../examples/pier.c"))?;
            fs::write(
                root.join("Makefile"),
                include_str!("../Makefile").replace("examples/pier.c", "main.c"),
            )?;
            fs::write(
                root.join("game.wasm"),
                include_bytes!("../examples/pier.wasm"),
            )?;
        }
        Ok(p)
    }
}
