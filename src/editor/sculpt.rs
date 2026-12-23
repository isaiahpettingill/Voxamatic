use super::{tools::Canvas, *};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Brush {
    Paint,
    Add,
    Erase,
    Pick,
    Depth,
    Extrude,
    Fill,
    Replace,
    Line,
    Rectangle,
    Box,
    Sphere,
    Select,
    Lasso,
    Paste,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    cell: Point,
    axis: usize,
    sign: i32,
}
impl Face {
    fn offset(self, amount: i32) -> Point {
        let mut p = self.cell;
        p[self.axis] += amount * self.sign;
        p
    }
}
// Walk the three sets of voxel boundary planes from the camera side.
// Check occupancy only where the ray crosses a plane inside the model.
fn hit(view: View, d: Vec2, n: i32, cells: &Cells) -> Option<Face> {
    let [right, down, eye] = view.basis();
    let origin: [f32; 3] =
        std::array::from_fn(|i| view.center[i] + (right[i] * d.x + down[i] * d.y) / view.zoom);
    let mut result = None;
    let mut best = f32::NEG_INFINITY;
    for axis in 0..3 {
        if eye[axis].abs() < 1e-5 {
            continue;
        }
        let sign = if eye[axis] > 0. { 1 } else { -1 };
        for k in 0..n {
            let plane = if sign > 0 { n - k } else { k };
            let t = (plane as f32 - origin[axis]) / eye[axis];
            if t <= best {
                break;
            }
            let mut p = std::array::from_fn(|i| (origin[i] + eye[i] * (t - 0.0001)).floor() as i32);
            p[axis] = plane - i32::from(sign > 0);
            if cells.contains_key(&p) {
                best = t;
                result = Some(Face {
                    cell: p,
                    axis,
                    sign,
                });
                break;
            }
        }
    }
    result
}
fn patch(cells: &Cells, start: Face, single: bool, exposed: bool) -> Vec<(Point, Color)> {
    let mut stack = vec![start.cell];
    let mut visited = HashSet::new();
    let mut out = vec![];
    while let Some(cell) = stack.pop() {
        if !visited.insert(cell) {
            continue;
        }
        let Some(&color) = cells.get(&cell) else {
            continue;
        };
        if exposed && cells.contains_key(&Face { cell, ..start }.offset(1)) {
            continue;
        }
        out.push((cell, color));
        if single {
            break;
        }
        for i in 0..3 {
            if i != start.axis {
                for dir in [-1, 1] {
                    let mut q = cell;
                    q[i] += dir;
                    stack.push(q);
                }
            }
        }
    }
    out
}
pub(super) struct Pull {
    asset: usize,
    face: Face,
    start: Pos2,
    dir: Vec2,
    base: Arc<Cells>,
    original: Vec<(Point, Color)>,
    region: Vec<(Point, Color)>,
    amount: i32,
}
impl Pull {
    pub(super) fn cancel(self, scene: &mut Scene) {
        if let Some(a) = scene.assets.get_mut(self.asset) {
            a.paint = self.original;
        }
    }
    fn apply(&mut self, a: &mut Asset, amount: i32) {
        if amount == self.amount {
            return;
        }
        self.amount = amount;
        a.paint.clone_from(&self.original);
        for &(cell, color) in &self.region {
            let face = Face { cell, ..self.face };
            for k in 1..=amount {
                let p = face.offset(k);
                if !inside(p, a.size) || self.base.contains_key(&p) {
                    break;
                }
                a.paint.push((p, color));
            }
        }
    }
}
impl Canvas {
    fn highlight(&self, f: Face, col: Color32) {
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[u, v]| {
            let mut p = f.cell;
            p[f.axis] += i32::from(f.sign > 0);
            p[(f.axis + 1) % 3] += u;
            p[(f.axis + 2) % 3] += v;
            self.project(p.map(|x| x as f32))
        });
        self.painter.add(Shape::convex_polygon(
            corners.to_vec(),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 52),
            (1., col),
        ));
    }
}
impl Studio {
    pub(super) fn thickness(&self, p: Point) -> i32 {
        let cells = &self.cache[self.asset];
        let Some(c) = cells.get(&p) else {
            return 0;
        };
        let mut count = 1;
        for sign in [-1, 1] {
            if self.alignment != 0 && sign != self.alignment {
                continue;
            }
            let f = Face {
                cell: p,
                axis: self.axis,
                sign,
            };
            count += (1..)
                .take_while(|&k| cells.get(&f.offset(k)) == Some(c))
                .count() as i32;
        }
        count
    }
    pub(super) fn edit_slice(&mut self, p: Point, erase: bool, single: bool) {
        let tool = if erase { Brush::Erase } else { self.brush };
        if !matches!(tool, Brush::Pick | Brush::Depth | Brush::Extrude) {
            self.paint_points(p, tool);
            return;
        }
        let a = &mut self.scene.assets[self.asset];
        let cells = &self.cache[self.asset];
        match tool {
            Brush::Pick => {
                if let Some(c) = cells.get(&p) {
                    self.color = *c;
                    self.brush = Brush::Paint;
                }
            }

            _ => {
                let f = Face {
                    cell: p,
                    axis: self.axis,
                    sign: 1,
                };
                let depth = self.depth.clamp(1, a.size);
                let (back, front) = match self.alignment {
                    -1 => (depth, 0),
                    0 => (depth / 2, depth - depth / 2),
                    _ => (0, depth),
                };
                if tool == Brush::Depth {
                    // Set the total thickness of this same-color run, retaining
                    // gaps, unrelated colors and any underlying linked geometry.
                    let color = cells.get(&p).copied().unwrap_or(self.color);
                    if !cells.contains_key(&p) {
                        a.brush(p, Some(color));
                    }
                    let mut trim = HashSet::new();
                    for (sign, count) in [(-1, back), (1, front)] {
                        if count == 0 && self.alignment != 0 {
                            continue;
                        }
                        let extra = if self.alignment == 0 && sign < 0 {
                            count
                        } else {
                            count - 1
                        };
                        let mut old = true;
                        for k in 1..a.size {
                            let q = f.offset(k * sign);
                            if !inside(q, a.size) {
                                break;
                            }
                            match cells.get(&q) {
                                Some(&c) if c != color => break,
                                Some(_) if !old => break,
                                Some(_) if k > extra => {
                                    trim.insert(q);
                                }
                                Some(_) => {}
                                None if k <= extra => {
                                    old = false;
                                    a.paint.push((q, color));
                                }
                                None => break,
                            }
                        }
                    }
                    if !trim.is_empty() {
                        a.paint.retain(|(q, _)| !trim.contains(q));
                    }
                } else {
                    for (cell, color) in patch(cells, f, single, false) {
                        for (sign, count) in [(-1, back), (1, front)] {
                            for k in 1..=count {
                                let q = Face { cell, ..f }.offset(sign * k);
                                if !inside(q, a.size) || cells.contains_key(&q) {
                                    break;
                                }
                                a.paint.push((q, color));
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn sculpt(&mut self, canvas: &Canvas, res: &Response, ui: &Ui) {
        let n = self.scene.assets[self.asset].size;
        let cells = &self.cache[self.asset];
        let (pressed, down, single) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.shift || self.drawing.single,
            )
        });
        if let Some(pull) = &mut self.pull {
            if pull.asset != self.asset || self.brush != Brush::Extrude {
                self.pull = None;
                return;
            }
            if let Some(pos) = res.interact_pointer_pos() {
                let delta = pos
                    - pull.start
                    - if self.touch.enabled && self.drawing.offset {
                        vec2(0., 44.)
                    } else {
                        Vec2::ZERO
                    };
                let amount = if delta.length() < 3. {
                    self.depth
                } else {
                    (delta.dot(pull.dir) / pull.dir.length_sq()).round() as i32
                };
                let available = if pull.face.sign > 0 {
                    n - 1 - pull.face.cell[pull.face.axis]
                } else {
                    pull.face.cell[pull.face.axis]
                };
                pull.apply(
                    &mut self.scene.assets[self.asset],
                    amount.clamp(0, available),
                );
            }
            for &(cell, _) in &pull.region {
                let face = Face { cell, ..pull.face };
                let end = (1..=pull.amount)
                    .take_while(|&k| !pull.base.contains_key(&face.offset(k)))
                    .last()
                    .unwrap_or(0);
                canvas.highlight(
                    Face {
                        cell: face.offset(end),
                        ..face
                    },
                    TEAL,
                );
            }
            canvas.painter.text(
                canvas.rect.left_top() + vec2(10., 10.),
                Align2::LEFT_TOP,
                format!("Extrude  {} voxels", pull.amount),
                FontId::monospace(14.),
                TEAL,
            );
            if !down {
                self.pull = None;
            }
            return;
        }
        let Some(pos) = res.hover_pos().or_else(|| res.interact_pointer_pos()) else {
            return;
        };
        let pos = if self.touch.enabled && self.drawing.offset {
            pos - vec2(0., 44.)
        } else {
            pos
        };
        if self.touch.enabled && down {
            canvas.painter.circle_stroke(pos, 10., (2., TEAL));
        }
        let d = (pos - canvas.rect.center()) / canvas.scale;
        let face = hit(canvas.view, d, n, cells);
        let Some(f) = face else {
            // A slice is also a work plane for starting an empty model.
            if !matches!(self.brush, Brush::Add | Brush::Paint | Brush::Depth) {
                return;
            }
            let [r, b, e] = canvas.view.basis();
            if e[self.axis].abs() < 0.01 {
                return;
            }
            let o: [f32; 3] = std::array::from_fn(|i| {
                canvas.view.center[i] + (r[i] * d.x + b[i] * d.y) / canvas.view.zoom
            });
            let t = (self.layer as f32 + 0.5 - o[self.axis]) / e[self.axis];
            let p = std::array::from_fn(|i| (o[i] + t * e[i]).floor() as i32);
            if inside(p, n) {
                canvas.bounds(p, 1, TEAL);
                if res.clicked()
                    || (matches!(self.brush, Brush::Paint | Brush::Add | Brush::Depth)
                        && res.dragged_by(PointerButton::Primary))
                {
                    self.edit_slice(p, false, true);
                }
            }
            return;
        };
        let erase = res.secondary_clicked() || self.brush == Brush::Erase;
        let add = self.brush == Brush::Add && !erase;
        let target = if add { f.offset(1) } else { f.cell };
        let valid = inside(target, n);
        canvas.highlight(f, if erase || !valid { PINK } else { TEAL });
        if add && valid {
            canvas.bounds(target, 1, TEAL);
        }
        canvas.painter.text(
            canvas.rect.left_bottom() + vec2(10., -10.),
            Align2::LEFT_BOTTOM,
            format!(
                "{target:?}   {}{}",
                if f.sign > 0 { "+" } else { "-" },
                ["X", "Y", "Z"][f.axis]
            ),
            FontId::monospace(13.),
            TEXT,
        );
        if !valid {
            return;
        }
        if self.brush == Brush::Extrude && !erase {
            if !inside(f.offset(1), n) {
                canvas.highlight(f, PINK);
                canvas.painter.text(
                    canvas.rect.left_top() + vec2(10., 10.),
                    Align2::LEFT_TOP,
                    "At model edge",
                    FontId::monospace(14.),
                    PINK,
                );
                return;
            }
            let region = patch(cells, f, single, true);
            for &(cell, _) in &region {
                canvas.highlight(Face { cell, ..f }, GOLD);
            }
            let [r, b, _] = canvas.view.basis();
            let mut dir =
                vec2(r[f.axis], b[f.axis]) * f.sign as f32 * canvas.view.zoom * canvas.scale;
            if dir.length() < 2. {
                dir = vec2(0., -10.);
            }
            canvas
                .painter
                .arrow(pos, dir.normalized() * 34., (2., TEAL));
            if (pressed && res.is_pointer_button_down_on()) || res.clicked() {
                let a = &mut self.scene.assets[self.asset];
                let mut pull = Pull {
                    asset: self.asset,
                    face: f,
                    start: pos,
                    dir,
                    base: cells.clone(),
                    original: a.paint.clone(),
                    region,
                    amount: 0,
                };
                let available = if f.sign > 0 {
                    n - 1 - f.cell[f.axis]
                } else {
                    f.cell[f.axis]
                };
                pull.apply(a, self.depth.min(available));
                if down {
                    self.pull = Some(pull);
                }
            }
            return;
        }
        if res.clicked()
            || res.secondary_clicked()
            || (res.dragged_by(PointerButton::Primary)
                && matches!(self.brush, Brush::Paint | Brush::Erase))
        {
            self.layer = target[self.axis];
            self.edit_slice(target, erase, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};
    fn studio() -> Studio {
        let mut scene = Scene::sample();
        scene.objects.clear();
        scene.assets = vec![Asset::new("test", 8, false)];
        scene.assets[0].brush([3, 3, 3], Some(PALETTE[4]));
        Studio::from_scene(scene).unwrap()
    }
    #[test]
    fn select_every_face_and_add_in_both_directions() {
        let center = [3.5; 3];
        for (axis, yaw, pitch) in [(0, FRAC_PI_2, 0.), (1, 0., FRAC_PI_2), (2, 0., 0.)] {
            for sign in [-1, 1] {
                let view = View {
                    center,
                    yaw: yaw + if sign < 0 { PI } else { 0. },
                    pitch: pitch * sign as f32,
                    ..Default::default()
                };
                let mut s = studio();
                let face = hit(view, Vec2::ZERO, 8, &s.cache[0]).unwrap();
                assert_eq!(
                    face,
                    Face {
                        cell: [3; 3],
                        axis,
                        sign
                    }
                );
                s.brush = Brush::Add;
                s.edit_slice(face.offset(1), false, false);
                s.commit(false);
                assert_eq!(s.cache[0].len(), 2);
                assert_eq!(
                    hit(view, Vec2::ZERO, 8, &s.cache[0]).unwrap().cell,
                    face.offset(1)
                );
            }
        }
    }
    #[test]
    fn depth_can_shrink_and_slice_extrusion_stops_at_obstacles() {
        let mut s = studio();
        s.axis = 2;
        s.brush = Brush::Depth;
        s.alignment = 0;
        s.depth = 5;
        s.edit_slice([3; 3], false, false);
        s.commit(false);
        assert_eq!(s.cache[0].len(), 5);
        s.depth = 1;
        s.edit_slice([3; 3], false, false);
        s.commit(false);
        assert_eq!(s.cache[0].len(), 1);
        s.scene.assets[0].paint.extend([
            ([4, 3, 3], PALETTE[1]),
            ([4, 3, 5], PALETTE[2]),
            ([6, 3, 3], PALETTE[2]),
        ]);
        s.commit(false);
        s.depth = 6;
        s.alignment = 1;
        s.brush = Brush::Extrude;
        s.edit_slice([3; 3], false, false);
        s.commit(false);
        assert_eq!(s.cache[0][&[3, 3, 7]], PALETTE[4]);
        assert_eq!(s.cache[0][&[4, 3, 4]], PALETTE[1]);
        assert_eq!(s.cache[0][&[4, 3, 5]], PALETTE[2]);
        assert!(!s.cache[0].contains_key(&[4, 3, 6]));
        assert!(!s.cache[0].contains_key(&[6, 3, 4]));
        assert!(s.cache[0].keys().all(|p| inside(*p, 8)));
    }
    #[test]
    fn drag_a_face_then_undo_once() {
        let mut s = studio();
        s.design = true;
        s.brush = Brush::Extrude;
        let ctx = Context::default();
        let frame = |s: &mut Studio, pos, press: Option<bool>| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 436.))),
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(pos));
            if let Some(pressed) = press {
                input.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(egui::Frame::new().inner_margin(10))
                    .show(ctx, |ui| s.viewport(ui, true));
            });
            s.commit(ctx.input(|i| i.pointer.any_down()));
        };
        let mut v = s.model_view;
        v.center = [4.; 3];
        v.zoom = v.zoom * 92. / 8.;
        let [x, y, _] = v.project([3.5, 4., 3.5]);
        let start = pos2(x + 10., y + 10.);
        frame(&mut s, start, None);
        frame(&mut s, start, Some(true));
        let end = start - vec2(0., 3. * v.pitch.cos() * v.zoom);
        frame(&mut s, end, None);
        frame(&mut s, end, Some(false));
        assert_eq!(s.cache[0].len(), 4);
        assert_eq!(s.cache[0][&[3, 6, 3]], PALETTE[4]);
        s.history(true);
        assert_eq!(s.cache[0].len(), 1);
    }
}
