use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Drawing {
    pub anchor: Option<Point>,
    pub selected: BTreeSet<Point>,
    pub clip: Cells,
    pub path: Vec<Point>,
    pub mirror: [bool; 3],
    pub radius: i32,
    pub single: bool,
    pub onion: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub pinch: bool,
    pub offset: bool,
    pub recent: Vec<Color>,
    pub model: usize,
    pub origin: Point,
}
impl Drawing {
    pub fn reset(&mut self) {
        self.anchor = None;
        self.path.clear();
        self.origin = [0; 3];
        self.selected.clear();
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
    }
    pub fn options(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Mirror");
            for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
                ui.toggle_value(&mut self.mirror[i], *name);
            }
        });
        ui.add(Slider::new(&mut self.radius, 0..=6).text("Brush radius"));
        ui.checkbox(&mut self.single, "Extrude one voxel");
        ui.checkbox(&mut self.onion, "Onion skin");
        ui.checkbox(&mut self.offset, "Aim above finger");
        if ui.button("Reset slice view").clicked() {
            self.pan = Vec2::ZERO;
            self.zoom = 1.;
        }
    }
}

pub(super) const EXTRA: [Brush; 9] = [
    Brush::Fill,
    Brush::Replace,
    Brush::Line,
    Brush::Rectangle,
    Brush::Box,
    Brush::Sphere,
    Brush::Select,
    Brush::Lasso,
    Brush::Paste,
];
fn each(lo: Point, hi: Point, mut visit: impl FnMut(Point)) {
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                visit([x, y, z]);
            }
        }
    }
}
fn polygon(vertices: &[Point], p: Point, axis: usize) -> bool {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut inside = false;
    for (a, b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
        if (a[v] > p[v]) != (b[v] > p[v])
            && (p[u] as f32)
                < a[u] as f32 + (p[v] - a[v]) as f32 * (b[u] - a[u]) as f32 / (b[v] - a[v]) as f32
        {
            inside = !inside;
        }
    }
    inside
}
impl Studio {
    pub(super) fn custom_palette(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Color").clicked() && !self.scene.palette.contains(&self.color) {
                self.scene.palette.push(self.color);
            }
            if ui.button("Unpin").clicked() {
                self.scene.palette.retain(|c| *c != self.color);
            }
            for &c in &self.scene.palette {
                if ui
                    .add_sized(
                        [32., 32.],
                        Button::new("").fill(Color32::from_rgb(c[0], c[1], c[2])),
                    )
                    .clicked()
                {
                    self.color = c;
                }
            }
        });
    }
    pub(super) fn draw_menu(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for b in EXTRA {
                if ui
                    .selectable_label(self.brush == b, format!("{b:?}"))
                    .clicked()
                {
                    self.brush = b;
                    self.full_model = false;
                    self.drawing.anchor = None;
                    self.drawing.path.clear();
                    self.touch.nav = Navigation::Edit;
                    self.touch.slice = true;
                    ui.close_menu();
                }
            }
        });
        self.drawing.options(ui);
        self.selection_controls(ui);
    }
    pub(super) fn selection_controls(&mut self, ui: &mut Ui) {
        let d = &mut self.drawing;
        if d.path.len() >= 3 && ui.button("Close lasso").clicked() {
            let n = self.scene.assets[self.asset].size;
            d.selected.clear();
            let mut lo = [0; 3];
            let mut hi = [n - 1; 3];
            lo[self.axis] = self.layer;
            hi[self.axis] = self.layer;
            each(lo, hi, |p| {
                if polygon(&d.path, p, self.axis) {
                    d.selected.insert(p);
                }
            });
            d.path.clear();
            self.brush = Brush::Select;
        }
        if d.anchor.is_some() && ui.button("Cancel first point").clicked() {
            d.anchor = None;
        }
        if d.selected.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let copy = ui.button("Copy").clicked();
            let cut = ui.button("Cut").clicked();
            if copy || cut {
                let min: Point =
                    std::array::from_fn(|i| d.selected.iter().map(|p| p[i]).min().unwrap());
                d.clip = d
                    .selected
                    .iter()
                    .filter_map(|p| {
                        self.cache[self.asset]
                            .get(p)
                            .map(|c| (std::array::from_fn(|i| p[i] - min[i]), *c))
                    })
                    .collect();
                if cut {
                    self.scene.assets[self.asset]
                        .paint
                        .retain(|(p, _)| !d.selected.contains(p));
                }
                self.brush = Brush::Paste;
                d.selected.clear();
                ui.close_menu();
            }
            if ui.button("Clear selection").clicked() {
                d.selected.clear();
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (axis, key) in ["X", "Y", "Z"].iter().enumerate() {
                for delta in [-1, 1] {
                    if ui.button(format!("{key}{delta:+}")).clicked() {
                        let a = &mut self.scene.assets[self.asset];
                        let shift = |mut p: Point| {
                            p[axis] += delta;
                            p
                        };
                        if d.selected.iter().all(|p| inside(shift(*p), a.size)) {
                            let mut map: Cells = a.paint.iter().copied().collect();
                            let moved: Vec<_> = d
                                .selected
                                .iter()
                                .filter_map(|p| map.remove(p).map(|c| (shift(*p), c)))
                                .collect();
                            map.extend(moved);
                            a.paint = map.into_iter().collect();
                            d.selected = d.selected.iter().copied().map(shift).collect();
                            if axis == self.axis {
                                self.layer = (self.layer + delta).clamp(0, a.size - 1);
                            }
                        }
                    }
                }
            }
        });
    }
    pub(super) fn paint_points(&mut self, p: Point, tool: Brush) {
        let d = &mut self.drawing;
        let a = &mut self.scene.assets[self.asset];
        let n = a.size;
        let cells = &self.cache[self.asset];
        let mut points = BTreeSet::new();
        let axis = self.axis;
        match tool {
            Brush::Paste => {
                if d.clip.is_empty() {
                    self.status = "Copy or cut a selection first".into();
                    return;
                }
                let target = |q: &Point| std::array::from_fn(|i| p[i] + q[i]);
                if d.clip.keys().any(|q| !inside(target(q), n)) {
                    self.status = "Paste would cross the model edge".into();
                    return;
                }
                let mut map: Cells = a.paint.iter().copied().collect();
                map.extend(d.clip.iter().map(|(q, c)| (target(q), *c)));
                a.paint = map.into_iter().collect();
                return;
            }
            Brush::Lasso => {
                if d.path.last() != Some(&p) {
                    d.path.push(p);
                }
                return;
            }
            Brush::Replace => {
                let Some(from) = cells.get(&p) else { return };
                points.extend(cells.iter().filter_map(|(q, c)| (c == from).then_some(*q)));
            }
            Brush::Fill => {
                let mut todo = vec![p];
                while let Some(q) = todo.pop() {
                    if !inside(q, n) || cells.get(&p) != cells.get(&q) || !points.insert(q) {
                        continue;
                    }
                    for i in 0..3 {
                        if i != axis {
                            for k in [-1, 1] {
                                let mut r = q;
                                r[i] += k;
                                todo.push(r);
                            }
                        }
                    }
                }
            }
            Brush::Paint | Brush::Add | Brush::Erase => {
                let r = d.radius;
                each([0; 3], [r * 2; 3], |q| {
                    let mut b = std::array::from_fn(|i| p[i] + q[i] - r);
                    b[axis] = p[axis];
                    if inside(b, n) {
                        points.insert(b);
                    }
                });
            }
            _ => {
                let Some(start) = d.anchor.take() else {
                    d.anchor = Some(p);
                    return;
                };
                let mut lo: Point = std::array::from_fn(|i| p[i].min(start[i]));
                let mut hi: Point = std::array::from_fn(|i| p[i].max(start[i]));
                match tool {
                    Brush::Line => {
                        let len = (0..3).map(|i| hi[i] - lo[i]).max().unwrap().max(1);
                        for k in 0..=len {
                            points.insert(std::array::from_fn(|i| {
                                start[i]
                                    + ((p[i] - start[i]) as f32 * k as f32 / len as f32).round()
                                        as i32
                            }));
                        }
                    }
                    Brush::Select => {
                        d.selected.clear();
                        each(lo, hi, |q| {
                            d.selected.insert(q);
                        });
                        return;
                    }
                    Brush::Sphere => {
                        let dist = |q: Point| (0..3).map(|i| (q[i] - start[i]).pow(2)).sum::<i32>();
                        let radius = dist(p);
                        each([0; 3], [n - 1; 3], |q| {
                            if dist(q) <= radius {
                                points.insert(q);
                            }
                        });
                    }
                    _ => {
                        if tool == Brush::Rectangle {
                            lo[axis] = p[axis];
                            hi[axis] = p[axis];
                        }
                        each(lo, hi, |q| {
                            points.insert(q);
                        });
                    }
                }
            }
        }
        for i in 0..3 {
            if d.mirror[i] {
                let flipped: Vec<_> = points
                    .iter()
                    .map(|&q| {
                        let mut q = q;
                        q[i] = n - 1 - q[i];
                        q
                    })
                    .collect();
                points.extend(flipped);
            }
        }
        if tool != Brush::Erase && d.recent.first() != Some(&self.color) {
            d.recent.retain(|c| *c != self.color);
            d.recent.insert(0, self.color);
            d.recent.truncate(8);
        }
        a.paint.retain(|(q, _)| !points.contains(q));
        if tool != Brush::Erase {
            a.paint.extend(points.into_iter().map(|q| (q, self.color)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn editor() -> Studio {
        let mut scene = Scene::snake();
        scene.assets[0].paint.clear();
        Studio::from_scene(scene).unwrap()
    }
    #[test]
    fn mirror_fill_and_undo() {
        let mut s = editor();
        s.drawing.mirror = [true, false, true];
        s.paint_points([1, 3, 1], Brush::Paint);
        s.commit(false);
        assert_eq!(s.cache[0].len(), 4);
        s.drawing.mirror = [false; 3];
        s.color = PALETTE[1];
        s.paint_points([0, 3, 0], Brush::Fill);
        s.commit(false);
        assert_eq!(s.cache[0].len(), 64);
        assert_ne!(s.cache[0][&[6, 3, 6]], s.color);
        s.history(true);
        assert_eq!(s.cache[0].len(), 4);
    }
    #[test]
    fn solid_box_and_sphere_clip_to_model() {
        let mut s = editor();
        s.paint_points([0; 3], Brush::Box);
        s.paint_points([1; 3], Brush::Box);
        assert_eq!(s.scene.assets[0].paint.len(), 8);
        s.paint_points([7; 3], Brush::Sphere);
        s.paint_points([7, 6, 7], Brush::Sphere);
        assert_eq!(s.scene.assets[0].paint.len(), 12);
        assert!(s.scene.compile().is_ok());
    }
    #[test]
    fn repeat_skips_existing_tiles() {
        let mut s = editor();
        let before = s.scene.objects.len();
        s.layout.repeat = [3, 2];
        s.place_pattern([900, 0, 900]);
        s.place_pattern([900, 0, 900]);
        s.commit(false);
        assert_eq!(s.scene.objects.len(), before + 6);
        s.history(true);
        assert_eq!(s.scene.objects.len(), before);
    }
}
