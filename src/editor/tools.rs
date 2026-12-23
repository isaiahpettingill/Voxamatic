use super::*;

pub(super) struct Canvas {
    pub painter: Painter,
    pub rect: Rect,
    pub scale: f32,
    pub view: View,
}
impl Canvas {
    pub(super) fn project(&self, p: [f32; 3]) -> Pos2 {
        let [x, y, _] = self.view.project(p);
        self.rect.center() + vec2(x - W as f32 / 2., y - H as f32 / 2.) * self.scale
    }
    pub fn grid(&self, y: i32, snap: i32) {
        let mut spacing = snap as f32;
        while spacing * self.scale * self.view.zoom < 14. {
            spacing *= 2.;
        }
        let radius = 96.;
        for axis in [0, 2] {
            let mut p = self.view.center;
            p[1] = y as f32;
            let first = ((p[axis] - radius) / spacing).ceil() as i32;
            let last = ((p[axis] + radius) / spacing).floor() as i32;
            for i in first..=last {
                p[axis] = i as f32 * spacing;
                p[2 - axis] = self.view.center[2 - axis] - radius;
                let start = self.project(p);
                p[2 - axis] += 2. * radius;
                let color = if i == 0 {
                    if axis == 0 {
                        BLUE
                    } else {
                        PINK
                    }
                } else if i % 4 == 0 {
                    LINE
                } else {
                    TILE
                };
                self.painter
                    .line_segment([start, self.project(p)], (1., color.gamma_multiply(0.68)));
            }
        }
    }
    pub fn bounds(&self, at: Point, n: i32, col: Color32) {
        let corner = |bits: usize| {
            self.project(std::array::from_fn(|i| {
                at[i] as f32 + if bits & (1 << i) != 0 { n as f32 } else { 0. }
            }))
        };
        for b in 0..8 {
            for axis in [1, 2, 4] {
                if b & axis == 0 {
                    self.painter
                        .line_segment([corner(b), corner(b | axis)], (1.25, col));
                }
            }
        }
    }
    pub fn slice(&self, n: i32, axis: usize, layer: i32) {
        let corners = [[0, 0], [n, 0], [n, n], [0, n]].map(|[u, v]| {
            let mut point = [0.; 3];
            point[axis] = layer as f32 + 0.5;
            point[(axis + 1) % 3] = u as f32;
            point[(axis + 2) % 3] = v as f32;
            self.project(point)
        });
        self.painter.add(Shape::convex_polygon(
            corners.to_vec(),
            Color32::from_rgba_unmultiplied(97, 224, 194, 21),
            (1.5, TEAL),
        ));
    }
    fn directions(&self) -> [Vec2; 3] {
        let [r, d, _] = self.view.basis();
        std::array::from_fn(|i| vec2(r[i], d[i]) * self.scale * self.view.zoom)
    }
    pub fn axes(&self, center: Pos2, length: f32, cursor: Option<Pos2>) -> Option<usize> {
        let mut hover = None;
        for (i, (label, col)) in [("X", PINK), ("Y", TEAL), ("Z", BLUE)]
            .into_iter()
            .enumerate()
        {
            let dir = self.directions()[i].normalized();
            let tip = center + dir * length;
            let hot = cursor.is_some_and(|p| {
                let d = p - center;
                d.dot(dir) > 12. && p.distance(center + dir * d.dot(dir).min(length)) < 12.
            });
            if hot {
                hover = Some(i);
            }
            let col = if hot { TEXT } else { col };
            self.painter.line_segment([center, tip], (5., BASE));
            self.painter.line_segment([center, tip], (2.5, col));
            self.painter.circle(tip, 10., col, (1.5, BASE));
            self.painter.text(
                tip,
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(13.),
                BASE,
            );
        }
        self.painter.circle(center, 4., TEXT, (1., BASE));
        hover
    }
    pub fn transform(&self, studio: &mut Studio, res: &Response, ui: &Ui) {
        if !ui.input(|i| i.pointer.primary_down()) {
            studio.drag = None;
        }
        let Some(mut i) = studio.selected else { return };
        let o = &mut studio.scene.objects[i];
        let size = studio.scene.assets[o.asset].size;
        let center = self.project(o.at.map(|v| v as f32 + size as f32 / 2.));
        self.bounds(o.at, size, GOLD);
        if o.info.locked || o.info.hidden {
            return;
        }
        let hot = self.axes(center, 66., res.hover_pos());
        if hot.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if res.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            if let (Some(axis), Some(pos)) = (hot, res.interact_pointer_pos()) {
                let at = o.at;
                if studio.layout.clone_drag || ui.input(|i| i.modifiers.alt) {
                    let mut copy = o.clone();
                    copy.info.id = 0;
                    copy.info.name.clear();
                    i = studio.scene.objects.len();
                    studio.scene.objects.push(copy);
                    studio.selected = Some(i);
                    studio.layout.selected.clear();
                }
                studio.drag = Some((axis, at, pos));
            }
        }
        if let (Some((axis, at, start)), Some(pos)) = (studio.drag, res.interact_pointer_pos()) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let dir = self.directions()[axis];
            let step = if studio.layout.fine || ui.input(|i| i.modifiers.shift) {
                1.
            } else {
                studio.snap as f32
            };
            let units = (pos - start).dot(dir) / dir.length_sq().max(0.01);
            let dest = at[axis].saturating_add(((units / step).round() * step) as i32);
            let diff = dest.saturating_sub(studio.scene.objects[i].at[axis]);
            for (index, o) in studio.scene.objects.iter_mut().enumerate() {
                if !o.info.locked
                    && (index == i
                        || (studio.layout.multi && studio.layout.selected.contains(&o.info.id)))
                {
                    o.at[axis] = o.at[axis].saturating_add(diff);
                }
            }
        }
    }
}
