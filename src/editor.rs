use crate::cartridge::Cartridge;
use crate::model::Scene;
use crate::{
    display::{Frame, View, H, W},
    model::*,
    physics::HZ,
    script::Game,
};
use egui::*;
use std::{path::PathBuf, sync::Arc};
use web_time::Instant;

mod code;
mod draft;
mod drawing;
mod exchange;
mod music;
mod player;
mod rules;
use code::{Action, Source};
use player::Player;
mod sculpt;
use sculpt::Brush;
mod skin;
mod tools;
mod touch;
mod world;
use skin::*;
use touch::{Navigation, Sheet};
const TEAL: Color32 = Color32::from_rgb(97, 224, 194);
fn transform_controls(ui: &mut Ui, t: &mut Transform) {
    for (label, turn) in [("Turn", true), ("Flip", false)] {
        ui.horizontal(|ui| {
            ui.label(label);
            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                let tip = if turn {
                    "Turn 90 degrees. Hold Shift to reverse."
                } else {
                    "Mirror along this axis"
                };
                if ui.button(name).on_hover_text(tip).clicked() {
                    *t = if turn {
                        t.turn(
                            axis,
                            if ui.input(|i| i.modifiers.shift) {
                                -1
                            } else {
                                1
                            },
                        )
                    } else {
                        t.flip(axis)
                    };
                }
            }
        });
    }
    if !t.identity() {
        ui.horizontal_wrapped(|ui| {
            let axes = t.axes().map(|a| match a {
                1 => "X",
                2 => "Y",
                3 => "Z",
                -1 => "-X",
                -2 => "-Y",
                _ => "-Z",
            });
            ui.monospace(axes.join(" "));
            if ui.small_button("Reset").clicked() {
                *t = Transform::default();
            }
        });
    }
}

fn coords(ui: &mut Ui, p: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        for (axis, v) in ["X ", "Y ", "Z "].into_iter().zip(p) {
            ui.add(DragValue::new(v).prefix(axis));
        }
    });
}
fn material(ui: &mut Ui, j: &mut Join) {
    let width = (ui.available_width() - 8.) * 0.5;
    for row in [[Join::Solid, Join::Chunk], [Join::Slice, Join::Voxel]] {
        ui.horizontal(|ui| {
            for k in row {
                let active = k == *j;
                let label = RichText::new(format!("{k:?}")).color(if active { TEAL } else { TEXT });
                if ui
                    .add_sized([width, 26.], Button::new(label).selected(active))
                    .clicked()
                {
                    *j = k;
                }
            }
        });
    }
}
pub struct Studio {
    #[cfg(not(target_arch = "wasm32"))]
    pub updater: crate::update::Updater,
    layers: Option<(Arc<Cells>, usize, TextureHandle)>,
    source: Source,
    styled: bool,
    recovery_pending: bool,
    #[cfg(target_arch = "wasm32")]
    recovery_time: Instant,
    #[cfg(target_arch = "wasm32")]
    recovery_text: String,
    touch: touch::Touch,
    grid: bool,
    brush: Brush,
    drawing: drawing::Drawing,
    layout: world::LayoutTools,
    depth: i32,
    alignment: i32,
    pull: Option<sculpt::Pull>,
    show_slice: bool,
    full_model: bool,
    thumbs: Vec<Option<(Arc<Cells>, TextureHandle)>>,
    drag: Option<(usize, Point, Pos2)>,
    scene: Scene,
    path: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    project: Option<crate::project::Project>,
    embedded: Option<Vec<u8>>,
    cover: Option<Vec<u8>>,
    cache: Vec<Arc<Cells>>,
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    last: Scene,
    saved: Scene,
    pub close_prompt: bool,
    pub quit: bool,
    editing: bool,
    asset: usize,
    selected: Option<usize>,
    design: bool,
    stamp: bool,
    stamp_transform: Transform,
    variants: std::collections::HashMap<(usize, Transform), Arc<Cells>>,
    dynamic: bool,
    size: i32,
    tile: bool,
    layer: i32,
    axis: usize,
    color: Color,
    child: usize,
    offset: Point,
    snap: i32,
    plane: i32,
    world_view: View,
    model_view: View,
    gpu: crate::gpu::Cache,
    preview_clip: Option<usize>,
    play_origin: Point,
    play_view: View,
    script_view: Option<[f32; 3]>,
    follow_speed: f32,
    audio: Option<crate::audio::Output>,
    muted: bool,
    tracker: music::Tracker,
    game: Option<Player>,
    pub keys: i32,
    pub edges: i32,
    clock: Instant,

