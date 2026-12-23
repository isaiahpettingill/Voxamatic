use super::*;
use egui_code_editor::{CodeEditor, ColorTheme, Syntax};
use std::sync::mpsc::{self, Receiver};

const STARTER: &str = include_str!("../../examples/snake.ts");
pub(super) const SDK: &str = include_str!("../../sdk/vox.ts");
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Play,
    Build,
    Pack,
}
struct Build {
    source: String,
    action: Action,
    rx: Receiver<Result<Vec<u8>, String>>,
}
pub(super) struct Source {
    pub active: bool,
    pub text: String,
    pub saved: String,
    name: String,
    compiled: Option<String>,
    build: Option<Build>,
    error: String,
}
impl Source {
    pub fn starter() -> Self {
        Self::new("main.ts".into(), STARTER.into(), true)
    }
    pub fn empty() -> Self {
        Self::new(String::new(), String::new(), false)
    }
    pub fn new(name: String, text: String, compiled: bool) -> Self {
        Self {
            active: false,
            compiled: compiled.then(|| text.clone()),
            saved: text.clone(),
            text,
            name,
            build: None,
            error: String::new(),
        }
    }
    pub fn changed(&self) -> bool {
        self.text != self.saved
    }
    fn assembly(&self) -> bool {
        self.name.ends_with(".ts")
    }
    pub fn available(&self) -> bool {
        !self.name.is_empty()
    }
    fn syntax(&self) -> Syntax {
        if self.name.ends_with(".rs") {
            return Syntax::rust();
        }
        Syntax::new(if self.assembly() {
            "AssemblyScript"
        } else {
            "C"
        })
        .with_comment("//")
        .with_comment_multiline(["/*", "*/"])
        .with_keywords([
            "import", "from", "export", "const", "let", "function", "if", "return", "for", "while",
            "else", "true", "false", "class", "new", "this", "static", "inline", "extern", "break",
            "continue", "switch", "case", "enum", "struct", "declare",
        ])
        .with_types([
            "void", "bool", "i32", "u32", "f32", "f64", "string", "Body", "int", "float", "char",
            "unsigned",
        ])
        .with_special([
            "player", "held", "pressed", "text", "camera", "spawn", "body", "ticks", "input",
            "update", "init", "START", "SELECT", "A", "B", "X", "Y", "L1", "R1", "UP", "DOWN",
            "LEFT", "RIGHT",
        ])
    }
}
impl Studio {
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn import_source(&mut self, text: String) {
        self.stop();
        self.source = Source::new("main.ts".into(), text, false);
        self.tracker.stop();
        self.tracker.active = false;
        self.source.active = true;
        self.status = "Loaded main.ts".into();
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn refresh_source(&mut self) -> anyhow::Result<()> {
        if let Some(p) = &self.project {
            if self.source.available() {
                let disk = p.source_text()?;
                if disk != self.source.saved {
                    anyhow::ensure!(
                        !self.source.changed(),
                        "Source changed on disk. Save a copy or reload before building."
                    );
                    self.source.saved = disk.clone();
                    self.source.text = disk;
                }
            }
        }
        Ok(())
    }
    pub(super) fn request(&mut self, action: Action) {
        if let Err(err) = self.prepare(action) {
            self.build_error(err.to_string());
        }
    }
    fn prepare(&mut self, action: Action) -> anyhow::Result<()> {
        if self.source.build.is_some() {
            return Ok(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.refresh_source()?;
        let s = &mut self.source;
        if !s.assembly() {
            anyhow::ensure!(
                !s.changed(),
                "Save the source and build the project with make first."
            );
            return self.execute(action);
        }
        if action != Action::Build && s.compiled.as_ref() == Some(&s.text) {
            return self.execute(action);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let sdk = self
            .project
            .as_ref()
            .map(|p| p.sdk())
            .transpose()?
            .unwrap_or_else(|| SDK.into());
        let source = s.text.clone();
        let (tx, rx) = mpsc::channel();
        s.build = Some(Build {
            source: source.clone(),
            rx,
            action,
        });
        s.error.clear();
        self.status = "Compiling main.ts…".into();
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let _ = tx.send(crate::project::compile(&source, &sdk).map_err(|e| e.to_string()));
        });
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let result = crate::web::compile(&source, SDK)
                .await
                .map(|v| js_sys::Uint8Array::new(&v).to_vec())
                .map_err(|e| {
                    e.as_string()
                        .unwrap_or_else(|| "Compiler unavailable".into())
                });
            let _ = tx.send(result);
        });
        Ok(())
    }
    pub(super) fn poll_build(&mut self, ctx: &Context) {
        let Some(build) = &self.source.build else {
            return;
        };
        let result = match build.rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
                return;
            }
            Err(_) => Err("Compiler stopped".to_owned()),
        };
        let build = self.source.build.take().unwrap();
        if self.source.text != build.source {
            self.status = "Source changed. Build again.".into();
            return;
        }
        let result = result.map_err(anyhow::Error::msg).and_then(|bytes| {
            Game::new(&self.scene, &bytes)?;
            #[cfg(not(target_arch = "wasm32"))]
            if self.project.is_some() {
                self.refresh_source()?;
                if self.source.text != build.source {
                    anyhow::bail!("Source changed. Build again.");
                }
                self.project.as_ref().unwrap().write_module(&bytes)?;
            }
            self.embedded = Some(bytes);
            self.source.compiled = Some(build.source);
            self.source.error.clear();
            self.execute(build.action)
        });
        if let Err(e) = result {
            self.build_error(e.to_string());
        }
    }
    fn build_error(&mut self, error: String) {
        self.status = error
            .lines()
            .next()
            .unwrap_or("Build failed")
            .chars()
            .take(90)
            .collect();
        if self.source.available() {
            self.tracker.stop();
            self.tracker.active = false;
            self.source.active = true;
            self.source.error = error;
        }
    }
    fn execute(&mut self, action: Action) -> anyhow::Result<()> {
        match action {
            Action::Play => self.start()?,
            Action::Build => self.status = "Built game.wasm".into(),
            Action::Pack => {
                self.status = self.export()?;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.saved = self.scene.clone();
                }
            }
        }
        Ok(())
    }
    pub(super) fn code_panel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(&self.source.name);
            if self.source.changed() {
                ui.colored_label(GOLD, "Modified");
            }
            if self.source.assembly() {
                if ui.button("Build").clicked() {
                    self.request(Action::Build);
                }
                if ui.button("Export .vxgame").clicked() {
                    self.request(Action::Pack);
                }
                #[cfg(target_arch = "wasm32")]
                if ui.button("Download .ts").clicked() {
                    self.save_source();
                }
            } else {
                ui.label("Save, then run make in the project directory.");
            }
            #[cfg(not(target_arch = "wasm32"))]
            if self.project.is_some() {
                if ui.button("Reload").clicked() {
                    if self.source.changed() {
                        ui.memory_mut(|m| m.data.insert_temp(Id::new("discard_code"), true));
                    } else if let Err(e) = self.refresh_source() {
                        self.build_error(e.to_string());
                    }
                }
                if ui.memory(|m| {
                    m.data
                        .get_temp::<bool>(Id::new("discard_code"))
                        .unwrap_or(false)
                }) {
                    if ui.button("Discard edits").clicked() {
                        if let Ok(text) = self.project.as_ref().unwrap().source_text() {
                            self.source.text = text.clone();
                            self.source.saved = text;
                        }
                        ui.memory_mut(|m| m.data.remove::<bool>(Id::new("discard_code")));
                    }
                    if ui.button("Cancel").clicked() {
                        ui.memory_mut(|m| m.data.remove::<bool>(Id::new("discard_code")));
                    }
                }
            }
            if self.source.build.is_some() {
                ui.spinner();
            }
        });
        if !self.source.error.is_empty() {
            ScrollArea::vertical()
                .id_salt("errors")
                .max_height(130.)
                .show(ui, |ui| {
                    ui.label(RichText::new(&self.source.error).monospace().color(PINK));
                });
        }
        let width = ui.available_width();
        let rows = (ui.available_height() / 18.).ceil() as usize;
        CodeEditor::default()
            .id_source("source")
            .with_syntax(self.source.syntax())
            .with_rows(rows)
            .with_theme(ColorTheme::AYU_MIRAGE)
            .with_fontsize(15.)
            .with_numlines(true)
            .desired_width((width - 62.).max(100.))
            .show(ui, &mut self.source.text);
    }
    #[cfg(target_arch = "wasm32")]
    pub(super) fn save_source(&mut self) {
        crate::web::download_source(&self.source.text);
        self.status = "Downloaded main.ts".into();
    }
    pub(super) fn guide(&self, ui: &mut Ui) {
        ui.heading(if self.source.assembly() {
            "AssemblyScript"
        } else {
            "Project"
        });
        if self.source.assembly() {
            for (title, rows) in [
                (
                    "PLAYER",
                    &[
                        ("player.move(24)", "Move with WASD"),
                        ("player.face(1)", "Face south (0 = east)"),
                        ("player.turn()", "Turn 90 degrees on Y"),
                        ("player.flip(0)", "Mirror on X"),
                        ("player.play(0)", "Loop animation 0"),
                        ("player.jump()", "Jump on contact"),
                        ("player.follow()", "Follow with the camera"),
                        ("player.smash()", "Hit a nearby breakable"),
                        ("player.drop(1)", "Drop a copy of asset 1"),
                    ][..],
                ),
                (
                    "INPUT",
                    &[
                        ("pressed(A)", "K pressed this tick"),
                        ("held(L1)", "Left Shift held"),
                        ("pressed(R1)", "Space pressed"),
                    ][..],
                ),
                (
                    "WORLD",
                    &[
                        ("body(2)", "Get placement 2"),
                        ("spawn(1, 0, 12, 0)", "Create a dynamic body"),
                        ("text(\"Hello\")", "Draw a label"),
                        ("voxel(0, 8, 0, 0xff8844)", "Draw one voxel for a tick"),
                        ("player.shoot(90, 0, 0)", "Shoot along X"),
                        ("trajectory(shot, 80, 120)", "Gravity and lifetime in ticks"),
                        ("debrisLifetime(300)", "Clear debris after 5 seconds"),
                        ("hit(shot)", "Body struck this tick"),
                        ("ticks()", "Elapsed simulation ticks"),
                    ][..],
                ),
                (
                    "SOUND • 4 CHIPS",
                    &[
                        ("music(0)", "Loop tracker song 0"),
                        ("sfx(0, 60)", "Play instrument 0 at C4"),
                        ("tone(440, 12)", "Play A for 12 ticks"),
                        ("voice(2, 3)", "Noise on chip 2"),
                        ("sound(0, 0, -2, 3, 4)", "Fade and sweep pulse 0"),
                        ("waveSample(1, 4, 15)", "Set sample 4 on chip 1"),
                    ][..],
                ),
            ] {
                section(ui, title);
                for &(snippet, note) in rows {
                    if ui
                        .button(RichText::new(snippet).monospace().color(TEAL))
                        .on_hover_text("Copy example")
                        .clicked()
                    {
                        ui.ctx().copy_text(snippet.into());
                    }
                    ui.colored_label(SOFT, note);
                }
            }
        }
        section(ui, "ASSET INDEX");
        for (i, a) in self.scene.assets.iter().enumerate() {
            ui.monospace(format!("{i}   {}", a.name));
        }
    }
}
