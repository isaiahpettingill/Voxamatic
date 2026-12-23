use super::*;
use crate::tracker::{Note, Patch, Score, Song};
use std::sync::atomic::Ordering;

const COLORS: [Color32; 4] = [TEAL, BLUE, GOLD, PINK];
const LANES: [&str; 4] = ["Pulse A", "Pulse B", "Wave", "Noise"];
const NOTES: [&str; 12] = [
    "C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-",
];
fn pitch(key: u8) -> String {
    format!("{}{}", NOTES[key as usize % 12], key as i32 / 12 - 1)
}

#[derive(Default)]
pub(super) struct Tracker {
    pub active: bool,
    page: usize,
    keys: bool,
    roll: bool,
    synth: crate::audio::Synth,
    output: Option<crate::audio::Output>,
    running: bool,
    song: usize,
    order: usize,
    channel: usize,
    row: usize,
    muted: u16,
    solo: Option<usize>,
    note: Option<Note>,
    clipboard: Option<Note>,
    loop_pattern: bool,
    follow: bool,
}
impl Tracker {
    pub fn new() -> Self {
        Self {
            note: Some(Note {
                key: 60,
                patch: 0,
                ticks: 8,
                level: 9,
            }),
            channel: 5,
            keys: true,
            follow: true,
            ..Default::default()
        }
    }
    pub fn stop(&mut self) {
        self.running = false;
        self.synth.1.play(-1, false);
        self.output = None;
    }
    fn audible(&mut self) {
        if self.output.is_none() {
            self.output = self.synth.open();
        }
    }
    fn audition(&mut self, s: &Score, n: Note) {
        self.audible();
        n.trigger(&self.synth, &s.patches[n.patch], self.channel as i32);
    }
    pub fn publish(&self, s: &Score) {
        if self.loop_pattern {
            let mut preview = s.clone();
            let song = &mut preview.songs[self.song];
            song.order = vec![song.order[self.order]];
            self.synth.1.publish(&preview);
        } else {
            self.synth.1.publish(s);
        }
    }
    fn toggle(&mut self, s: &Score) {
        if self.running {
            self.stop();
            return;
        }
        self.audible();
        self.publish(s);
        self.running = self.output.is_some();
        self.synth.1.play(self.song as i32, true);
    }
    fn select(&mut self, s: &Score, row: usize, ch: usize) {
        self.channel = ch;
        self.row = row;
        let pat = s.songs[self.song].order[self.order];
        if let Some(n) = s.patterns[pat][row][ch] {
            self.note = Some(n);
            self.audition(s, n)
        }
    }
    fn bank(&mut self, ui: &mut Ui, s: &mut Score) {
        section(ui, "SONG");
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("song")
                .width(125.)
                .selected_text(format!("{:02}  {}", self.song, s.songs[self.song].name))
                .show_ui(ui, |ui| {
                    for (i, v) in s.songs.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.song, i, format!("{i:02}  {}", v.name))
                            .clicked()
                        {
                            self.stop();
                            self.order = 0;
                            self.row = 0;
                        }
                    }
                });
            if ui.button("+").on_hover_text("New song").clicked() {
                self.stop();
                self.song = s.songs.len();
                self.order = 0;
                self.row = 0;
                s.songs.push(Song {
                    name: format!("Track {}", self.song + 1),
                    bpm: 120,
                    order: vec![s.patterns.len()],
                });
                s.patterns.push(vec![[None; 16]; 16]);
            }
        });
        let song = &mut s.songs[self.song];
        ui.text_edit_singleline(&mut song.name);
        ui.horizontal(|ui| {
            ui.label("Tempo");
            ui.add(DragValue::new(&mut song.bpm).range(30..=300).suffix(" BPM"));
        });
        section(ui, "ORDER");
        ScrollArea::vertical()
            .id_salt("order")
            .max_height(188.)
            .show(ui, |ui| {
                for (i, id) in song.order.iter().enumerate() {
                    if ui
                        .selectable_label(
                            self.order == i,
                            RichText::new(format!("{i:02}   Pattern {id:02}")).monospace(),
                        )
                        .clicked()
                    {
                        self.order = i;
                        self.row = 0;
                    }
                }
            });
        ui.horizontal(|ui| {
            for (label, delta) in [("Up", -1isize), ("Down", 1)] {
                let to = self.order.saturating_add_signed(delta);
                if ui
                    .add_enabled(
                        to != self.order && to < song.order.len(),
                        Button::new(label),
                    )
                    .clicked()
                {
                    song.order.swap(to, self.order);
                    self.order = to;
                }
            }
            if ui
                .add_enabled(song.order.len() > 1, Button::new("Remove"))
                .clicked()
            {
                song.order.remove(self.order);
                self.order = self.order.min(song.order.len() - 1);
                self.row = 0;
            }
        });
        section(ui, "PATTERNS");
        let pat = song.order[self.order];
        ComboBox::from_id_salt("pattern")
            .width(ui.available_width())
            .selected_text(format!("Pattern {pat:02}"))
            .show_ui(ui, |ui| {
                for i in 0..s.patterns.len() {
                    if ui
                        .selectable_value(&mut song.order[self.order], i, format!("Pattern {i:02}"))
                        .clicked()
                    {
                        self.row = 0;
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in [("+ New", 0), ("Clone", 1), ("Repeat", 2)] {
                if ui.button(label).clicked() {
                    let pat = song.order[self.order];
                    let id = match kind {
                        0 => {
                            s.patterns.push(vec![[None; 16]; s.patterns[pat].len()]);
                            s.patterns.len() - 1
                        }
                        1 => {
                            s.patterns.push(s.patterns[pat].clone());
                            s.patterns.len() - 1
                        }
                        _ => pat,
                    };
                    self.order += 1;
                    song.order.insert(self.order, id);
                    self.row = 0;
                }
            }
        });
        let pattern = &mut s.patterns[song.order[self.order]];
        let mut len = pattern.len();
        if ui
            .add(DragValue::new(&mut len).range(1..=256).suffix(" rows"))
            .on_hover_text("Shortening removes the last rows. Undo restores them.")
            .changed()
        {
            pattern.resize(len, [None; 16]);
            self.row = self.row.min(len - 1);
        }
    }
    fn instrument(&mut self, ui: &mut Ui, s: &mut Score) {
        section(ui, "INSTRUMENT");
        let mut n = self.note.unwrap();
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("instrument")
                .width(150.)
                .selected_text(format!("{:02}  {}", n.patch, s.patches[n.patch].name))
                .show_ui(ui, |ui| {
                    for (i, p) in s.patches.iter().enumerate() {
                        ui.selectable_value(&mut n.patch, i, format!("{i:02}  {}", p.name));
                    }
                });
            if ui
                .button("+")
                .on_hover_text("Duplicate instrument")
                .clicked()
            {
                let mut p = s.patches[n.patch].clone();
                n.patch = s.patches.len();
                p.name = format!("Patch {}", n.patch);
                s.patches.push(p);
            }
        });
        let p = &mut s.patches[n.patch];
        ui.text_edit_singleline(&mut p.name);
        let lane = self.channel % 4;
        ui.colored_label(
            COLORS[lane],
            format!("Chip {}   /   {}", self.channel / 4, LANES[lane]),
        );
        if lane < 2 {
            ui.horizontal(|ui| {
                for (i, text) in ["⅛", "¼", "½", "¾"].iter().enumerate() {
                    ui.selectable_value(&mut p.mode, i as i32, *text)
                        .on_hover_text("Pulse duty");
                }
            });
        } else if lane == 3 {
            ui.horizontal(|ui| {
                for (i, text) in ["Long noise", "Short noise"].iter().enumerate() {
                    if ui.selectable_label(p.mode % 2 == i as i32, *text).clicked() {
                        p.mode = i as i32
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            for (v, t) in [(-1, "Left"), (0, "Center"), (1, "Right")] {
                ui.selectable_value(&mut p.pan, v, t);
            }
        });
        if lane != 2 {
            ui.add(Slider::new(&mut p.envelope, -7..=7).text("Envelope"));
        }
        if lane == 0 {
            ui.add(Slider::new(&mut p.sweep, -7..=7).text("Sweep"));
            ui.add(Slider::new(&mut p.period, 0..=7).text("Period"));
        }
        section(ui, "WAVE RAM   /   32 × 4 BIT");
        let (rect, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 84.), Sense::click_and_drag());
        if res.is_pointer_button_down_on() {
            if let Some(pos) = res.interact_pointer_pos() {
                let x = (((pos.x - rect.left()) * 32. / rect.width()) as usize).min(31);
                p.wave[x] = ((rect.bottom() - pos.y) * 16. / rect.height()).clamp(0., 15.) as u8;
                self.channel = self.channel / 4 * 4 + 2;
            }
        }
        ui.painter().rect_filled(rect, 4., BASE);
        let width = rect.width() / 32.;
        for (i, y) in p.wave.iter().enumerate() {
            let h = 2. + *y as f32 / 15. * (rect.height() - 5.);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    rect.left_bottom() + vec2(width * i as f32, -h),
                    vec2(width - 1., h),
                ),
                1.,
                GOLD,
            );
        }
        ui.horizontal(|ui| {
            for (k, title) in ["Tri", "Saw", "Square"].iter().enumerate() {
                if ui.button(*title).clicked() {
                    p.wave = match k {
                        0 => Patch::default().wave,
                        1 => std::array::from_fn(|i| i as u8 / 2),
                        _ => std::array::from_fn(|i| if i < 16 { 15 } else { 0 }),
                    };
                    self.channel = self.channel / 4 * 4 + 2;
                }
            }
        });
        section(ui, "NOTE");
        ui.horizontal(|ui| {
            ui.label(RichText::new(pitch(n.key)).color(TEAL).strong().monospace());
            ui.add(DragValue::new(&mut n.key).range(0..=127).prefix("MIDI "));
            if ui.button("Hear").clicked() {
                self.audition(s, n);
            }
        });
        ui.add(Slider::new(&mut n.level, 0..=15).text("Level"));
        ui.add(Slider::new(&mut n.ticks, 1..=255).text("Ticks"));
        self.note = Some(n);
        let pat = s.songs[self.song].order[self.order];
        ui.horizontal(|ui| {
            if action(ui, "Write", TEAL).clicked() {
                s.patterns[pat][self.row][self.channel] = Some(n);
                self.audition(s, n);
            }
            if ui.button("Clear").clicked() {
                s.patterns[pat][self.row][self.channel] = None;
            }
        });
    }
}
impl Tracker {
    // Portrait shows one chip. Landscape reserves the right side for note entry.
    fn compact_pattern(&mut self, ui: &mut Ui, s: &mut Score, pattern: usize, head: Option<usize>) {
        let len = s.patterns[pattern].len();
        self.row = self.row.min(len - 1);
        let wide = ui.available_width() > 570.;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.running { "Stop" } else { "Listen" })
                .clicked()
            {
                self.toggle(s);
            }
            ui.toggle_value(&mut self.roll, "Roll");
            ui.toggle_value(&mut self.keys, "Keys");
            ui.menu_button(format!("Chip {}", self.channel / 4 + 1), |ui| {
                for i in 0..4 {
                    if ui
                        .selectable_label(i == self.channel / 4, format!("Chip {}", i + 1))
                        .clicked()
                    {
                        self.channel = i * 4 + self.channel % 4;
                        ui.close_menu();
                    }
                }
                ui.checkbox(&mut self.follow, "Follow");
                if ui
                    .checkbox(&mut self.loop_pattern, "Loop pattern")
                    .changed()
                    && self.running
                {
                    self.publish(s);
                    self.synth.1.play(self.song as i32, true);
                }
                if ui.button("Mute channel").clicked() {
                    self.muted ^= 1 << self.channel;
                }
                if ui.button("Solo channel").clicked() {
                    self.solo = (self.solo != Some(self.channel)).then_some(self.channel);
                }
            });
            if ui.button("Clear").clicked() {
                s.patterns[pattern][self.row][self.channel] = None;
            }
        });
        self.synth.1.mute.store(
            self.solo.map_or(self.muted, |ch| !(1 << ch)),
            Ordering::Release,
        );
        if self.keys {
            let mut keyboard = |ui: &mut Ui| {
                let mut n = self.note.unwrap();
                ui.horizontal(|ui| {
                    if ui.button("Oct −").clicked() {
                        n.key = n.key.saturating_sub(12);
                    }
                    if ui.button("Oct +").clicked() {
                        n.key = (n.key + 12).min(119);
                    }
                    ui.label(format!("{}  #{:02}", pitch(n.key), n.patch));
                });
                self.note = Some(n);
                let base = (n.key / 12 * 12).min(108);
                for row in 0..2 {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 5. * ui.spacing().item_spacing.x) / 6.;
                        for key in base + row * 6..base + row * 6 + 6 {
                            let label = NOTES[(key % 12) as usize];
                            if ui
                                .add_sized(
                                    [w, 38.],
                                    Button::new(label).fill(if key == n.key {
                                        Color32::from_rgb(55, 102, 105)
                                    } else if label.ends_with('#') {
                                        BASE
                                    } else {
                                        TILE
                                    }),
                                )
                                .clicked()
                            {
                                n.key = key;
                                s.patterns[pattern][self.row][self.channel] = Some(n);
                                self.note = Some(n);
                                self.audition(s, n);
                                self.row = (self.row + 1) % len;
                            }
                        }
                    });
                }
            };
            if wide {
                SidePanel::right("entry")
                    .exact_width(272.)
                    .resizable(false)
                    .show_inside(ui, |ui| {
                        ScrollArea::vertical().show(ui, &mut keyboard);
                    });
            } else {
                keyboard(ui);
            }
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 12.) / 4.;
            for (j, label) in LANES.iter().enumerate() {
                let ch = self.channel / 4 * 4 + j;
                if ui
                    .add_sized(
                        [w, 32.],
                        Button::new(RichText::new(*label).color(COLORS[j]))
                            .selected(ch == self.channel),
                    )
                    .clicked()
                {
                    self.channel = ch;
                }
            }
        });
        ScrollArea::vertical()
            .id_salt("touch-notes")
            .auto_shrink([false, false])
            .show_rows(ui, 34., len, |ui, range| {
                for row in range {
                    let (rect, res) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
                    let painter = ui.painter();
                    painter.rect_filled(
                        rect,
                        2.,
                        if head == Some(row) {
                            Color32::from_rgb(44, 84, 85)
                        } else if row == self.row {
                            TILE
                        } else {
                            PANEL
                        },
                    );
                    let cols = if self.roll { 12 } else { 4 };
                    let step = rect.width() / cols as f32;
                    let base = (self.note.unwrap().key / 12 * 12).min(108);
                    for col in 0..cols {
                        let ch = if self.roll {
                            self.channel
                        } else {
                            self.channel / 4 * 4 + col
                        };
                        let cell = Rect::from_min_size(
                            rect.min + vec2(col as f32 * step, 0.),
                            vec2(step - 1., 34.),
                        );
                        let note = s.patterns[pattern][row][ch];
                        if self.roll {
                            let key = base + col as u8;
                            if note.is_some_and(|n| n.key == key) {
                                painter.rect_filled(cell.shrink(2.), 3., COLORS[ch % 4]);
                            } else if NOTES[col].ends_with('#') {
                                painter.rect_filled(cell, 1., BASE);
                            }
                            if row == self.row {
                                painter.text(
                                    cell.center(),
                                    Align2::CENTER_CENTER,
                                    NOTES[col],
                                    FontId::monospace(12.),
                                    TEXT,
                                );
                            }
                        } else {
                            if row == self.row && ch == self.channel {
                                painter.rect_stroke(cell, 2., (2., TEAL), StrokeKind::Inside);
                            }
                            let label = note.map_or("·".to_owned(), |n| {
                                format!("{} {:02}", pitch(n.key), n.patch)
                            });
                            painter.text(
                                cell.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::monospace(12.),
                                COLORS[col],
                            );
                        }
                        if res.clicked()
                            && res.interact_pointer_pos().is_some_and(|p| cell.contains(p))
                        {
                            if self.roll {
                                let key = base + col as u8;
                                let mut n = self.note.unwrap();
                                n.key = key;
                                s.patterns[pattern][row][ch] = if note.is_some_and(|v| v.key == key)
                                {
                                    None
                                } else {
                                    Some(n)
                                };
                            }
                            self.select(s, row, ch);
                        }
                    }
                    if !self.roll {
                        painter.text(
                            rect.left_center(),
                            Align2::LEFT_CENTER,
                            format!("{row:02}"),
                            FontId::monospace(10.),
                            SOFT,
                        );
                    }
                }
            });
    }
    pub fn ui(&mut self, ui: &mut Ui, s: &mut Score) {
        self.song = self.song.min(s.songs.len() - 1);
        self.order = self.order.min(s.songs[self.song].order.len() - 1);
        self.note.as_mut().unwrap().patch = self.note.unwrap().patch.min(s.patches.len() - 1);
        let pattern = s.songs[self.song].order[self.order];
        self.row = self.row.min(s.patterns[pattern].len() - 1);
        let old = (self.song, self.order);
        let pos = self.synth.1.position.load(Ordering::Acquire);
        let mut head = None;
        if self.running {
            ui.ctx().request_repaint();
            if pos > 0 {
                let order = ((pos - 1) >> 16) as usize;
                if self.follow && !self.loop_pattern && order < s.songs[self.song].order.len() {
                    self.order = order;
                }
                if self.loop_pattern || order == self.order {
                    head = Some(((pos - 1) & 65535) as usize);
                }
            }
        }
        let compact = ui.available_width() < 850. || ui.available_height() < 460.;
        if compact {
            ui.horizontal(|ui| {
                for (index, name) in ["Pattern", "Song", "Instrument"].iter().enumerate() {
                    ui.selectable_value(&mut self.page, index, *name);
                }
            });
            if self.page != 0 {
                ScrollArea::vertical().id_salt(self.page).show(ui, |ui| {
                    if self.page == 1 {
                        self.bank(ui, s)
                    } else {
                        self.instrument(ui, s)
                    }
                });
                if self.loop_pattern && self.running && old != (self.song, self.order) {
                    self.publish(s);
                }
                return;
            }
            let pattern = s.songs[self.song].order[self.order];
            self.compact_pattern(ui, s, pattern, head);
            return;
        } else {
            SidePanel::left("song")
                .resizable(false)
                .exact_width(195.)
                .frame(dock())
                .show_inside(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("songs")
                        .show(ui, |ui| self.bank(ui, s));
                });
        }
        let pattern = s.songs[self.song].order[self.order];
        let len = s.patterns[pattern].len();
        self.row = self.row.min(len - 1);
        if !compact {
            SidePanel::right("patch")
                .resizable(false)
                .exact_width(238.)
                .frame(dock())
                .show_inside(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("patches")
                        .show(ui, |ui| self.instrument(ui, s));
                });
        }
        if self.loop_pattern && self.running && old != (self.song, self.order) {
            self.publish(s);
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            if action(
                ui,
                if self.running {
                    "■  Stop"
                } else {
                    "▶  Listen"
                },
                if self.running { PINK } else { TEAL },
            )
            .clicked()
            {
                self.toggle(s);
            }
            if ui
                .checkbox(&mut self.loop_pattern, "Loop pattern")
                .changed()
                && self.running
            {
                self.publish(s);
                self.synth.1.play(self.song as i32, true);
            }
            ui.checkbox(&mut self.follow, "Follow");
            ui.colored_label(GOLD, format!("Pattern {pattern:02}"));
        });
        if !ui.ctx().wants_keyboard_input() {
            for event in ui.input(|i| i.events.clone()) {
                let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                let cell = &mut s.patterns[pattern][self.row][self.channel];
                if modifiers.command {
                    match key {
                        Key::C => self.clipboard = *cell,
                        Key::X => {
                            self.clipboard = cell.take();
                        }
                        Key::V => {
                            if let Some(n) = self.clipboard.filter(|n| n.patch < s.patches.len()) {
                                *cell = Some(n);
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                match key {
                    Key::Space => self.toggle(s),
                    Key::ArrowUp => self.row = self.row.saturating_sub(1),
                    Key::ArrowDown => self.row = (self.row + 1) % len,
                    Key::ArrowLeft => self.channel = (self.channel + 15) % 16,
                    Key::ArrowRight => self.channel = (self.channel + 1) % 16,
                    Key::Delete | Key::Backspace => *cell = None,
                    Key::Minus => {
                        self.note.as_mut().unwrap().key = self.note.unwrap().key.saturating_sub(12)
                    }
                    Key::Equals => {
                        self.note.as_mut().unwrap().key = (self.note.unwrap().key + 12).min(127)
                    }
                    _ => {
                        let keys = [
                            Key::Z,
                            Key::S,
                            Key::X,
                            Key::D,
                            Key::C,
                            Key::V,
                            Key::G,
                            Key::B,
                            Key::H,
                            Key::N,
                            Key::J,
                            Key::M,
                        ];
                        if let Some(k) = keys.iter().position(|&v| v == key) {
                            let mut n = self.note.unwrap();
                            n.key = (n.key / 12 * 12 + k as u8).min(127);
                            *cell = Some(n);
                            self.note = Some(n);
                            self.audition(s, n);
                            self.row = (self.row + 1) % len;
                        }
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            for chip in 0..4 {
                let count = s.patterns[pattern]
                    .iter()
                    .flat_map(|r| &r[chip * 4..chip * 4 + 4])
                    .flatten()
                    .count();
                if tab(
                    ui,
                    self.channel / 4 == chip,
                    &format!("Chip {chip}  ·  {count}"),
                )
                .clicked()
                {
                    self.channel = 4 * chip + self.channel % 4;
                }
            }
        });
        TopBottomPanel::bottom("piano")
            .frame(dock())
            .show_inside(ui, |ui| {
                let mut note = self.note.unwrap();
                let root = (note.key / 12 * 12).min(108);
                let (rect, res) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::click());
                let unit = rect.width() / 7.;
                let mut pick = None;
                for (key, slot) in [
                    (0, 0),
                    (2, 1),
                    (4, 2),
                    (5, 3),
                    (7, 4),
                    (9, 5),
                    (11, 6),
                    (1, 1),
                    (3, 2),
                    (6, 4),
                    (8, 5),
                    (10, 6),
                ] {
                    let black = matches!(key, 1 | 3 | 6 | 8 | 10);
                    let x = rect.left() + unit * slot as f32;
                    let r = if black {
                        Rect::from_min_size(
                            pos2(x - unit * 0.30, rect.top()),
                            vec2(unit * 0.6, 37.),
                        )
                    } else {
                        Rect::from_min_size(pos2(x, rect.top()), vec2(unit - 2., 64.))
                    };
                    let key = root + key;
                    ui.painter().rect_filled(
                        r,
                        3.,
                        if key == note.key {
                            TEAL
                        } else if black {
                            BASE
                        } else {
                            TEXT
                        },
                    );
                    ui.painter().text(
                        r.center_bottom() - vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        pitch(key),
                        FontId::monospace(12.),
                        if black && key != note.key { SOFT } else { BASE },
                    );
                    if res.interact_pointer_pos().is_some_and(|p| r.contains(p)) {
                        pick = Some(key);
                    }
                }
                if let Some(key) = pick {
                    note.key = key;
                    self.note = Some(note);
                    self.audition(s, note);
                    if res.double_clicked() {
                        s.patterns[pattern][self.row][self.channel] = Some(note);
                        self.row = (self.row + 1) % len;
                    }
                }
            });
        let first = self.channel / 4 * 4;
        let w = ((ui.available_width() - 55.) / 4.).floor().max(110.);
        let mut scroll = false;
        ScrollArea::horizontal().show(ui, |ui| {
            ui.set_min_width(w * 4. + 42.);
            ui.spacing_mut().item_spacing = vec2(0., 2.);
            ui.horizontal(|ui| {
                ui.add_space(42.);
                for j in 0..4 {
                    let ch = first + j;
                    ui.allocate_ui_with_layout(
                        vec2(w, 28.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(w);
                            ui.spacing_mut().button_padding.x = 4.;
                            if ui
                                .selectable_label(
                                    ch == self.channel,
                                    RichText::new(LANES[j]).color(COLORS[j]),
                                )
                                .clicked()
                            {
                                self.channel = ch;
                            }
                            if ui
                                .selectable_label(self.muted & (1 << ch) != 0, "M")
                                .on_hover_text("Mute")
                                .clicked()
                            {
                                self.muted ^= 1 << ch;
                            }
                            if ui
                                .selectable_label(self.solo == Some(ch), "S")
                                .on_hover_text("Solo")
                                .clicked()
                            {
                                self.solo = (self.solo != Some(ch)).then_some(ch);
                            }
                        },
                    );
                }
            });
            self.synth.1.mute.store(
                self.solo.map_or(self.muted, |ch| !(1 << ch)),
                Ordering::Release,
            );
            ScrollArea::vertical()
                .id_salt("notes")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (rect, res) = ui
                        .allocate_exact_size(vec2(w * 4. + 42., len as f32 * 25.), Sense::click());
                    if let Some(pos) = res.interact_pointer_pos() {
                        let pt = pos - rect.min;
                        if pt.x >= 42. {
                            let ch = first + (((pt.x - 42.) / w) as usize).min(3);
                            let row = ((pt.y / 25.) as usize).min(len - 1);
                            if res.secondary_clicked() {
                                s.patterns[pattern][row][ch] = None;
                            } else if res.double_clicked() {
                                let n = self.note.unwrap();
                                s.patterns[pattern][row][ch] = Some(n);
                                self.select(s, row, ch);
                            } else if res.clicked() {
                                self.select(s, row, ch);
                            }
                        }
                    }
                    let painter = ui.painter();
                    for (i, notes) in s.patterns[pattern].iter().enumerate() {
                        let top = rect.min + vec2(0., 25. * i as f32);
                        let row = Rect::from_min_size(top, vec2(rect.width(), 24.));
                        let play = head == Some(i);
                        if (self.running && self.follow && play
                            || !self.running
                                && i == self.row
                                && ui.input(|v| !v.keys_down.is_empty()))
                            && !scroll
                        {
                            ui.scroll_to_rect(row, None);
                            scroll = true;
                        }
                        if !ui.is_rect_visible(row) {
                            continue;
                        }
                        painter.rect_filled(
                            row,
                            1.,
                            if play {
                                Color32::from_rgb(44, 84, 85)
                            } else if i % 4 == 0 {
                                TILE
                            } else {
                                PANEL
                            },
                        );
                        painter.text(
                            top + vec2(17., 12.),
                            Align2::CENTER_CENTER,
                            format!("{i:02}"),
                            FontId::monospace(13.),
                            if play { TEAL } else { SOFT },
                        );
                        for j in 0..4 {
                            let ch = first + j;
                            let x = top + vec2(42. + j as f32 * w, 0.);
                            let cell = Rect::from_min_size(x, vec2(w - 1., 24.));
                            if self.channel == ch && self.row == i {
                                painter.rect_stroke(cell, 2., (1.5, TEAL), StrokeKind::Inside);
                            }
                            painter.vline(x.x, row.y_range(), (1., BASE));
                            let (label, col) = match notes[ch] {
                                None => ("···  ·· ·· ··".into(), LINE),
                                Some(n) => (
                                    format!(
                                        "{}  {:02} {:02} {:02}",
                                        pitch(n.key),
                                        n.patch,
                                        n.level,
                                        n.ticks
                                    ),
                                    COLORS[j],
                                ),
                            };
                            painter.text(
                                cell.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::monospace(13.),
                                col,
                            );
                        }
                    }
                });
        });
    }
}
