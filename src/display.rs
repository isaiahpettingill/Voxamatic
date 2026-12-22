// A voxel display independent of the desktop resolution. Each voxel is
// rasterized with the same orthographic cube footprint and a depth test.
use crate::model::*;
use egui::{Color32, ColorImage};
pub const W: usize = 640;
pub const H: usize = 416;
pub const VOLUME: Point = [192, 112, 192];
#[derive(Clone, Copy)]
pub struct View {
    pub center: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            center: [0., 6., 0.],
            yaw: 0.48,
            pitch: 0.55,
            zoom: 3.4,
        }
    }
}
impl View {
    pub(crate) fn basis(&self) -> [[f32; 3]; 3] {
        let (s, c) = self.yaw.sin_cos();
        let (u, v) = self.pitch.sin_cos();
        [[c, 0., -s], [s * u, -v, c * u], [s * v, u, c * v]]
    }
    pub fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let mut q = self.basis().map(|row| {
            (0..3)
                .map(|i| (p[i] - self.center[i]) * row[i])
                .sum::<f32>()
        });
        q[0] = W as f32 / 2. + q[0] * self.zoom;
        q[1] = H as f32 / 2. + q[1] * self.zoom;
        q
    }
    pub fn plane(&self, x: f32, y: f32, height: f32) -> [f32; 3] {
        let [r, d, f] = self.basis();
        let x = (x - W as f32 / 2.) / self.zoom;
        let y = (y - H as f32 / 2.) / self.zoom;
        let z = (height - self.center[1] - d[1] * y) / f[1];
        std::array::from_fn(|i| self.center[i] + r[i] * x + d[i] * y + f[i] * z)
    }
}
struct Sample {
    dx: i32,
    dy: i32,
    face: usize,
}
pub struct Frame {
    pub image: ColorImage,
    pub ids: Vec<usize>,
    depth: Vec<f32>,
    view: View,
    stamp: Vec<Sample>,
}
impl Frame {
    pub fn new(view: View) -> Self {
        let mut image = ColorImage::new([W, H], Color32::BLACK);
        for (y, row) in image.pixels.chunks_mut(W).enumerate() {
            let k = (y * 18 / H) as u8;
            row.fill(Color32::from_rgb(26 + k, 31 + k, 49 + k));
        }
        // Intersect parallel rays with a unit cube to find its visible faces.
        let [r, d, f] = view.basis();
        let mut stamp = vec![];
        let n = view.zoom.ceil() as i32;
        for dy in -n..=n {
            for dx in -n..=n {
                let (mut near, mut far, mut face) = (-1e6f32, 1e6f32, 0);
                for i in 0..3 {
                    let a = (dx as f32 * r[i] + dy as f32 * d[i]) / view.zoom;
                    let b = if f[i].abs() < 1e-6 { 1e-6 } else { f[i] };
                    let t = (0.55 - a) / b;
                    let u = (-0.55 - a) / b;
                    near = near.max(t.min(u));
                    if t.max(u) < far {
                        far = t.max(u);
                        face = i;
                    }
                }
                if near <= far {
                    stamp.push(Sample { dx, dy, face })
                }
            }
        }
        Self {
            image,
            ids: vec![0; W * H],
            depth: vec![f32::NEG_INFINITY; W * H],
            view,
            stamp,
        }
    }
    pub fn draw(&mut self, cells: &Cells, origin: [f32; 3], id: usize, highlight: bool) {
        let base = origin.map(f32::round);
        if (0..3).any(|i| {
            let delta = base[i] - self.view.center[i];
            let half = VOLUME[i] as f32 * 0.5;
            delta >= half || delta + 64. <= -half
        }) {
            return;
        }
        let [r, d, f] = self.view.basis();
        for (p, c) in cells {
            let a: [f32; 3] =
                std::array::from_fn(|i| base[i] - self.view.center[i] + p[i] as f32 + 0.5);
            if (0..3).any(|i| a[i].abs() > VOLUME[i] as f32 * 0.5) {
                continue;
            }
            let dot = |v: [f32; 3]| v[0] * a[0] + v[1] * a[1] + v[2] * a[2];
            let x = (dot(r) * self.view.zoom).round() as i32 + W as i32 / 2;
            let y = (dot(d) * self.view.zoom).round() as i32 + H as i32 / 2;
            let z = dot(f);
            let colors = [166, 255, 211].map(|shade: u16| {
                let [r, g, b] = c.map(|v| (v as u16 * shade / 255) as u8);
                if highlight {
                    Color32::from_rgb(
                        r.saturating_add(24),
                        g.saturating_add(42),
                        b.saturating_add(46),
                    )
                } else {
                    Color32::from_rgb(r, g, b)
                }
            });
            for s in &self.stamp {
                let (u, v) = ((x + s.dx) as usize, (y + s.dy) as usize);
                if u >= W || v >= H {
                    continue;
                }
                let i = v * W + u;
                if z > self.depth[i] {
                    self.depth[i] = z;
                    self.image.pixels[i] = colors[s.face];
                    self.ids[i] = id;
                }
            }
        }
    }
}
