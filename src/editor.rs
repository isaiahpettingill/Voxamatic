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

const TEAL: Color32 = Color32::from_rgb(97, 224, 194);
fn coords(ui: &mut Ui, p: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        for (axis, v) in ["X ", "Y ", "Z "].into_iter().zip(p) {
            ui.add(DragValue::new(v).prefix(axis));
        }
    });
}
fn material(ui: &mut Ui, j: &mut Join) {
    ui.horizontal_wrapped(|ui| {
        for k in [Join::Solid, Join::Chunk, Join::Slice, Join::Voxel] {
            ui.selectable_value(j, k, format!("{k:?}"));
        }
    });
}
pub struct Studio {
    #[cfg(not(target_arch = "wasm32"))]
    pub updater: crate::update::Updater,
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
    play_view: View,
    snap_motion: bool,
    follow_speed: f32,
    game: Option<Game>,
    pub keys: i32,
    pub edges: i32,
    clock: Instant,
    elapsed: f64,
    pub status: String,
}
impl Studio {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn project(p: crate::project::Project) -> anyhow::Result<Self> {
        let mut s = Self::from_scene(p.scene()?)?;
        s.path = p.scene_path();
        s.project = Some(p);
        Ok(s)
    }
    pub fn cartridge(cart: Cartridge) -> anyhow::Result<Self> {
        let mut s = Self::from_scene(cart.scene)?;
        s.embedded = Some(cart.wasm);
        s.cover = Some(cart.cover);
        s.start()?;
        Ok(s)
    }
    pub fn from_scene(scene: Scene) -> anyhow::Result<Self> {
        let cache = scene.compile()?;
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            updater: Default::default(),
            world_view: View {
                center: scene.camera.map(|v| v as f32),
                ..Default::default()
            },
            model_view: View::default(),
            last: scene.clone(),
            saved: scene.clone(),
            close_prompt: false,
            quit: false,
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
            selected: None,
            design: false,
            stamp: false,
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
            play_view: View::default(),
            snap_motion: false,
            follow_speed: 9.,
            game: None,
            keys: 0,
            edges: 0,
            clock: Instant::now(),
            elapsed: 0.,
            status: "Ready".into(),
        })
    }
    pub fn dirty(&self) -> bool {
        self.scene != self.saved
    }
    pub fn set_export_path(&mut self, path: PathBuf) {
        self.path = path
    }
    pub fn request_close(&mut self) {
        if self.scene == self.saved {
            self.quit = true;
        } else {
            self.close_prompt = true;
            self.stop();
        }
    }
    fn save(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &mut self.project {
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
            .unwrap_or_else(|| include_bytes!("../examples/pier.wasm").to_vec()))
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
            let mut file = std::fs::File::create_new(&self.path)?;
            std::io::Write::write_all(&mut file, &bytes)?;
        }
        Ok(format!("Exported {}", self.path.display()))
    }
    pub fn tick(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.world().tick)
    }
    pub fn playing(&self) -> bool {
        self.game.is_some()
    }
    pub fn stop(&mut self) {
        if self.game.take().is_some() {
            self.status = "Returned to authored scene".into();
        }
    }
    fn start(&mut self) -> anyhow::Result<()> {
        let bytes = self.bytes()?;
        self.game = Some(Game::new(&self.scene, &bytes)?);
        self.edges = 0;
        self.elapsed = 0.;
        self.play_view = View {
            center: self.scene.camera.map(|v| v as f32),
            zoom: 4.6,
            ..Default::default()
        };
        self.clock = Instant::now();
        self.status = "Running   /   Esc to stop".into();
        Ok(())
    }
    fn advance(&mut self) -> anyhow::Result<()> {
        let Some(g) = &mut self.game else {
            return Ok(());
        };
        self.elapsed += self.clock.elapsed().as_secs_f64().min(0.15) * HZ as f64;
        self.clock = Instant::now();
        while self.elapsed >= 1. {
            g.step(self.keys, std::mem::take(&mut self.edges))?;
            self.elapsed -= 1.;
        }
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
            self.last = self.scene.clone();
            self.cache = self.scene.compile().unwrap();
            self.selected = None;
            self.asset = self.asset.min(self.cache.len() - 1);
            self.editing = false;
        }
    }
    fn commit(&mut self, down: bool) {
        if self.scene != self.last {
            match self.scene.compile() {
                Ok(cache) => {
                    self.cache = cache;
                    if !self.editing {
                        if self.undo.len() >= 48 {
                            self.undo.remove(0);
                        }
                        self.undo.push(self.last.clone());
                    }
                    self.editing = down;
                    self.redo.clear();
                    self.last = self.scene.clone();
                    self.status = "Edited".into();
                }
                Err(err) => {
                    self.scene = self.last.clone();
                    self.status = err.to_string();
                }
            }
        }
        if !down {
            self.editing = false;
        }
    }
    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(TEAL, RichText::new("VOXAMATIC").strong().size(19.));
            #[cfg(not(target_arch = "wasm32"))]
            {
                let blocked = self.dirty() || self.playing();
                self.quit |= self.updater.ui(ui, blocked);
            }
            ui.separator();
            if self.playing() {
                if ui.button("Stop   Esc").clicked() {
                    self.stop();
                }
                ui.menu_button("Camera", |ui| {
                    ui.checkbox(&mut self.snap_motion, "Snap bodies to voxels");
                    ui.add(Slider::new(&mut self.follow_speed, 2.0..=22.).text("Follow speed"));
                    ui.add(Slider::new(&mut self.play_view.zoom, 1.0..=12.).text("Zoom"));
                    ui.label("Right drag to orbit. Scroll to zoom.");
                    if ui.button("Reset camera").clicked() {
                        self.play_view = View {
                            center: self.play_view.center,
                            zoom: 4.6,
                            ..Default::default()
                        };
                    }
                });
                ui.label(&self.scene.meta.title);
                ui.label(&self.scene.meta.author);
                ui.label(&self.scene.meta.license);
            } else {
                ui.selectable_value(&mut self.design, false, "World");
                ui.selectable_value(&mut self.design, true, "Voxels");
                ui.separator();
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                    .clicked()
                {
                    self.history(true);
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                    .clicked()
                {
                    self.history(false);
                }
                if ui.button("Save").clicked()
                    || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S))
                {
                    self.save();
                }
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = &self.project {
                    if ui.button("Edit source").clicked() {
                        self.status = match p.edit() {
                            Ok(()) => "Opened source".into(),
                            Err(e) => e.to_string(),
                        };
                    }
                    if ui.button("Pack .vxgame").clicked() {
                        self.status = self.export().unwrap_or_else(|e| e.to_string());
                    }
                }
                if ui.button("Clear placements").clicked() {
                    self.scene.objects.clear();
                    self.selected = None;
                    self.design = false;
                    self.scene.camera = [0; 3];
                    self.world_view = View {
                        center: [0.; 3],
                        ..Default::default()
                    };
                    self.stamp = true;
                }
                if ui
                    .add(Button::new(RichText::new("  Play  ").color(Color32::BLACK)).fill(TEAL))
                    .clicked()
                {
                    if let Err(e) = self.start() {
                        self.status = e.to_string();
                    }
                }
            }
        });
    }
    fn library(&mut self, ui: &mut Ui) {
        ui.collapsing("Cartridge metadata", |ui| {
            ui.label("Title");
            ui.text_edit_singleline(&mut self.scene.meta.title);
            ui.label("Author");
            ui.text_edit_singleline(&mut self.scene.meta.author);
            ui.label("License (SPDX or text)");
            ui.text_edit_singleline(&mut self.scene.meta.license);
        });
        ui.heading("Library");
        ui.add_space(6.);
        ScrollArea::vertical()
            .id_salt("assets")
            .max_height(260.)
            .show(ui, |ui| {
                for (i, a) in self.scene.assets.iter().enumerate() {
                    let kind = if a.tile { "Tile" } else { "Sprite" };
                    if ui
                        .selectable_label(
                            i == self.asset,
                            format!("{i}   {}    ·    {kind} {}³", a.name, a.size),
                        )
                        .clicked()
                    {
                        self.asset = i;
                        self.offset = [0; 3];
                        self.selected = None;
                        self.snap = a.size;
                    }
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tile, false, "Sprite");
            ui.selectable_value(&mut self.tile, true, "Tile");
        });
        ui.horizontal(|ui| {
            for n in SIZES {
                ui.selectable_value(&mut self.size, n, format!("{n}³"));
            }
        });
        if ui.button("+ New asset").clicked() {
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
        }
        ui.separator();
        if self.design {
            let a = &mut self.scene.assets[self.asset];
            ui.text_edit_singleline(&mut a.name);
            ui.label("Default join");
            material(ui, &mut a.join);
            ui.separator();
            ui.label("Swatches");
            Grid::new("colors").num_columns(4).show(ui, |ui| {
                for (i, c) in PALETTE.into_iter().enumerate() {
                    let [r, g, b] = c;
                    let mut button = Button::new("")
                        .fill(Color32::from_rgb(r, g, b))
                        .min_size(vec2(32., 25.));
                    if c == self.color {
                        button = button.stroke((2., Color32::WHITE));
                    }
                    if ui.add(button).clicked() {
                        self.color = c;
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            ui.color_edit_button_srgb(&mut self.color);
        } else {
            ui.heading("Placement");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.stamp, false, "Select");
                ui.selectable_value(&mut self.stamp, true, "Stamp");
            });
            ui.checkbox(&mut self.dynamic, "Dynamic body");
            ui.add(DragValue::new(&mut self.plane).prefix("Work plane Y  "));
            ui.add(Slider::new(&mut self.snap, 1..=64).text("Snap"));
            ui.separator();
            ui.label("Display center");
            coords(ui, &mut self.scene.camera);
            if ui.button("Go to display").clicked() {
                self.world_view.center = self.scene.camera.map(|v| v as f32);
            }
            if ui.button("Use current view").clicked() {
                self.scene.camera = self.world_view.center.map(|v| v.round() as i32);
            }
            ui.label("Pan with middle drag. Orbit with right drag. Scroll to zoom.");
        }
    }
    fn inspector(&mut self, ui: &mut Ui) {
        if self.design {
            ui.heading("Linked parts");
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
            }
            if let Some(i) = remove {
                self.scene.assets[self.asset].parts.remove(i);
            }
            ui.label("Paint covers linked parts. Erase reveals the source.");
        } else {
            ui.heading("Scene");
            if let Some(i) = self.selected {
                let o = &mut self.scene.objects[i];
                ui.label(format!(
                    "ID {}   /   {}",
                    i + 1,
                    self.scene.assets[o.asset].name
                ));
                coords(ui, &mut o.at);
                ui.checkbox(&mut o.dynamic, "Dynamic body");
                material(ui, &mut o.join);
                if ui.button("Focus").clicked() {
                    self.world_view.center =
                        o.at.map(|v| v as f32 + self.scene.assets[o.asset].size as f32 / 2.);
                }
                if ui.button("Edit source").clicked() {
                    self.asset = o.asset;
                    self.design = true;
                }
                if ui.button("Remove placement").clicked() {
                    self.scene.objects.remove(i);
                    self.selected = None;
                }
            }
            ui.separator();
            for (i, o) in self.scene.objects.iter().enumerate() {
                if ui
                    .selectable_label(
                        Some(i) == self.selected,
                        format!("{}   {}", i + 1, self.scene.assets[o.asset].name),
                    )
                    .clicked()
                {
                    self.selected = Some(i);
                }
            }
        }
    }
    fn slice(&mut self, ui: &mut Ui) {
        let n = self.scene.assets[self.asset].size;
        self.layer = self.layer.clamp(0, n - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["X", "Y", "Z"].iter().enumerate() {
                ui.selectable_value(&mut self.axis, i, *s);
            }
            ui.add(Slider::new(&mut self.layer, 0..=n - 1).text("Slice"));
        });
        let side = ui
            .available_width()
            .min(ui.available_height() - 44.)
            .max(1.);
        let (rect, res) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let step = side / n as f32;
        let point = |u, v| match self.axis {
            0 => [self.layer, n - 1 - v, u],
            1 => [u, self.layer, v],
            _ => [u, n - 1 - v, self.layer],
        };
        for u in 0..n {
            for v in 0..n {
                let square = Rect::from_min_size(
                    rect.min + vec2(u as f32, v as f32) * step,
                    Vec2::splat(step),
                );
                let color = if let Some(&[r, g, b]) = self.cache[self.asset].get(&point(u, v)) {
                    Color32::from_rgb(r, g, b)
                } else {
                    Color32::from_gray(if (u + v) % 2 == 0 { 50 } else { 60 })
                };
                ui.painter().rect_filled(square.shrink(0.35), 0., color);
            }
        }
        if let Some(cursor) = res
            .hover_pos()
            .or_else(|| res.interact_pointer_pos())
            .filter(|p| rect.contains(*p))
        {
            let delta = (cursor - rect.min) / step;
            let (x, y) = (delta.x as i32, delta.y as i32);
            let p = point(x, y);
            if inside(p, n) {
                let square = Rect::from_min_size(
                    rect.min + vec2(x as f32, y as f32) * step,
                    Vec2::splat(step),
                );
                ui.painter()
                    .rect_stroke(square, 0., (1., TEAL), StrokeKind::Inside);
                let erase = res.secondary_clicked() || res.dragged_by(PointerButton::Secondary);
                if erase || res.clicked() || res.dragged_by(PointerButton::Primary) {
                    self.scene.assets[self.asset].brush(p, (!erase).then_some(self.color));
                }
                ui.monospace(format!("{p:?}"));
            }
        }
        ui.label("Left to paint   /   Right to erase");
    }
    fn viewport(&mut self, ui: &mut Ui, model: bool) {
        let avail = ui.available_size();
        let scale = (avail.x / W as f32).min(avail.y / H as f32).max(0.001);
        let (rect, response) =
            ui.allocate_exact_size(vec2(W as f32, H as f32) * scale, Sense::click_and_drag());
        let playing = self.playing();
        let v = if playing {
            &mut self.play_view
        } else if model {
            &mut self.model_view
        } else {
            &mut self.world_view
        };
        {
            if response.dragged_by(PointerButton::Secondary) {
                let delta = response.drag_delta();
                v.yaw += delta.x * 0.012;
                v.pitch = (v.pitch + delta.y * 0.01).clamp(0.12, 1.55);
            }
            if response.hovered() {
                v.zoom =
                    (v.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.003).exp()).clamp(1., 12.);
            }
            if !model && !playing && response.dragged_by(PointerButton::Middle) {
                let d = response.drag_delta() / scale;
                v.center = v.plane(W as f32 * 0.5 - d.x, H as f32 * 0.5 - d.y, v.center[1]);
            }
        }
        let mut view = *v;
        if model {
            let n = self.scene.assets[self.asset].size as f32;
            view.center = [n * 0.5; 3];
            view.zoom = (view.zoom * 64. / n).min(40.);
        }
        let mut draw;
        if let Some(g) = &self.game {
            let w = g.world();
            let dt = ui.input(|i| i.unstable_dt.min(0.1));
            for i in 0..3 {
                let delta = w.camera[i] - v.center[i];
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
            for e in w.entities.values() {
                let pos = w.visible_position(e, self.elapsed as f32, self.snap_motion);
                self.gpu.add(&mut draw, &e.cells, pos, false, w.dynamic(e));
            }
        } else {
            draw = self.gpu.begin(view);
            if model {
                self.gpu
                    .add(&mut draw, &self.cache[self.asset], [0.; 3], false, false);
            } else {
                for (i, o) in self.scene.objects.iter().enumerate() {
                    self.gpu.add(
                        &mut draw,
                        &self.cache[o.asset],
                        o.at.map(|v| v as f32),
                        self.selected == Some(i),
                        o.dynamic,
                    );
                }
            }
        }
        ui.painter()
            .rect_filled(rect, 0., Color32::from_rgb(32, 40, 61));
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(rect, draw));
        if let Some(g) = &self.game {
            let painter = ui.painter().with_clip_rect(rect);
            for glyph in g.hud() {
                let [r, g, b] = glyph.rgb;
                painter.text(
                    rect.min + vec2(glyph.x as f32, glyph.y as f32) * scale,
                    Align2::LEFT_TOP,
                    glyph.ch,
                    FontId::monospace(14. * scale),
                    Color32::from_rgb(r, g, b),
                );
            }
        }
        if playing || model {
            return;
        }
        if let Some(cursor) = response.hover_pos() {
            let p = (cursor - rect.min) / scale;
            if self.stamp {
                let mut at = view
                    .plane(p.x, p.y, self.plane as f32)
                    .map(|v| ((v / self.snap as f32).floor() * self.snap as f32) as i32);
                at[1] = self.plane;
                let n = self.scene.assets[self.asset].size as f32;
                let project = |x: f32, z: f32| {
                    let [u, v, _] =
                        view.project([at[0] as f32 + x, self.plane as f32, at[2] as f32 + z]);
                    rect.min + vec2(u, v) * scale
                };
                ui.painter().with_clip_rect(rect).add(Shape::convex_polygon(
                    vec![
                        project(0., 0.),
                        project(n, 0.),
                        project(n, n),
                        project(0., n),
                    ],
                    Color32::from_rgba_unmultiplied(80, 225, 184, 52),
                    (1., TEAL),
                ));
                ui.monospace(format!("Place at {at:?}"));
                if response.clicked()
                    && !self
                        .scene
                        .objects
                        .iter()
                        .any(|o| o.at == at && o.asset == self.asset)
                {
                    self.selected = Some(self.scene.objects.len());
                    self.scene.objects.push(Placement {
                        asset: self.asset,
                        at,
                        dynamic: self.dynamic,
                        join: self.scene.assets[self.asset].join,
                    });
                }
            } else if response.clicked() {
                let i = (p.y as usize).min(H - 1) * W + (p.x as usize).min(W - 1);
                let mut frame = Frame::new(view);
                for (j, o) in self.scene.objects.iter().enumerate() {
                    frame.draw(&self.cache[o.asset], o.at.map(|v| v as f32), j + 1, false);
                }
                self.selected = frame.ids[i].checked_sub(1);
            }
        }
    }
    pub fn ui(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F8)) {
            if self.playing() {
                self.stop()
            } else if let Err(e) = self.start() {
                self.status = e.to_string();
            }
        }
        if let Err(e) = self.advance() {
            self.stop();
            self.status = format!("Script error  /  {e}");
        }
        TopBottomPanel::top("tools").show(ctx, |ui| {
            ui.add_space(6.);
            self.bar(ui);
            ui.add_space(5.);
        });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(TEAL, "192 × 112 × 192");
                ui.separator();
                ui.label(format!(
                    "{} assets    {} placements",
                    self.scene.assets.len(),
                    self.scene.objects.len()
                ));
                ui.separator();
                ui.label(&self.status);
            });
        });
        if !self.playing() {
            SidePanel::left("library")
                .default_width(215.)
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.library(ui));
                });
            SidePanel::right("details")
                .default_width(224.)
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                });
        }
        CentralPanel::default().show(ctx, |ui| {
            if self.design && !self.playing() {
                ui.columns(2, |cols| {
                    cols[0].heading("Slice editor");
                    self.slice(&mut cols[0]);
                    cols[1].heading("Preview");
                    self.viewport(&mut cols[1], true);
                    cols[1].label("Right drag to orbit   /   Scroll to zoom");
                });
            } else {
                ui.vertical_centered(|ui| self.viewport(ui, false));
            }
        });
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
        if !self.playing() {
            self.commit(ctx.input(|i| i.pointer.any_down()));
        }
    }
}

#[cfg(test)]
mod tests {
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
