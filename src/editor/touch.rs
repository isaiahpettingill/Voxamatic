use super::*;

#[derive(Default, PartialEq, Copy, Clone)]
pub(super) enum Navigation {
    #[default]
    Edit,
    Orbit,
    Pan,
}
#[derive(Default, PartialEq, Copy, Clone, Hash)]
pub(super) enum Sheet {
    #[default]
    Canvas,
    Assets,
    Details,
    Colors,
    Tools,
    Guide,
    Project,
}
#[derive(Default)]
pub(super) struct Touch {
    pub enabled: bool,
    pub sheet: Sheet,
    pub nav: Navigation,
    pub slice: bool,
    pub surface: bool,
    pub gesture: bool,
}

impl Studio {
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn set_touch(&mut self, enabled: bool) {
        self.touch.enabled = enabled;
    }

    fn touch_header(&mut self, ui: &mut Ui) {
        if self.playing() {
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Stop").color(PINK)).clicked() {
                    self.stop();
                }
                self.play_controls(ui);
            });
            return;
        }
        ui.horizontal(|ui| {
            let current = if self.source.active {
                "Code"
            } else if self.tracker.active {
                "Music"
            } else if self.design {
                "Voxels"
            } else {
                "World"
            };
            ui.menu_button(format!("{current} ..."), |ui| {
                ui.set_min_width(140.);
                for name in ["World", "Voxels", "Code", "Music", "Project"] {
                    if name == "Code" && !self.source.available() {
                        continue;
                    }
                    if ui.selectable_label(name == current, name).clicked() {
                        self.touch.sheet = Sheet::Canvas;
                        self.touch.nav = Navigation::Edit;
                        if name == "Project" {
                            self.touch.sheet = Sheet::Project;
                        } else {
                            self.design = name == "Voxels";
                            self.source.active = name == "Code";
                            self.tracker.active = name == "Music";
                            if !self.tracker.active {
                                self.tracker.stop();
                            }
                        }
                        ui.close_menu();
                    }
                }
            });
            if self.source.active {
                if ui.button("API").clicked() {
                    self.touch.sheet = Sheet::Guide;
                }
            } else {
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
            }
            if ui.button("Save").clicked() {
                self.save();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(RichText::new("▶ Play").color(TEAL).strong())
                    .clicked()
                {
                    self.request(Action::Play);
                }
            });
        });
    }

    fn touch_tools(&mut self, ui: &mut Ui) {
        let mut more = false;
        let t = &mut self.touch;
        let wide = ui.available_width() > 690.;
        ui.horizontal_wrapped(|ui| {
            ui.allocate_ui_with_layout(
                vec2(if wide { 334. } else { ui.available_width() }, 40.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if ui.button("Assets").clicked() {
                        t.sheet = Sheet::Assets;
                    }
                    if ui.button("Details").clicked() {
                        t.sheet = Sheet::Details;
                    }
                    if self.design {
                        ui.selectable_value(&mut t.slice, false, "3D");
                        ui.selectable_value(&mut t.slice, true, "Slice");
                        let [r, g, b] = self.color;
                        if ui
                            .add(
                                Button::new(RichText::new("Color").color(
                                    if 3 * r as u32 + 6 * g as u32 + b as u32 > 1350 {
                                        BASE
                                    } else {
                                        TEXT
                                    },
                                ))
                                .fill(Color32::from_rgb(r, g, b))
                                .stroke((1., TEXT)),
                            )
                            .clicked()
                        {
                            t.sheet = Sheet::Colors;
                        }
                    } else {
                        ui.menu_button("Grid", |ui| {
                            ui.checkbox(&mut self.grid, "Show grid");
                            self.layout.controls(ui);
                            ui.checkbox(&mut t.surface, "Stack on surface");
                            ui.add(
                                DragValue::new(&mut self.snap)
                                    .range(1..=64)
                                    .prefix("Snap  "),
                            );
                            ui.add(DragValue::new(&mut self.plane).prefix("Height  "));
                        });
                    }
                    ui.add(
                        Label::new(RichText::new(&self.scene.assets[self.asset].name).color(GOLD))
                            .truncate(),
                    );
                },
            );
            ui.allocate_ui_with_layout(
                vec2(ui.available_width().max(312.), 40.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if self.design {
                        ui.menu_button(format!("{:?} ...", self.brush), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for b in [
                                    Brush::Paint,
                                    Brush::Add,
                                    Brush::Erase,
                                    Brush::Pick,
                                    Brush::Depth,
                                    Brush::Extrude,
                                ] {
                                    if ui
                                        .selectable_value(&mut self.brush, b, format!("{b:?}"))
                                        .clicked()
                                    {
                                        self.drawing.anchor = None;
                                        self.drawing.path.clear();
                                        t.nav = Navigation::Edit;
                                        ui.close_menu();
                                    }
                                }
                            });
                            if ui.button("Shapes and selection ...").clicked() {
                                more = true;
                                ui.close_menu();
                            }
                            ScrollArea::vertical()
                                .max_height(130.)
                                .show(ui, |ui| self.drawing.options(ui));
                        });
                        if t.slice {
                            if matches!(self.brush, Brush::Depth | Brush::Extrude) {
                                ui.add(
                                    DragValue::new(&mut self.depth)
                                        .range(1..=self.scene.assets[self.asset].size)
                                        .prefix("Depth "),
                                );
                                for (i, label) in [(-1, "−"), (0, "Center"), (1, "+")] {
                                    ui.selectable_value(&mut self.alignment, i, label);
                                }
                            } else {
                                if drawing::EXTRA.contains(&self.brush) {
                                    if ui.button("Options").clicked() {
                                        more = true;
                                    }
                                    ui.label(match self.brush {
                                        Brush::Lasso => "Trace, then close",
                                        Brush::Paste => "Tap to paste",
                                        Brush::Fill | Brush::Replace => "Tap a color",
                                        _ if self.drawing.anchor.is_some() => "Tap end",
                                        _ => "Tap start",
                                    });
                                } else {
                                    ui.label(if self.brush == Brush::Pick {
                                        "Tap to sample a color"
                                    } else {
                                        "Drag to draw on this layer"
                                    });
                                }
                            }
                            return;
                        }
                        ui.selectable_value(&mut t.nav, Navigation::Edit, "Edit");
                    } else {
                        for (stamp, label) in [(false, "Select"), (true, "Place")] {
                            if ui
                                .selectable_label(
                                    t.nav == Navigation::Edit && self.stamp == stamp,
                                    label,
                                )
                                .clicked()
                            {
                                self.stamp = stamp;
                                if stamp {
                                    self.selected = None;
                                }
                                t.nav = Navigation::Edit;
                            }
                        }
                        ui.selectable_value(&mut t.nav, Navigation::Pan, "Pan");
                    }
                    ui.selectable_value(&mut t.nav, Navigation::Orbit, "Orbit");
                    let v = if self.design {
                        &mut self.model_view
                    } else {
                        &mut self.world_view
                    };
                    if ui.add_sized([36., 40.], Button::new("−")).clicked() {
                        v.zoom = (v.zoom / 1.3).max(1.);
                    }
                    if ui.add_sized([36., 40.], Button::new("+")).clicked() {
                        v.zoom = (v.zoom * 1.3).min(12.);
                    }
                    if ui.button("Fit").clicked() {
                        *v = if self.design {
                            View::default()
                        } else {
                            View {
                                center: self.scene.camera.map(|v| v as f32),
                                zoom: 3.95,
                                ..Default::default()
                            }
                        };
                    }
                },
            );
        });
        if more {
            self.touch.sheet = Sheet::Tools;
        }
    }

    fn touch_sheet(&mut self, ui: &mut Ui) {
        let sheet = self.touch.sheet;
        if ui.button("← Back to editor").clicked() {
            self.touch.sheet = Sheet::Canvas;
            return;
        }
        ScrollArea::vertical()
            .id_salt(sheet)
            .show(ui, |ui| match sheet {
                Sheet::Assets => self.library(ui),
                Sheet::Details => {
                    if self.design {
                        ui.checkbox(&mut self.show_slice, "Show slice plane in 3D");
                    }
                    self.inspector(ui)
                }
                Sheet::Guide => self.guide(ui),
                Sheet::Tools => {
                    let before = self.brush;
                    self.draw_menu(ui);
                    if self.brush != before {
                        self.touch.sheet = Sheet::Canvas;
                    }
                }
                Sheet::Colors => {
                    ui.horizontal_wrapped(|ui| {
                        for &c in &self.drawing.recent {
                            if ui
                                .add(Button::new("   ").fill(Color32::from_rgb(c[0], c[1], c[2])))
                                .clicked()
                            {
                                self.color = c;
                            }
                        }
                    });
                    ui.heading("Paint color");
                    self.custom_palette(ui);
                    swatches(ui, &mut self.color);
                }
                Sheet::Project => {
                    #[cfg(target_arch = "wasm32")]
                    if ui.button("Open .vxgame or .ts").clicked() {
                        crate::web::open();
                        self.touch.sheet = Sheet::Canvas;
                    }
                    self.project_controls(ui);
                }
                Sheet::Canvas => {}
            });
    }

    pub(super) fn touch_ui(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(egui::Frame::new().fill(BASE).inner_margin(6))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                ui.spacing_mut().button_padding =
                    vec2(if ui.available_width() < 345. { 4. } else { 6. }, 7.);
                ui.spacing_mut().interact_size.y = 40.;
                self.touch_header(ui);
                if self.playing() {
                    self.viewport(ui, false);
                    return;
                }
                if self.touch.sheet != Sheet::Canvas {
                    if matches!(
                        self.touch.sheet,
                        Sheet::Assets | Sheet::Details | Sheet::Colors | Sheet::Tools
                    ) {
                        // Keep the camera live while adjusting the selected model.
                        if ui.available_width() > 620. {
                            SidePanel::right("mobile-drawer")
                                .exact_width(300.)
                                .resizable(false)
                                .frame(dock())
                                .show_inside(ui, |ui| self.touch_sheet(ui));
                            self.viewport(ui, self.design);
                        } else {
                            let preview = (ui.available_height() * 0.34).min(280.);
                            ui.allocate_ui(vec2(ui.available_width(), preview), |ui| {
                                self.viewport(ui, self.design)
                            });
                            self.touch_sheet(ui);
                        }
                    } else {
                        self.touch_sheet(ui);
                    }
                    return;
                }
                if self.tracker.active {
                    self.tracker.ui(ui, &mut self.scene.score);
                    if self.scene.score != self.last.score {
                        self.tracker.publish(&self.scene.score);
                    }
                } else if self.source.active {
                    self.code_panel(ui);
                } else {
                    let n = self.scene.assets[self.asset].size;
                    self.layer = self.layer.clamp(0, n - 1);
                    self.depth = self.depth.clamp(1, n);
                    self.touch_tools(ui);
                    if self.design && self.touch.slice {
                        if ui.available_width() > 600. {
                            ui.columns(2, |cols| {
                                self.slice(&mut cols[0]);
                                self.viewport(&mut cols[1], true);
                            });
                        } else {
                            self.slice(ui);
                        }
                        if ui.available_height() > 184. {
                            section(ui, "PALETTE");
                            swatches(ui, &mut self.color);
                        }
                    } else {
                        let hint = match self.touch.nav {
                            Navigation::Pan => "Drag to move the view",
                            Navigation::Orbit => "Drag to rotate • Pinch to zoom",
                            _ if self.design && self.brush == Brush::Extrude => {
                                "Drag a face to extend it"
                            }
                            _ if self.design => "Tap a voxel to edit it",
                            _ if self.stamp => "Tap the grid to place a copy",
                            _ => "Tap an object, then open Details",
                        };
                        ui.add(
                            Label::new(
                                RichText::new(
                                    if matches!(
                                        self.status.as_str(),
                                        "Ready" | "Edited" | "Returned to authored scene"
                                    ) {
                                        hint
                                    } else {
                                        &self.status
                                    },
                                )
                                .color(SOFT),
                            )
                            .truncate(),
                        );
                        self.viewport(ui, self.design);
                    }
                }
            });
    }
}
