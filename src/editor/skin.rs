use super::*;
pub const BASE: Color32 = Color32::from_rgb(31, 34, 49);
pub const PANEL: Color32 = Color32::from_rgb(43, 46, 65);
pub const TILE: Color32 = Color32::from_rgb(57, 61, 84);
pub const LINE: Color32 = Color32::from_rgb(78, 83, 110);
pub const TEXT: Color32 = Color32::from_rgb(233, 232, 226);
pub const SOFT: Color32 = Color32::from_rgb(170, 179, 207);
pub const GOLD: Color32 = Color32::from_rgb(255, 201, 104);
pub const PINK: Color32 = Color32::from_rgb(252, 134, 135);
pub const BLUE: Color32 = Color32::from_rgb(119, 171, 255);
pub fn theme(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut s = Style::default();
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.));
    s.spacing.item_spacing = vec2(6., 7.);
    s.spacing.button_padding = vec2(9., 5.);
    s.spacing.interact_size.y = 27.;
    s.spacing.slider_width = 82.;
    s.visuals = Visuals::dark();
    let v = &mut s.visuals;
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BASE;
    v.faint_bg_color = TILE;
    v.selection.bg_fill = Color32::from_rgb(55, 102, 105);
    v.selection.stroke = Stroke::new(1_f32, TEAL);
    v.hyperlink_color = TEAL;
    for (w, fill, fg) in [
        (&mut v.widgets.noninteractive, PANEL, TEXT),
        (&mut v.widgets.inactive, TILE, TEXT),
        (&mut v.widgets.hovered, LINE, Color32::WHITE),
        (&mut v.widgets.active, LINE, TEAL),
        (&mut v.widgets.open, LINE, TEAL),
    ] {
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = Stroke::new(1_f32, LINE);
        w.fg_stroke = Stroke::new(1.5_f32, fg);
        w.corner_radius = CornerRadius::same(3);
        w.expansion = 0.;
    }
    ctx.set_style(s);
}
pub fn section(ui: &mut Ui, name: &str) {
    ui.add_space(4.);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(name)
                .font(FontId::monospace(13.))
                .color(SOFT)
                .strong(),
        );
        let pos = ui.cursor().min;
        let y = ui.max_rect().top().max(pos.y) + 8.;
        ui.painter().line_segment(
            [pos2(pos.x + 4., y), pos2(ui.max_rect().right(), y)],
            (1., LINE),
        );
    });
}
pub fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(27., 27.), Sense::hover());
    let p = |x: f32, y: f32| r.min + vec2(x, y);
    for (col, corners) in [
        (GOLD, [(1., 7.), (13., 1.), (25., 7.), (13., 13.)]),
        (TEAL, [(1., 9.), (12., 15.), (12., 27.), (1., 21.)]),
        (BLUE, [(14., 15.), (25., 9.), (25., 21.), (14., 27.)]),
    ] {
        ui.painter().add(Shape::convex_polygon(
            corners.map(|(x, y)| p(x, y)).to_vec(),
            col,
            Stroke::NONE,
        ));
    }
    ui.label(
        RichText::new("VOXAMATIC")
            .font(FontId::monospace(19.))
            .strong()
            .color(TEXT),
    );
}
pub fn action(ui: &mut Ui, label: &str, col: Color32) -> Response {
    ui.add(
        Button::new(RichText::new(label).strong().color(BASE))
            .fill(col)
            .min_size(vec2(84., 30.)),
    )
}
pub fn tab(ui: &mut Ui, active: bool, label: &str) -> Response {
    let r = ui.add(
        Button::new(
            RichText::new(label)
                .color(if active { TEAL } else { SOFT })
                .strong(),
        )
        .fill(if active { TILE } else { BASE })
        .min_size(vec2(69., 30.)),
    );
    if active {
        ui.painter()
            .line_segment([r.rect.left_bottom(), r.rect.right_bottom()], (2., TEAL));
    }
    r
}
pub fn thumbnail(ctx: &Context, cells: &Cells) -> TextureHandle {
    let mut lo = [64; 3];
    let mut hi = [0; 3];
    for p in cells.keys() {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i] + 1);
        }
    }
    let center = std::array::from_fn(|i| (hi[i] + lo[i]) as f32 / 2.);
    let n = (0..3).map(|i| hi[i] - lo[i]).max().unwrap().max(1);
    let mut f = Frame::new(View {
        center,
        zoom: (110. / n as f32).min(16.),
        ..Default::default()
    });
    f.draw(cells, [0.; 3], 1, false);
    let mut image = ColorImage::new([192, 192], Color32::TRANSPARENT);
    for y in 0..192 {
        for x in 0..192 {
            let i = (H / 2 + y - 96) * W + W / 2 + x - 96;
            if f.ids[i] != 0 {
                image.pixels[y * 192 + x] = f.image.pixels[i];
            }
        }
    }
    ctx.load_texture("asset", image, TextureOptions::NEAREST)
}
pub fn swatches(ui: &mut Ui, color: &mut Color) {
    let step = ((ui.available_width() - 15.) / 4.).floor();
    ui.spacing_mut().item_spacing = vec2(5., 5.);
    for row in PALETTE.chunks(4) {
        ui.horizontal(|ui| {
            for &c in row {
                let [r, g, b] = c;
                let (rect, response) = ui.allocate_exact_size(vec2(step, 30.), Sense::click());
                ui.painter()
                    .rect_filled(rect, 2., Color32::from_rgb(r, g, b));
                if *color == c || response.hovered() {
                    ui.painter()
                        .rect_stroke(rect, 2., (2., TEXT), StrokeKind::Inside);
                }
                if response.clicked() {
                    *color = c;
                }
            }
        });
    }
    ui.horizontal(|ui| {
        ui.color_edit_button_srgb(color);
        ui.monospace(format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]));
    });
}
pub fn dock() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(11)
        .stroke((1., BASE))
}
