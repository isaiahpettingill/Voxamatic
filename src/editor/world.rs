use super::*;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub(super) struct LayoutTools {
    pub selected: BTreeSet<i32>,
    pub multi: bool,
    pub search: String,
    pub fine: bool,
    pub clone_drag: bool,
    pub paint: bool,
    pub repeat: [usize; 2],
    pub preview: bool,
    pub dragging: bool,
}
impl LayoutTools {
    pub fn controls(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.multi, "Multi-select");
        ui.checkbox(&mut self.fine, "Move one voxel");
        ui.checkbox(&mut self.clone_drag, "Duplicate on drag");
        ui.checkbox(&mut self.paint, "Paint while dragging");
        ui.horizontal(|ui| {
            ui.label("Repeat");
            for (i, label) in ["X ", "Z "].iter().enumerate() {
                ui.add(
                    DragValue::new(&mut self.repeat[i])
                        .range(1..=64)
                        .prefix(*label),
                );
            }
        });
        ui.checkbox(&mut self.preview, "Camera frame");
    }
}
impl Studio {
    pub(super) fn pick_object(&mut self, index: Option<usize>) {
        let w = &mut self.layout;
        if !w.multi || index.is_none() {
            w.selected.clear();
        }
        if let Some(i) = index {
            let o = &self.scene.objects[i];
            if w.multi {
                if let Some(old) = self.selected {
                    w.selected.insert(self.scene.objects[old].info.id);
                }
                if !w.selected.insert(o.info.id) {
                    w.selected.remove(&o.info.id);
                    self.selected = self
                        .scene
                        .objects
                        .iter()
                        .position(|p| w.selected.contains(&p.info.id));
                    return;
                }
            }
            self.asset = o.asset;
        }
        self.selected = index;
    }
    pub(super) fn batch_controls(&mut self, ui: &mut Ui, i: usize) {
        let info = &mut self.scene.objects[i].info;
        ui.add(TextEdit::singleline(&mut info.name).hint_text("Script name"));
        ui.add(TextEdit::singleline(&mut info.group).hint_text("Group"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut info.locked, "Lock");
            ui.checkbox(&mut info.hidden, "Hide in editor");
        });
        let group = info.group.clone();
        if !group.is_empty() && ui.button("Select group").clicked() {
            self.layout.multi = true;
            self.layout.selected = self
                .scene
                .objects
                .iter()
                .filter(|p| p.info.group == group)
                .map(|p| p.info.id)
                .collect();
        }
        if self.layout.multi {
            ui.label(format!("{} selected", self.layout.selected.len().max(1)));
            ui.horizontal_wrapped(|ui| {
                let assign = ui.button("Set group").clicked();
                let turn = ui.button("Turn Y").clicked();
                let flip = ui.button("Flip X").clicked();
                let duplicate = ui.button("Copy set").clicked();
                let mut copies = vec![];
                for (j, o) in self.scene.objects.iter_mut().enumerate() {
                    if o.info.locked || (j != i && !self.layout.selected.contains(&o.info.id)) {
                        continue;
                    }
                    if assign {
                        o.info.group.clone_from(&group);
                    }
                    if turn {
                        o.transform = o.transform.turn(1, 1);
                    }
                    if flip {
                        o.transform = o.transform.flip(0);
                    }
                    if duplicate {
                        let mut copy = o.clone();
                        copy.info.id = 0;
                        copy.info.name.clear();
                        copy.at[0] = copy.at[0].saturating_add(self.snap);
                        copies.push(copy);
                    }
                }
                self.scene.objects.extend(copies);
            });
        }
    }
    pub(super) fn place_pattern(&mut self, at: Point) {
        let mut occupied: HashSet<_> = self
            .scene
            .objects
            .iter()
            .filter(|o| o.asset == self.asset)
            .map(|p| p.at)
            .collect();
        let [nx, nz] = self.layout.repeat;
        for x in 0..nx.max(1) {
            for z in 0..nz.max(1) {
                let pos = [
                    at[0].saturating_add(x as i32 * self.snap),
                    at[1],
                    at[2].saturating_add(z as i32 * self.snap),
                ];
                if occupied.insert(pos) {
                    self.selected = Some(self.scene.objects.len());
                    self.scene.objects.push(Placement {
                        info: Default::default(),
                        transform: self.stamp_transform,
                        asset: self.asset,
                        at: pos,
                        dynamic: self.dynamic,
                        join: self.scene.assets[self.asset].join,
                    });
                }
            }
        }
    }
}
