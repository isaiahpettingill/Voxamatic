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
                last_id: 0,
                palette: vec![],
                score: Default::default(),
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
                    Some("c" | "h" | "cpp" | "rs" | "ts" | "txt" | "wat")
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
    pub fn create(root: &Path, language: &str) -> Result<Self> {
        let source = match language {
            "as" | "assemblyscript" => "main.ts",
            "c" => "main.c",
            "rust" => "src/lib.rs",
            _ => anyhow::bail!("Choose assemblyscript, c or rust"),
        };
        fs::create_dir_all(root)?;
        ensure!(
            fs::read_dir(root)?.next().is_none(),
            "Choose an empty directory"
        );
        let mut p = Self {
            root: root.into(),
            models: "models".into(),
            wasm: "game.wasm".into(),
            source: Some(source.into()),
            meta: Metadata::default(),
        };
        let mut scene = if source == "main.ts" {
            Scene::snake()
        } else {
            Scene::sample()
        };
        scene.meta.title = root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        p.save(&scene)?;
        if source == "main.ts" {
            fs::write(root.join(source), include_str!("../examples/snake.ts"))?;
            fs::write(root.join("vox.ts"), include_str!("../sdk/vox.ts"))?;
            fs::write(
                root.join("game.wasm"),
                include_bytes!("../examples/starter.wasm"),
            )?;
            fs::write(root.join("Makefile"), "build:\n\tvoxamatic build .\n")?;
        } else if language == "rust" {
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

pub fn compile(source: &str, sdk: &str) -> Result<Vec<u8>> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let dir = std::env::current_exe()?.parent().unwrap().to_owned();
    let bundled = dir.join("compiler.mjs");
    let (exe, script) = if bundled.is_file() {
        (
            dir.join(if cfg!(windows) { "node.exe" } else { "node" }),
            bundled,
        )
    } else {
        (
            PathBuf::from("node"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("web/compiler.mjs"),
        )
    };
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child=cmd.arg(&script).current_dir(script.parent().unwrap()).env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|e|anyhow::anyhow!("Cannot start AssemblyScript compiler. For local builds install Node and run npm ci. {e}"))?;
    let input = serde_json::to_vec(&serde_json::json!({"source":source,"sdk":sdk}))?;
    let sent = child.stdin.take().unwrap().write_all(&input);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    sent?;
    Ok(output.stdout)
}
impl Project {
    pub fn source_text(&self) -> Result<String> {
        let src = self
            .source
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("No project source"))?;
        let path = self.root.join(src).canonicalize()?;
        ensure!(
            path.starts_with(self.root.canonicalize()?)
                && path.is_file()
                && path.metadata()?.len() <= 1 << 20,
            "Expected a project source file up to 1 MiB"
        );
        Ok(fs::read_to_string(path)?)
    }
    pub fn sdk(&self) -> Result<String> {
        let path = self.root.join("vox.ts");
        if !path.try_exists()? {
            return Ok(include_str!("../sdk/vox.ts").into());
        }
        ensure!(
            path.canonicalize()?.starts_with(self.root.canonicalize()?)
                && path.metadata()?.len() <= 1 << 20,
            "Invalid SDK path"
        );
        Ok(fs::read_to_string(path)?)
    }
    pub fn write_source(&self, old: &str, text: &str) -> Result<()> {
        ensure!(
            self.source_text()? == old,
            "Source changed on disk. Reload it before saving."
        );
        let path = self.root.join(self.source.as_ref().unwrap());
        self.replace(&path, text.as_bytes())
    }
    fn replace(&self, path: &Path, data: &[u8]) -> Result<()> {
        use std::io::Write;
        let parent = path.parent().unwrap().canonicalize()?;
        ensure!(
            parent.starts_with(self.root.canonicalize()?),
            "Output must be in the project"
        );
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(data)?;
        file.persist(path)?;
        Ok(())
    }
    pub fn write_module(&self, data: &[u8]) -> Result<()> {
        ensure!(
            self.source.as_ref() != Some(&self.wasm) && self.wasm != Path::new("manifest.json"),
            "Choose a separate WASM output"
        );
        self.replace(&self.root.join(&self.wasm), data)
    }
    pub fn build(&self) -> Result<()> {
        ensure!(
            self.source
                .as_deref()
                .and_then(Path::extension)
                .is_some_and(|e| e == "ts"),
            "Build C and Rust projects with make"
        );
        let bytes = compile(&self.source_text()?, &self.sdk()?)?;
        crate::script::Game::new(&self.scene()?, &bytes)?;
        self.write_module(&bytes)
    }
}