    pub status: String,
}
impl Studio {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn project(p: crate::project::Project) -> anyhow::Result<Self> {
        let mut s = Self::from_scene(p.scene()?)?;
        s.path = p.scene_path();
        s.source = if let Some(src) = &p.source {
            match p.source_text() {
                Ok(text) => {
                    let built = text == include_str!("../examples/snake.ts")
                        && std::fs::read(p.root.join(&p.wasm))
                            .is_ok_and(|bytes| bytes == include_bytes!("../examples/starter.wasm"))
                        && p.sdk().is_ok_and(|sdk| sdk == code::SDK);
                    Source::new(src.to_string_lossy().into_owned(), text, built)
                }
                Err(e) => {
                    s.status = e.to_string();
                    Source::empty()
                }
            }
        } else {
            Source::empty()
        };
        s.project = Some(p);
        Ok(s)
    }
    pub fn cartridge(cart: Cartridge) -> anyhow::Result<Self> {
        let mut s = Self::from_scene(cart.scene)?;
        s.source = Source::empty();
        s.embedded = Some(cart.wasm);
        s.cover = Some(cart.cover);
        s.start()?;
        Ok(s)
    }
    pub fn from_scene(mut scene: Scene) -> anyhow::Result<Self> {
        scene.assign_ids()?;
        let cache = scene.compile()?;
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            updater: Default::default(),
            layers: None,
            source: Source::starter(),
            styled: false,
            recovery_pending: false,
            #[cfg(target_arch = "wasm32")]
            recovery_time: Instant::now(),
            #[cfg(target_arch = "wasm32")]
            recovery_text: include_str!("../examples/snake.ts").into(),
            touch: Default::default(),
            grid: true,
            brush: Brush::Paint,
            drawing: Default::default(),
            layout: world::LayoutTools {
                repeat: [1, 1],
                ..Default::default()
            },
            depth: 1,
            alignment: 1,
            pull: None,
            show_slice: true,
            full_model: false,
            thumbs: vec![],
            drag: None,
            world_view: View {
                zoom: 3.95,
                center: scene.camera.map(|v| v as f32),
                ..Default::default()
            },
            model_view: View::default(),
            last: scene.clone(),
            saved: scene.clone(),
            close_prompt: false,
            quit: false,
            selected: (!scene.objects.is_empty()).then_some(0),
            scene,
            path: "game.vxgame".into(),
            #[cfg(not(target_arch = "wasm32"))]
            project: None,
            embedded: None,
            cover: None,
            cache,
            undo: vec![],
            redo: vec![],
            editing: false,
            asset: 0,

            design: false,
            stamp: false,
            stamp_transform: Default::default(),
            variants: Default::default(),
            dynamic: false,
            size: 8,
            tile: false,
            layer: 3,
            axis: 1,
            color: PALETTE[6],
            child: 0,
            offset: [0; 3],
            snap: 8,
            plane: 0,
            gpu: Default::default(),
            preview_clip: None,
            play_origin: [0; 3],
            play_view: View::default(),
            script_view: None,
            follow_speed: 9.,
            audio: None,
            muted: false,
            tracker: music::Tracker::new(),
            game: None,
            keys: 0,
            edges: 0,
            clock: Instant::now(),

            status: "Ready".into(),
        })
    }
    pub fn dirty(&self) -> bool {
        self.scene != self.saved || self.source.changed()
    }
    pub fn set_export_path(&mut self, path: PathBuf) {
        self.path = path
    }
    pub fn request_close(&mut self) {
        if !self.dirty() {
            self.quit = true;
        } else {
            self.close_prompt = true;
            self.stop();
        }
    }
    fn save(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return self.save_project();
        #[cfg(not(target_arch = "wasm32"))]
        if self.path.extension().is_some_and(|e| e == "vxproject") {
            return self.save_portable();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &mut self.project {
            if self.source.changed() {
                if let Err(e) = p.write_source(&self.source.saved, &self.source.text) {
                    self.status = e.to_string();
                    return false;
                }
                self.source.saved = self.source.text.clone();
            }
            match p.save(&self.scene) {
                Ok(()) => {
                    self.saved = self.scene.clone();
                    self.status = format!("Saved {}", self.path.display());
                    return true;
                }
                Err(e) => {
                    self.status = e.to_string();
                    return false;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        match self.export() {
            Ok(msg) => {
                self.status = msg;
                self.saved = self.scene.clone();
                true
            }
            Err(e) => {
                self.status = e.to_string();
                false
            }
        }
    }
    fn bytes(&self) -> anyhow::Result<Vec<u8>> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.project {
            let path = p.root.join(&p.wasm);
            return std::fs::read(&path)
                .map_err(|e| anyhow::anyhow!("Build {} first ({e})", path.display()));
        }
        Ok(self
            .embedded
            .clone()
            .unwrap_or_else(|| include_bytes!("../examples/starter.wasm").to_vec()))
    }
    fn export(&self) -> anyhow::Result<String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.project {
            return Ok(format!("Packed {}", p.pack(&self.scene)?.display()));
        }
        let cover = match &self.cover {
            Some(c) => c.clone(),
            None => crate::cartridge::preview(&self.scene)?,
        };
        let bytes = Cartridge::pack(&self.scene, &self.bytes()?, &cover)?;
        #[cfg(target_arch = "wasm32")]
        crate::web::download(&bytes);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let target = self.path.with_extension("vxgame");
            let mut file = std::fs::File::create_new(&target)?;
            std::io::Write::write_all(&mut file, &bytes)?;
        }
        Ok(format!(
            "Exported {}",
            self.path.with_extension("vxgame").display()
        ))
    }
    pub fn tick(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.image.tick)
    }
    pub fn playing(&self) -> bool {
        self.game.is_some()
    }
    pub fn stop(&mut self) {
        self.tracker.stop();
        self.audio = None;
        if self.game.take().is_some() {
            self.status = "Returned to authored scene".into();
        }
    }
    fn start(&mut self) -> anyhow::Result<()> {
        let bytes = self.bytes()?;
        self.tracker.stop();
        let game = Player::new(Game::new(&self.scene, &bytes)?)?;
        if !self.muted {
            self.audio = game.audio();
        }
        self.game = Some(game);
        self.edges = 0;

        self.script_view = None;
        self.play_origin = self.scene.camera;
        self.play_view = View {
            center: [0.; 3],
            zoom: 4.6,
            ..Default::default()
        };
        self.clock = Instant::now();
        self.status = "Running   /   Esc to stop".into();
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send_input(&mut self) {
        if let Some(player) = &mut self.game {
            player.submit(self.keys, std::mem::take(&mut self.edges), 0.);
        }
    }
    fn advance(&mut self) -> anyhow::Result<()> {
        let Some(g) = &mut self.game else {
            return Ok(());
        };
        if let Some([yaw, pitch, zoom]) = g.image.view.filter(|v| Some(*v) != self.script_view) {
            self.script_view = g.image.view;
            self.play_view.yaw = yaw;
            self.play_view.pitch = pitch;
            self.play_view.zoom = zoom;
        }
        let now = Instant::now();
        let ticks = (now - self.clock).as_secs_f64().min(0.15) * HZ as f64;
        self.clock = now;
        g.advance(self.keys, std::mem::take(&mut self.edges), ticks)?;
        Ok(())
    }
    fn history(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(s) = from.pop() {
            to.push(std::mem::replace(&mut self.scene, s));
            self.tracker.stop();
            self.drawing.reset();
            self.layout.selected.clear();
            self.recovery_pending = true;
            self.last = self.scene.clone();
            self.variants.clear();
            self.cache = self.scene.compile().unwrap();
            self.selected = None;
            self.pull = None;
            self.asset = self.asset.min(self.cache.len() - 1);
            self.drawing.reset();
            self.preview_clip = None;
            self.editing = false;
        }
    }
    fn commit(&mut self, down: bool) {
        if self.scene != self.last {
            // Placement drags and metadata edits leave the compiled meshes intact.
            let changed = self.scene.assets != self.last.assets;
            let result = self
                .scene
                .assign_ids()
                .and_then(|_| changed.then(|| self.scene.compile()).transpose());
            match result {
                Ok(cache) => {
                    if let Some(mut cache) = cache {
                        for (new, old) in cache.iter_mut().zip(&self.cache) {
                            if new == old {
                                *new = old.clone();
                            }
                        }
                        self.variants.clear();
                        self.cache = cache;
                    }
                    if !self.editing {
                        if self.undo.len() >= 48 {
                            self.undo.remove(0);
                        }
                        self.undo.push(self.last.clone());
                    }
                    self.editing = down;
                    self.redo.clear();
                    if changed {
                        self.recovery_pending = true;
                        self.last = self.scene.clone();
                    } else {
                        self.last.last_id = self.scene.last_id;
                        self.last.objects.clone_from(&self.scene.objects);
                        self.last.camera = self.scene.camera;
                        self.last.score.clone_from(&self.scene.score);
                        self.last.meta.clone_from(&self.scene.meta);
                        self.last.palette.clone_from(&self.scene.palette);
                    }
                    self.recovery_pending = true;
                    self.status = "Edited".into();
                }
                Err(err) => {
                    self.scene = self.last.clone();
                    self.layout.selected.clear();
                    self.variants.clear();
                    self.cache = self.scene.compile().unwrap();
                    self.selected = None;
                    self.asset = self.asset.min(self.cache.len() - 1);
                    self.drawing.reset();
                    self.preview_clip = None;
                    self.status = err.to_string();
                }
            }
        }
        if !down {
            self.editing = false;
        }
    }
    fn play_controls(&mut self, ui: &mut Ui) {
        if ui
            .button(if self.audio.is_some() {
                "Mute"
            } else {
                "Sound on"
            })
            .clicked()
        {
            self.muted = self.audio.is_some();
            self.audio = if self.muted {
                None
            } else {
                self.game.as_ref().and_then(Player::audio)
            };
        }
        if let Some(game) = &self.game {
            ui.menu_button("Debug", |ui| {
                let s = &game.image;
                let dt = ui.input(|i| i.stable_dt);
                ui.label(format!("Tick {}   {:.1} ms/frame", s.tick, dt * 1000.));
                ui.label(format!(
                    "{} bodies · {} visible · {} effects",
                    s.bodies,
                    s.models.len(),
                    s.effects.len()
                ));
                ui.label(format!("Queues {:?}", s.queues));
                ScrollArea::vertical().max_height(160.).show(ui, |ui| {
                    section(ui, "WATCH");
                    for (i, chunk) in s.watches.chunks(4).enumerate() {
                        ui.monospace(format!("{:02}  {:?}", 4 * i, chunk));
                    }
                    section(ui, "LOG · TICK / TAG / VALUE");
                    for row in s.trace.iter().rev() {
                        ui.monospace(format!("{row:?}"));
                    }
                });
            });
        }
        ui.menu_button("Camera", |ui| {
            ui.add(Slider::new(&mut self.follow_speed, 2.0..=22.).text("Follow speed"));
            ui.add(Slider::new(&mut self.play_view.zoom, 1.0..=12.).text("Zoom"));
            if ui.button("Reset camera").clicked() {
                self.script_view = None;
                self.play_view = View {
                    center: self.play_view.center,
                    zoom: 4.6,
                    ..Default::default()
                };
            }
        });
    }
    fn project_controls(&mut self, ui: &mut Ui) {
        ui.set_width(230.);
        #[cfg(target_arch = "wasm32")]
        {
            if ui.button("Projects and recovery").clicked() {
                crate::web::dashboard();
                ui.close_menu();
            }
            if ui.button("Export .vxgame").clicked() {
                self.request(Action::Pack);
                ui.close_menu();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.path.extension().is_some_and(|e| e == "vxproject")
            && ui.button("Export .vxgame").clicked()
        {
            self.request(Action::Pack);
        }
        section(ui, "CARTRIDGE");
        for (name, value) in [
            ("Title", &mut self.scene.meta.title),
            ("Author", &mut self.scene.meta.author),
            ("License", &mut self.scene.meta.license),
        ] {
            ui.label(name);
            ui.text_edit_singleline(value);
        }
        ui.separator();
        #[cfg(target_arch = "wasm32")]
        ui.hyperlink_to(
            "Source and SDKs",
            "https://github.com/isaiahpettingill/Voxamatic",
        );
        if ui
            .button(RichText::new("Clear placements").color(PINK))
            .clicked()
        {
            self.scene.objects.clear();
            self.layout.selected.clear();
            self.selected = None;
            self.design = false;
            self.scene.camera = [0; 3];
            self.world_view = View {
                center: [0.; 3],
                ..Default::default()
            };
            self.stamp = true;
            ui.close_menu();
        }
    }
    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            logo(ui);
            ui.separator();
            if self.playing() {
                ui.strong(&self.scene.meta.title);
                ui.label(&self.scene.meta.author);
                ui.label(&self.scene.meta.license);
                self.play_controls(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, "Stop   Esc", PINK).clicked() {
                        self.stop()
                    }
                });
                return;
            }
            if tab(
                ui,
                !self.design && !self.source.active && !self.tracker.active,
                "World",
            )
            .clicked()
            {
                self.design = false;
                self.tracker.active = false;
                self.tracker.stop();
                self.source.active = false;
            }
            if tab(
                ui,
                self.design && !self.source.active && !self.tracker.active,
                "Voxels",
            )
            .clicked()
            {
                self.design = true;
                self.tracker.active = false;
                self.tracker.stop();
                self.source.active = false;
            }
            if self.source.available() && tab(ui, self.source.active, "Code").clicked() {
                self.tracker.active = false;
                self.tracker.stop();
                self.source.active = true;
                #[cfg(not(target_arch = "wasm32"))]
                if let Err(e) = self.refresh_source() {
                    self.status = e.to_string();
                }
            }
            ui.separator();
            if tab(ui, self.tracker.active, "Music").clicked() {
                self.tracker.active = true;
                self.source.active = false;
            }
            ui.menu_button("Project", |ui| {
                self.project_controls(ui);
            });
            #[cfg(not(target_arch = "wasm32"))]
            {
                let blocked = self.dirty();
                self.quit |= self.updater.ui(ui, blocked);
            }
            #[cfg(target_arch = "wasm32")]
            if ui.button("Open").clicked() {
                crate::web::open();
            }
            if ui.button("Save").clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S))
            {
                self.save();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(p) = &self.project {
                if ui.button("External editor").clicked() {
                    self.status = match p.edit() {
                        Ok(()) => "Opened source".into(),
                        Err(e) => e.to_string(),
                    };
                }
                if ui.button("Pack .vxgame").clicked() {
                    self.request(Action::Pack);
                }
            }
            ui.separator();
            if !self.source.active {
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                    .clicked()
                    || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
                {
                    self.history(true);
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                    .clicked()
                    || ui
                        .input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
                {
                    self.history(false);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "▶   Play   F8", TEAL).clicked() {
                    self.request(Action::Play);
                }
                ui.add(
                    Label::new(RichText::new(&self.scene.meta.title).color(GOLD).strong())
                        .truncate(),
                );
            });
        });
    }
    fn library(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Assets");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("+ New", |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.tile, false, "Sprite");
                        ui.selectable_value(&mut self.tile, true, "Tile");
                    });
                    ui.horizontal(|ui| {
                        for n in SIZES {
                            ui.selectable_value(&mut self.size, n, format!("{n}³"));
                        }
                    });
                    if action(ui, "Create", TEAL).clicked() {
                        self.asset = self.scene.assets.len();
                        self.scene.assets.push(Asset::new(
                            &format!("Model {}", self.asset),
                            self.size,
                            self.tile,
                        ));
                        self.cache.push(Arc::default());
                        self.design = true;
                        self.layer = 0;
                        self.selected = None;
                        self.snap = self.size;
                        if self.touch.enabled {
                            self.touch.sheet = Sheet::Canvas;
                            self.touch.slice = true;
                            self.touch.nav = Navigation::Edit;
                            self.brush = Brush::Paint;
                        }
                        ui.close_menu();
                    }
                });
            });
        });
        let w = ((ui.available_width() - 8.) / 2.).floor();
        self.thumbs.resize_with(self.cache.len(), || None);
        ScrollArea::vertical()
            .id_salt("assets")
            .max_height((ui.available_height() * 0.56).max(224.))
            .show(ui, |ui| {
                for row in (0..self.cache.len()).step_by(2) {
                    ui.horizontal(|ui| {
                        for i in row..(row + 2).min(self.cache.len()) {
                            let a = &self.scene.assets[i];
                            let cells = &self.cache[i];
                            let slot = &mut self.thumbs[i];
                            if slot
                                .as_ref()
                                .is_some_and(|(old, _)| !Arc::ptr_eq(old, cells))
                            {
                                *slot = None;
                            }
                            let (r, res) = ui.allocate_exact_size(
                                vec2(w, 109.),
                                if self.touch.enabled {
                                    Sense::click()
                                } else {
                                    Sense::click_and_drag()
                                },
                            );
                            if !ui.is_rect_visible(r) {
                                continue;
                            }
                            let (_, texture) = slot
                                .get_or_insert_with(|| (cells.clone(), thumbnail(ui.ctx(), cells)));

                            let active = i == self.asset;
                            let edge = if active {
                                TEAL
                            } else if res.hovered() {
                                GOLD
                            } else {
                                LINE
                            };
                            let p = ui.painter().with_clip_rect(r);
                            p.rect_filled(r, 4., if active { TILE } else { BASE });
                            p.image(
                                texture.id(),
                                Rect::from_center_size(
                                    r.center_top() + vec2(0., 36.),
                                    Vec2::splat(80.),
                                ),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                            p.text(
                                r.center_bottom() - vec2(0., 29.),
                                Align2::CENTER_CENTER,
                                &a.name,
                                FontId::proportional(14.),
                                if active { TEAL } else { TEXT },
                            );
                            p.text(
                                r.center_bottom() - vec2(0., 12.),
                                Align2::CENTER_CENTER,
                                format!("{}  {}³", if a.tile { "Tile" } else { "Sprite" }, a.size),
                                FontId::monospace(11.),
                                SOFT,
                            );
                            p.rect_stroke(
                                r,
                                4.,
                                (if active { 2. } else { 1. }, edge),
                                StrokeKind::Inside,
                            );
                            let grip = if self.touch.enabled && !self.design {
                                let rect = Rect::from_min_size(r.min, Vec2::splat(42.));
                                p.text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Drag",
                                    FontId::proportional(13.),
                                    TEAL,
                                );
                                ui.interact(rect, res.id.with("drag"), Sense::drag())
                                    .drag_started()
                            } else {
                                false
                            };
                            if (grip || res.drag_started()) && !self.design {
                                self.layout.dragging = true;
                            }
                            if grip || res.clicked() || (res.drag_started() && !self.design) {
                                self.layout.selected.clear();
                                self.asset = i;
                                self.stamp_transform = Default::default();
                                self.offset = [0; 3];
                                self.selected = None;
                                self.snap = a.size;
                                self.touch.sheet = Sheet::Canvas;
                                self.touch.nav = Navigation::Edit;
                                self.stamp = true;
                                if res.double_clicked() {
                                    self.design = true;
                                }
                            }
                            res.on_hover_text(format!("{}  ·  Double-click to edit", a.name));
                        }
                    });
                }
            });
        if self.design {
            section(ui, "PALETTE");
            self.custom_palette(ui);
            swatches(ui, &mut self.color);
        } else {
            section(ui, "PLACEMENT");
            if self.stamp {
                transform_controls(ui, &mut self.stamp_transform);
            }
            ui.checkbox(&mut self.dynamic, "Dynamic body");
            if self.touch.enabled {
                ui.checkbox(&mut self.touch.surface, "Stack on surface");
            } else {
                ui.label(
                RichText::new("Click to stamp. Hold Shift to use the surface height. Double-click an asset to edit it.")
                    .color(SOFT),
            );
            }
            section(ui, "DISPLAY CENTER");
            coords(ui, &mut self.scene.camera);
            ui.horizontal(|ui| {
                if ui.button("Go to").clicked() {
                    self.world_view.center = self.scene.camera.map(|v| v as f32);
                }
                if ui.button("Use view").clicked() {
                    self.scene.camera = self.world_view.center.map(|v| v.round() as i32);
                }
            });
        }
    }
    fn inspector(&mut self, ui: &mut Ui) {
        if self.design {
            ui.heading("Model");
            ui.collapsing("Import and export", |ui| self.exchange(ui));
            ui.collapsing("Drawing and selection", |ui| self.draw_menu(ui));
            ui.collapsing("Resize or crop", |ui| {
                coords(ui, &mut self.drawing.origin);
                ui.label("New cube starts at these coordinates. Outside paint is cropped.");
                ui.horizontal_wrapped(|ui| {
                    for n in SIZES {
                        if ui.button(format!("{n}³")).clicked() {
                            let a = &mut self.scene.assets[self.asset];
                            let offset = self.drawing.origin;
                            a.paint.retain_mut(|(p, _)| {
                                *p = std::array::from_fn(|i| p[i].saturating_sub(offset[i]));
                                inside(*p, n)
                            });
                            for part in &mut a.parts {
                                part.at =
                                    std::array::from_fn(|i| part.at[i].saturating_sub(offset[i]));
                            }
                            a.size = n;
                            self.drawing.reset();
                        }
                    }
                });
            });
            let a = &mut self.scene.assets[self.asset];
            ui.text_edit_singleline(&mut a.name);
            section(ui, "DEFAULT JOIN");
            material(ui, &mut a.join);
            section(ui, "ANIMATION • TICKS AT 60 HZ");
            let size = a.size;
            let choices: Vec<_> = self
                .scene
                .assets
                .iter()
                .enumerate()
                .filter(|(_, a)| a.size == size)
                .map(|(i, a)| (i, a.name.clone()))
                .collect();
            let frames = &mut self.scene.assets[self.asset].frames;
            let mut action = None;
            for (i, (id, ticks)) in frames.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt(("frame", i))
                        .width(82.)
                        .selected_text(&choices.iter().find(|c| c.0 == *id).unwrap().1)
                        .show_ui(ui, |ui| {
                            for (index, name) in &choices {
                                ui.selectable_value(id, *index, name);
                            }
                        });
                    ui.add(DragValue::new(ticks).range(1..=u32::MAX));
                    if i > 0 && ui.small_button("↑").clicked() {
                        action = Some((i, true));
                    }
                    if ui.small_button("×").clicked() {
                        action = Some((i, false));
                    }
                });
            }
            if let Some((i, up)) = action {
                if up {
                    frames.swap(i - 1, i)
                } else {
                    frames.remove(i);
                }
            }
            ui.horizontal(|ui| {
                if ui.button("+ Frame").clicked() {
                    frames.push((self.asset, 6));
                }
                if !frames.is_empty() {
                    let playing = self.preview_clip == Some(self.asset);
                    if ui
                        .button(if playing { "Stop" } else { "Preview" })
                        .clicked()
                    {
                        self.preview_clip = (!playing).then_some(self.asset);
                    }
                }
            });
            if frames.is_empty() {
                self.preview_clip = None
            }
            section(ui, "LINKED PARTS");
            let n = self.scene.assets[self.asset].size;
            let options: Vec<_> = self.scene.assets[..self.asset]
                .iter()
                .enumerate()
                .filter(|(_, a)| a.size <= n)
                .map(|(i, a)| (i, a.name.clone()))
                .collect();
            if !options.is_empty() {
                if !options.iter().any(|x| x.0 == self.child) {
                    self.child = options[0].0;
                }
                ComboBox::from_id_salt("child")
                    .selected_text(&self.scene.assets[self.child].name)
                    .show_ui(ui, |ui| {
                        for (id, name) in options {
                            ui.selectable_value(&mut self.child, id, name);
                        }
                    });
                coords(ui, &mut self.offset);
                if ui.button("+ Link at offset").clicked() {
                    self.scene.assets[self.asset].parts.push(Part {
                        transform: Default::default(),
                        asset: self.child,
                        at: self.offset,
                    });
                }
            } else {
                ui.label("Create a later asset of equal or larger size to link this model.");
            }
            ui.separator();
            let mut remove = None;
            for (i, p) in self.scene.assets[self.asset].parts.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Asset {}", p.asset));
                    if ui.small_button("Unlink").clicked() {
                        remove = Some(i);
                    }
                });
                coords(ui, &mut p.at);
                transform_controls(ui, &mut p.transform);
            }
            if let Some(i) = remove {
                self.scene.assets[self.asset].parts.remove(i);
            }
            ui.label("Paint covers linked parts. Erase reveals the source.");
        } else {
            ui.heading("Inspector");
            if let Some(i) = self.selected {
                self.batch_controls(ui, i);
                let locked = self.scene.objects[i].info.locked;
                ui.add_enabled_ui(!locked, |ui| {
                    let o = &mut self.scene.objects[i];
                    ui.colored_label(
                        GOLD,
                        format!("{}   #{}", self.scene.assets[o.asset].name, o.info.id),
                    );
                    section(ui, "POSITION");
                    coords(ui, &mut o.at);
                    ui.horizontal(|ui| {
                        if ui.button("Focus").clicked() {
                            self.world_view.center = o
                                .at
                                .map(|v| v as f32 + self.scene.assets[o.asset].size as f32 / 2.);
                        }
                        if ui.button("Edit voxels").clicked() {
                            self.asset = o.asset;
                            self.touch.sheet = Sheet::Canvas;
                            self.touch.nav = Navigation::Edit;
                            self.design = true;
                        }
                    });
                    section(ui, "TRANSFORM");
                    transform_controls(ui, &mut o.transform);
                    section(ui, "PHYSICS");
                    ui.checkbox(&mut o.dynamic, "Dynamic body");
                    material(ui, &mut o.join);
                    ui.horizontal(|ui| {
                        if ui.button("Duplicate").clicked() {
                            let mut copy = self.scene.objects[i].clone();
                            copy.info.id = 0;
                            copy.info.name.clear();
                            copy.at[0] = copy.at[0].saturating_add(self.snap);
                            self.selected = Some(self.scene.objects.len());
                            self.scene.objects.push(copy);
                            self.stamp = false;
                        }
                        if ui.button(RichText::new("Remove").color(PINK)).clicked() {
                            self.layout.selected.clear();
                            self.scene.objects.remove(i);
                            self.selected = None;
                        }
                    });
                });
            } else {
                ui.label(if self.stamp {
                    "Click the grid to place the preview."
                } else {
                    "Select an object in the view or scene list."
                });
            }
            section(ui, &format!("SCENE   /   {}", self.scene.objects.len()));
            ui.add(
                TextEdit::singleline(&mut self.layout.search)
                    .hint_text("Search name, group, ID, asset"),
            );
            let search = self.layout.search.to_lowercase();
            let mut groups = vec![vec![]; self.scene.assets.len()];
            for (i, o) in self.scene.objects.iter().enumerate() {
                if search.is_empty()
                    || format!(
                        "{} {} {} {}",
                        o.info.id, o.info.name, o.info.group, self.scene.assets[o.asset].name
                    )
                    .to_lowercase()
                    .contains(&search)
                {
                    groups[o.asset].push(i);
                }
            }
            for (asset, ids) in groups.into_iter().enumerate() {
                if ids.is_empty() {
                    continue;
                }
                let active = self
                    .selected
                    .is_some_and(|i| self.scene.objects[i].asset == asset);
                let title = format!("{}    × {}", self.scene.assets[asset].name, ids.len());
                CollapsingHeader::new(RichText::new(title).color(if active { TEAL } else { TEXT }))
                    .id_salt(("group", asset))
                    .default_open(ids.len() <= 2)
                    .show(ui, |ui| {
                        for i in ids {
                            let o = &self.scene.objects[i];
                            if ui
                                .selectable_label(
                                    self.selected == Some(i)
                                        || (self.layout.multi
                                            && self.layout.selected.contains(&o.info.id)),
                                    RichText::new(format!(
                                        "#{:02} {} {:?}",
                                        o.info.id, o.info.name, o.at
                                    ))
                                    .monospace(),
                                )
                                .clicked()
                            {
                                self.stamp = false;
                                self.world_view.center = o
                                    .at
                                    .map(|v| v as f32 + self.scene.assets[asset].size as f32 / 2.);
                                self.pick_object(Some(i));
                            }
                        }
                    });
            }
        }
    }
    fn layer_strip(&mut self, ui: &mut Ui, n: i32) {
        let cells = &self.cache[self.asset];
        let axis = self.axis;
        if self
            .layers
            .as_ref()
            .is_none_or(|(old, a, _)| !Arc::ptr_eq(old, cells) || *a != axis)
        {
            // One atlas, eight slices per row, also fits the WebGL texture limit.
            let mut img = ColorImage::new(
                [(8 * n) as usize, (n * n / 8) as usize],
                Color32::TRANSPARENT,
            );
            for (&[x, y, z], &[r, g, b]) in cells.iter() {
                let (u, v, k) = match axis {
                    0 => (z, n - 1 - y, x),
                    1 => (x, z, y),
                    _ => (x, n - 1 - y, z),
                };
                img[((k % 8 * n + u) as usize, (k / 8 * n + v) as usize)] =
                    Color32::from_rgb(r, g, b);
            }
            self.layers = Some((
                cells.clone(),
                axis,
                ui.ctx()
                    .load_texture("layers", img, TextureOptions::NEAREST),
            ));
        }
        let texture = self.layers.as_ref().unwrap().2.id();
        section(ui, "LAYERS");
        let width = ((ui.available_width() - 7. * 4.) / 8.).clamp(36., 58.);
        ScrollArea::horizontal()
            .id_salt(("layers", self.asset))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    for k in 0..n {
                        let (rect, res) =
                            ui.allocate_exact_size(vec2(width, width + 17.), Sense::click());
                        if res.clicked() {
                            self.layer = k;
                        }
                        let active = k == self.layer;
                        let col = if active {
                            TEAL
                        } else if res.hovered() {
                            GOLD
                        } else {
                            SOFT
                        };
                        ui.painter()
                            .rect_filled(rect, 3., if active { TILE } else { PANEL });
                        let uv = Rect::from_min_size(
                            pos2((k % 8) as f32 / 8., (k / 8) as f32 * 8. / n as f32),
                            vec2(0.125, 8. / n as f32),
                        );
                        ui.painter().image(
                            texture,
                            Rect::from_min_size(rect.min + vec2(4., 4.), Vec2::splat(width - 8.)),
                            uv,
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            rect.center_bottom() - vec2(0., 10.),
                            Align2::CENTER_CENTER,
                            k,
                            FontId::monospace(12.),
                            col,
                        );
                        if active || res.hovered() {
                            ui.painter()
                                .rect_stroke(rect, 3., (1.5, col), StrokeKind::Inside);
                        }
                    }
                });
            });
    }
    fn slice(&mut self, ui: &mut Ui) {
        let n = self.scene.assets[self.asset].size;
        self.layer = self.layer.clamp(0, n - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["X Side", "Y Top", "Z Front"].iter().enumerate() {
                ui.selectable_value(&mut self.axis, i, *s);
            }
            ui.add(Slider::new(&mut self.layer, 0..=n - 1).text("Slice"));
        });
        let strip = ui.available_height() > 400. && !self.touch.enabled;
        let side = ui
            .available_width()
            .min(ui.available_height() - if strip { 146. } else { 30. })
            .max(1.);
        let (rect, res) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let d = &mut self.drawing;
        let pinch = ui
            .input(|i| i.multi_touch())
            .filter(|g| rect.contains(g.start_pos));
        d.zoom = d.zoom.max(1.);
        if let Some(g) = pinch {
            d.pinch = true;
            if g.zoom_delta.is_finite() {
                d.zoom = (d.zoom * g.zoom_delta).clamp(1., 12.);
            }
            d.pan += g.translation_delta;
        } else if !ui.input(|i| i.any_touches() || i.pointer.any_released()) {
            d.pinch = false;
        }
        if res.hovered() {
            d.zoom =
                (d.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.003).exp()).clamp(1., 12.);
        }
        if res.dragged_by(PointerButton::Middle) {
            d.pan += res.drag_delta();
        }
        let range = Vec2::splat(side * (d.zoom - 1.) / 2.);
        d.pan = d.pan.clamp(-range, range);
        let step = side * d.zoom / n as f32;
        let base = rect.min - range + d.pan;
        let painter = ui.painter().with_clip_rect(rect);
        let d = &self.drawing;
        let point = |u, v| match self.axis {
            0 => [self.layer, n - 1 - v, u],
            1 => [u, self.layer, v],
            _ => [u, n - 1 - v, self.layer],
        };
        for u in 0..n {
            for v in 0..n {
                let square =
                    Rect::from_min_size(base + vec2(u as f32, v as f32) * step, Vec2::splat(step));
                if !rect.intersects(square) {
                    continue;
                }
                let color = if let Some(&[r, g, b]) = self.cache[self.asset].get(&point(u, v)) {
                    Color32::from_rgb(r, g, b)
                } else if (u + v) % 2 == 0 {
                    TILE
                } else {
                    PANEL
                };
                painter.rect_filled(square.shrink(0.35), 0., color);
                let p = point(u, v);
                if d.onion && !self.cache[self.asset].contains_key(&p) {
                    for k in [-1, 1] {
                        let mut q = p;
                        q[self.axis] += k;
                        if let Some(&[r, g, b]) = self.cache[self.asset].get(&q) {
                            painter.rect_filled(
                                square.shrink(1.),
                                0.,
                                Color32::from_rgba_unmultiplied(r, g, b, 76),
                            );
                        }
                    }
                }
                if d.selected.contains(&p) || d.anchor == Some(p) || d.path.contains(&p) {
                    painter.rect_stroke(square, 0., (2., GOLD), StrokeKind::Inside);
                }
                if self.brush == Brush::Depth && step >= 16. {
                    let count = self.thickness(point(u, v));
                    if count > 0 {
                        painter.text(
                            square.center(),
                            Align2::CENTER_CENTER,
                            count,
                            FontId::monospace(if step > 25. { 14. } else { 10. }),
                            if color.r() as u16 * 3 + color.g() as u16 * 6 + color.b() as u16 > 1350
                            {
                                BASE
                            } else {
                                TEXT
                            },
                        );
                    }
                }
            }
        }
        if let Some(cursor) = res
            .hover_pos()
            .or_else(|| res.interact_pointer_pos())
            .map(|p| {
                if self.touch.enabled && d.offset {
                    p - vec2(0., 44.)
                } else {
                    p
                }
            })
            .filter(|p| !d.pinch && rect.contains(*p))
        {
            let delta = (cursor - base) / step;
            let (x, y) = (delta.x as i32, delta.y as i32);
            let p = point(x, y);
            if inside(p, n) {
                let square =
                    Rect::from_min_size(base + vec2(x as f32, y as f32) * step, Vec2::splat(step));
                ui.painter()
                    .rect_stroke(square, 0., (1., TEAL), StrokeKind::Inside);
                if self.touch.enabled && res.is_pointer_button_down_on() {
                    let c = cursor
                        + vec2(
                            if cursor.x > rect.center().x {
                                -52.
                            } else {
                                52.
                            },
                            -40.,
                        );
                    ui.painter().circle_filled(c, 30., BASE);
                    for u in -1..=1 {
                        for v in -1..=1 {
                            let px = c + vec2(u as f32, v as f32) * 14.;
                            let [r, g, b] = self.cache[self.asset]
                                .get(&point(x + u, y + v))
                                .copied()
                                .unwrap_or([57, 61, 84]);
                            ui.painter().rect_filled(
                                Rect::from_center_size(px, Vec2::splat(13.)),
                                1.,
                                Color32::from_rgb(r, g, b),
                            );
                        }
                    }
                    ui.painter().rect_stroke(
                        Rect::from_center_size(c, Vec2::splat(14.)),
                        1.,
                        (2., TEAL),
                        StrokeKind::Inside,
                    );
                }
                let erase = res.secondary_clicked() || res.dragged_by(PointerButton::Secondary);
                if erase
                    || res.clicked()
                    || (matches!(
                        self.brush,
                        Brush::Paint | Brush::Add | Brush::Erase | Brush::Depth | Brush::Lasso
                    ) && res.dragged_by(PointerButton::Primary))
                {
                    self.edit_slice(p, erase, ui.input(|i| i.modifiers.shift));
                }
                ui.painter().text(
                    rect.left_bottom() + vec2(1., 4.),
                    Align2::LEFT_TOP,
                    format!("{p:?}"),
                    FontId::monospace(13.),
                    SOFT,
                );
            }
        }
        if strip {
            ui.add_space(16.);
            self.layer_strip(ui, n);
        }
    }
    fn viewport(&mut self, ui: &mut Ui, model: bool) {
        let avail = ui.available_size();
        let scale = (avail.x / W as f32).min(avail.y / H as f32).max(0.001);
        let playing = self.playing();
        let (outer, response) =
            ui.allocate_exact_size(avail.max(Vec2::splat(1.)), Sense::click_and_drag());
        let rect = if playing {
            Rect::from_center_size(outer.center(), vec2(W as f32, H as f32) * scale)
        } else {
            outer
        };
        let pinch = ui
            .input(|i| i.multi_touch())
            .filter(|g| self.touch.enabled && outer.contains(g.start_pos));
        // Ignore the final single-finger release after a pinch.
        if pinch.is_some() {
            self.touch.gesture = true;
            if let Some(pull) = self.pull.take() {
                pull.cancel(&mut self.scene);
            }
            self.drag = None;
        } else if !ui.input(|i| i.any_touches() || i.pointer.any_released()) {
            self.touch.gesture = false;
        }
        let nav = if !self.touch.enabled {
            Navigation::Edit
        } else if playing || self.touch.gesture || self.touch.sheet != Sheet::Canvas {
            Navigation::Orbit
        } else {
            self.touch.nav
        };
        let v = if playing {
            &mut self.play_view
        } else if model {
            &mut self.model_view
        } else {
            &mut self.world_view
        };
        {
            if let Some(g) = pinch {
                v.yaw += g.rotation_delta;
                if model || playing || self.touch.nav == Navigation::Orbit {
                    v.yaw += g.translation_delta.x * 0.012;
                    v.pitch = (v.pitch + g.translation_delta.y * 0.01)
                        .clamp(if model { -1.55 } else { 0.12 }, 1.55);
                } else {
                    let delta = g.translation_delta / scale;
                    v.center = v.plane(
                        W as f32 * 0.5 - delta.x,
                        H as f32 * 0.5 - delta.y,
                        v.center[1],
                    );
                }
                if g.zoom_delta.is_finite() {
                    v.zoom = (v.zoom * g.zoom_delta).clamp(1., 12.);
                }
            }
            let drag = !self.touch.gesture && response.dragged_by(PointerButton::Primary);
            if response.dragged_by(PointerButton::Secondary) || (drag && nav == Navigation::Orbit) {
                let delta = response.drag_delta();
                v.yaw += delta.x * 0.012;
                v.pitch = (v.pitch + delta.y * 0.01).clamp(if model { -1.55 } else { 0.12 }, 1.55);
            }
            if response.hovered() {
                v.zoom =
                    (v.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.003).exp()).clamp(1., 12.);
            }
            if !model
                && !playing
                && (response.dragged_by(PointerButton::Middle) || (drag && nav == Navigation::Pan))
            {
                let d = response.drag_delta() / scale;
                v.center = v.plane(W as f32 * 0.5 - d.x, H as f32 * 0.5 - d.y, v.center[1]);
            }
        }
        let mut view = *v;
        if model {
            let n = self.scene.assets[self.asset].size as f32;
            view.center = [n * 0.5; 3];
            view.zoom = (view.zoom * 92. / n).min(90.);
        }
        let canvas = tools::Canvas {
            view,
            rect,
            scale,
            painter: ui.painter().with_clip_rect(rect),
        };
        canvas
            .painter
            .rect_filled(rect, 3., Color32::from_rgb(34, 39, 58));
        let mut preview = None;
        let mut draw;
        if let Some(g) = &self.game {
            let w = &g.image;
            let dt = ui.input(|i| i.unstable_dt.min(0.1));
            for i in 0..3 {
                v.center[i] += (self.play_origin[i] as i64 - w.origin[i] as i64) as f32;
                self.play_origin[i] = w.origin[i];
                let delta = (w.camera[i] - w.origin[i] as f64) as f32 - v.center[i];
                let speed = if i == 1 {
                    self.follow_speed * 0.62
                } else {
                    self.follow_speed
                };
                v.center[i] += if delta.abs() > 72. {
                    delta
                } else {
                    delta * (1. - (-dt * speed).exp())
                };
            }
            view = *v;
            draw = self.gpu.begin(view);
            for (cells, at, dynamic) in &w.models {
                let pos = std::array::from_fn(|i| at[i].saturating_sub(w.origin[i]) as f32);
                self.gpu.add(&mut draw, cells, pos, false, *dynamic);
            }
            draw.effects(w.effects.iter().copied().map(|mut v| {
                v.at = std::array::from_fn(|i| v.at[i].saturating_sub(w.origin[i]));
                v
            }));
        } else {
            draw = self.gpu.begin(view);
            draw.fit(scale, rect.size());
            if model {
                let mut index = self.asset;
                if self.preview_clip == Some(self.asset) {
                    ui.ctx().request_repaint();
                    index = frame_at(
                        &self.scene.assets[self.asset].frames,
                        ui.input(|i| (i.time * 60.) as u64),
                    )
                    .unwrap_or(index);
                }
                if self.drawing.onion {
                    let frames = &self.scene.assets[self.asset].frames;
                    if let Some(i) = frames.iter().position(|(id, _)| *id == index) {
                        for other in [
                            (i + frames.len() - 1) % frames.len(),
                            (i + 1) % frames.len(),
                        ] {
                            let id = frames[other].0;
                            if id != index {
                                let first = draw.count();
                                self.gpu
                                    .add(&mut draw, &self.cache[id], [0.; 3], false, false);
                                draw.ghost(first);
                            }
                        }
                    }
                }
                self.gpu
                    .add(&mut draw, &self.cache[index], [0.; 3], false, false);
            } else {
                if self.grid {
                    canvas.grid(self.plane, self.snap);
                }
                let pick = nav == Navigation::Edit && response.clicked() && !self.stamp;
                let surface = self.stamp
                    && (ui.input(|i| i.modifiers.shift)
                        || (self.touch.enabled && self.touch.surface));
                let ray = if pick {
                    response.interact_pointer_pos()
                } else if surface {
                    response
                        .hover_pos()
                        .or_else(|| response.interact_pointer_pos())
                        .or_else(|| {
                            if self.layout.dragging {
                                ui.input(|i| i.pointer.interact_pos())
                            } else {
                                None
                            }
                        })
                } else {
                    None
                };
                let mut best = f32::NEG_INFINITY;
                let mut selected = None;
                for (i, o) in self.scene.objects.iter().enumerate() {
                    if o.info.hidden {
                        continue;
                    }
                    let start = draw.count();
                    self.gpu.add(
                        &mut draw,
                        self.variants
                            .entry((o.asset, o.transform))
                            .or_insert_with(|| {
                                o.transform
                                    .orient(&self.cache[o.asset], self.scene.assets[o.asset].size)
                            }),
                        o.at.map(|v| v as f32),
                        self.selected == Some(i)
                            || (self.layout.multi && self.layout.selected.contains(&o.info.id)),
                        o.dynamic,
                    );
                    if let Some(cursor) = ray {
                        if let Some(t) = draw.hit(start, (cursor - rect.center()) / scale) {
                            if t > best {
                                best = t;
                                selected = Some(i);
                            }
                        }
                    }
                }
                if pick && self.drag.is_none() {
                    self.pick_object(selected);
                }
                if self.layout.preview {
                    let c = canvas.project(self.scene.camera.map(|x| x as f32));
                    canvas.painter.rect_stroke(
                        Rect::from_center_size(
                            c,
                            vec2(W as f32, H as f32) * scale * view.zoom / 4.6,
                        ),
                        0.,
                        (2., GOLD),
                        StrokeKind::Inside,
                    );
                }
                if self.stamp && nav == Navigation::Edit {
                    let dragged = self
                        .layout
                        .dragging
                        .then(|| ui.input(|i| i.pointer.interact_pos()))
                        .flatten();
                    if let Some(cursor) = dragged
                        .or_else(|| response.hover_pos())
                        .or_else(|| response.interact_pointer_pos())
                        .filter(|p| rect.contains(*p))
                    {
                        let d = (cursor - rect.center()) / scale;
                        let height = if surface && best.is_finite() {
                            let [_, down, eye] = view.basis();
                            (view.center[1] + down[1] * d.y / view.zoom + eye[1] * best).round()
                                as i32
                        } else {
                            self.plane
                        };
                        let mut at = view
                            .plane(W as f32 / 2. + d.x, H as f32 / 2. + d.y, height as f32)
                            .map(|v| ((v / self.snap as f32).floor() * self.snap as f32) as i32);
                        at[1] = height;
                        let valid = !self
                            .scene
                            .objects
                            .iter()
                            .any(|o| o.at == at && o.asset == self.asset);
                        if valid {
                            self.gpu.add(
                                &mut draw,
                                self.variants
                                    .entry((self.asset, self.stamp_transform))
                                    .or_insert_with(|| {
                                        self.stamp_transform.orient(
                                            &self.cache[self.asset],
                                            self.scene.assets[self.asset].size,
                                        )
                                    }),
                                at.map(|v| v as f32),
                                true,
                                false,
                            );
                        }
                        if response.clicked()
                            || (dragged.is_some() && ui.input(|i| i.pointer.primary_released()))
                            || (self.layout.paint && response.dragged_by(PointerButton::Primary))
                        {
                            self.place_pattern(at);
                        }
                        preview = Some((at, valid));
                    }
                }
            }
        }
        if let Some(game) = &self.game {
            draw.hud(&game.image.hud);
        }
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(rect, draw));
        if playing {
            return;
        }
        if model {
            let n = self.scene.assets[self.asset].size;
            canvas.bounds([0; 3], n, LINE);
            if self.show_slice {
                canvas.slice(n, self.axis, self.layer);
            }
            if nav == Navigation::Edit && self.preview_clip != Some(self.asset) {
                self.sculpt(&canvas, &response, ui);
            }
        } else if !self.stamp && nav == Navigation::Edit {
            canvas.transform(self, &response, ui);
        } else if let Some((at, valid)) = preview {
            let col = if valid { TEAL } else { PINK };
            canvas.bounds(at, self.scene.assets[self.asset].size, col);
            canvas.painter.text(
                rect.left_top() + vec2(14., 14.),
                Align2::LEFT_TOP,
                format!("{}   {:?}", self.scene.assets[self.asset].name, at),
                FontId::monospace(14.),
                col,
            );
        }
        canvas.axes(rect.right_top() + vec2(-55., 56.), 34., None);
    }
    fn desktop_ui(&mut self, ctx: &Context) {
        TopBottomPanel::top("tools")
            .frame(
                egui::Frame::new()
                    .fill(BASE)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.add_space(6.);
                self.bar(ui);
                ui.add_space(5.);
            });
        let hint = if self.playing() {
            "Right drag  Orbit     Wheel  Zoom     Esc  Stop"
        } else if self.tracker.active {
            "Space  Listen     Z S X D C V G B H N J M  Notes     − / =  Octave     Cell  Pitch · Instrument · Level · Ticks"
        } else if self.source.active {
            "F8  Build and play     Ctrl+S  Save     Click an API example to copy"
        } else if self.design {
            if self.brush == Brush::Depth {
                "Click a pixel to set its thickness    Numbers show the current depth    Right drag  Orbit"
            } else if self.brush == Brush::Extrude {
                "Drag a face to extrude    Shift  Single voxel    Right drag  Orbit"
            } else {
                "Right-click  Erase     Right drag  Orbit     Wheel  Zoom     X / Y / Z  Slice axis"
            }
        } else if self.stamp {
            "Click  Place     Shift  Surface height     Middle drag  Pan     Wheel  Zoom"
        } else {
            "Right drag  Orbit     Middle drag  Pan     Wheel  Zoom     Shift  Fine move"
        };
        TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(BASE)
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, "192 × 112 × 192");
                    ui.separator();
                    ui.label(&self.status);
                    ui.separator();
                    ui.colored_label(SOFT, hint);
                });
            });
        if !self.playing() && self.source.active {
            SidePanel::right("guide")
                .default_width(244.)
                .frame(dock())
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.guide(ui));
                });
        } else if !self.playing() && !self.tracker.active {
            SidePanel::left("library")
                .default_width(216.)
                .min_width(186.)
                .frame(dock())
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.library(ui));
                });
            SidePanel::right("details")
                .default_width(234.)
                .min_width(200.)
                .frame(dock())
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                });
        }
        CentralPanel::default()
            .frame(egui::Frame::new().fill(BASE).inner_margin(10))
            .show(ctx, |ui| {
                if self.tracker.active && !self.playing() {
                    self.tracker.ui(ui, &mut self.scene.score);
                    if self.scene.score != self.last.score {
                        self.tracker.publish(&self.scene.score);
                    }
                } else if self.source.active && !self.playing() {
                    self.code_panel(ui);
                } else if self.design && !self.playing() {
                    let n = self.scene.assets[self.asset].size;
                    self.layer = self.layer.clamp(0, n - 1);
                    self.depth = self.depth.clamp(1, n);
                    if !ctx.wants_keyboard_input() {
                        for (axis, key) in [Key::X, Key::Y, Key::Z].into_iter().enumerate() {
                            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                                self.axis = axis;
                            }
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for tool in [
                            Brush::Paint,
                            Brush::Add,
                            Brush::Erase,
                            Brush::Pick,
                            Brush::Depth,
                            Brush::Extrude,
                        ] {
                            if tab(ui, self.brush == tool, &format!("{tool:?}")).clicked() {
                                self.brush = tool;
                            }
                        }
                        ui.separator();
                        ui.menu_button("More", |ui| self.draw_menu(ui));
                        ui.checkbox(&mut self.show_slice, "Plane");
                        ui.toggle_value(&mut self.full_model, "3D only");
                    });
                    if matches!(self.brush, Brush::Depth | Brush::Extrude) {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(DragValue::new(&mut self.depth).range(1..=n).prefix(
                                if self.brush == Brush::Depth {
                                    "Thickness  "
                                } else {
                                    "Extend  "
                                },
                            ));
                            ui.label("Slice");
                            let axis = ["X", "Y", "Z"][self.axis];
                            ui.selectable_value(&mut self.alignment, -1, format!("-{axis}"));
                            ui.selectable_value(&mut self.alignment, 0, "Center");
                            ui.selectable_value(&mut self.alignment, 1, format!("+{axis}"));
                        });
                    }
                    if self.full_model {
                        ui.horizontal_wrapped(|ui| {
                            for (i, name) in ["X Side", "Y Top", "Z Front"].into_iter().enumerate()
                            {
                                ui.selectable_value(&mut self.axis, i, name);
                            }
                            ui.add(Slider::new(&mut self.layer, 0..=n - 1).text("Slice"));
                        });
                        self.viewport(ui, true);
                    } else {
                        ui.columns(2, |cols| {
                            section(&mut cols[0], "SLICE");
                            self.slice(&mut cols[0]);
                            section(&mut cols[1], "3D EDITOR");
                            self.viewport(&mut cols[1], true);
                        });
                    }
                } else {
                    if !self.playing() {
                        ui.horizontal_wrapped(|ui| {
                            if tab(ui, !self.stamp, "Select").clicked() {
                                self.stamp = false;
                            }
                            if tab(ui, self.stamp, "Stamp").clicked() {
                                self.stamp = true;
                                self.selected = None;
                            }
                            ui.separator();
                            ui.add(
                                DragValue::new(&mut self.snap)
                                    .range(1..=64)
                                    .prefix("Snap  "),
                            );
                            ui.add(DragValue::new(&mut self.plane).prefix("Y  "))
                                .on_hover_text("Height of placement plane");
                            ui.checkbox(&mut self.grid, "Grid");
                            ui.menu_button("Tools", |ui| self.layout.controls(ui));
                            if ui.button("Reset view").clicked() {
                                self.world_view = View {
                                    center: self.scene.camera.map(|v| v as f32),
                                    zoom: 3.95,
                                    ..Default::default()
                                };
                            }
                        });
                    }
                    self.viewport(ui, false);
                }
            });
    }
    pub fn ui(&mut self, ctx: &Context) {
        if !self.styled {
            theme(ctx);
            self.styled = true;
        }
        self.poll_build(ctx);
        if self.asset != self.drawing.model {
            self.drawing.reset();
            self.drawing.model = self.asset;
        }
        if !self.playing()
            && !self.source.active
            && !self.tracker.active
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab))
        {
            self.design = !self.design;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F8)) {
            if self.playing() {
                self.stop()
            } else {
                self.request(Action::Play);
            }
        }
        if let Err(e) = self.advance() {
            self.stop();
            self.status = format!("Script error  /  {e}");
        }
        if self.touch.enabled {
            self.touch_ui(ctx);
        } else {
            self.desktop_ui(ctx);
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.layout.dragging = false;
        }
        if self.close_prompt {
            egui::Modal::new(Id::new("exit")).show(ctx, |ui| {
                ui.heading("Save changes before closing?");
                ui.label(self.path.display().to_string());
                ui.horizontal(|ui| {
                    if ui.button("Save and close").clicked() {
                        self.quit = self.save();
                        self.close_prompt = false;
                    }
                    if ui.button("Discard").clicked() {
                        self.quit = true;
                    }
                    if ui.button("Keep editing").clicked() {
                        self.close_prompt = false;
                    }
                });
            });
        }
        if !self.design || self.playing() {
            self.pull = None;
        }
        if !self.playing() {
            self.commit(ctx.input(|i| i.pointer.any_down()));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pick_and_stack_on_visible_surface() {
        let mut s = Studio::from_scene(Scene::sample()).unwrap();
        let ctx = Context::default();
        let [x, y, _] = s.world_view.project([18., 8., 8.]);
        let pos = pos2(x + 10., y + 10.);
        for stamp in [false, true] {
            s.stamp = stamp;
            for pressed in [None, Some(true), Some(false)] {
                let mut input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 436.))),
                    modifiers: Modifiers {
                        shift: stamp,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                input.events.push(Event::PointerMoved(pos));
                if let Some(pressed) = pressed {
                    input.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: input.modifiers,
                    });
                }
                let _ = ctx.run(input, |ctx| {
                    CentralPanel::default()
                        .frame(egui::Frame::new().inner_margin(10))
                        .show(ctx, |ui| s.viewport(ui, false));
                });
            }
            let object = &s.scene.objects[s.selected.unwrap()];
            assert_eq!(object.asset, 1);
            assert_eq!(object.at[1], if stamp { 8 } else { 0 });
        }
    }
    #[test]
    fn move_each_handle_and_undo() {
        let mut s = Studio::from_scene(Scene::sample()).unwrap();
        let ctx = Context::default();
        let frame = |s: &mut Studio, events: Vec<Event>, shift: bool| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 436.))),
                events,
                modifiers: Modifiers {
                    shift,
                    ..Default::default()
                },
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(egui::Frame::new().inner_margin(10))
                    .show(ctx, |ui| s.viewport(ui, false));
            });
            s.commit(ctx.input(|i| i.pointer.any_down()));
        };
        frame(&mut s, vec![], false);
        let initial = s.scene.objects[0].at;
        let [x, y, _] = s.world_view.project(initial.map(|v| v as f32 + 4.));
        let [r, d, _] = s.world_view.basis();
        for axis in 0..3 {
            let dir = vec2(r[axis], d[axis]) * s.world_view.zoom;
            let pos = pos2(x + 10., y + 10.) + dir.normalized() * 66.;
            let press = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(
                &mut s,
                vec![Event::PointerMoved(pos), press(pos, true)],
                false,
            );
            assert_eq!(s.drag.map(|v| v.0), Some(axis));
            frame(&mut s, vec![Event::PointerMoved(pos + dir * 7.)], false);
            let mut expected = initial;
            expected[axis] += 8;
            assert_eq!(s.scene.objects[0].at, expected);
            let end = pos + dir * 5.;
            frame(&mut s, vec![Event::PointerMoved(end)], true);
            frame(&mut s, vec![press(end, false)], false);
            expected[axis] = initial[axis] + 5;
            assert_eq!(s.scene.objects[0].at, expected);
            s.history(true);
            assert_eq!(s.scene.objects[0].at, initial);
            s.selected = Some(0);
        }
    }
    use super::*;
    #[test]
    fn pointer_stamp_undo_redo_and_play() {
        let mut s = Studio::from_scene(Scene::sample()).unwrap();
        let ctx = Context::default();
        let frame = |s: &mut Studio, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 780.))),
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| s.ui(ctx));
            assert!(!out.shapes.is_empty());
        };
        let n = s.scene.objects.len();
        s.stamp = true;
        frame(&mut s, vec![]);
        let pos = pos2(600., 300.);
        for pressed in [true, false] {
            frame(
                &mut s,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(s.scene.objects.len(), n + 1);
        s.history(true);
        assert_eq!(s.scene.objects.len(), n);
        s.history(false);
        assert_eq!(s.scene.objects.len(), n + 1);
        s.design = true;
        frame(&mut s, vec![]);
        let before = s.scene.clone();
        s.start().unwrap();
        frame(&mut s, vec![]);
        s.stop();
        assert_eq!(s.scene, before);
    }
}
