use crate::{
    display::{View, H, VOLUME, W},
    model::{Cells, Point},
};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
};
use wgpu::*;
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Block {
    low: [f32; 3],
    size: [f32; 3],
    color: [u8; 4],
}
fn merge(cells: &Cells) -> Vec<Block> {
    let mut left: HashSet<Point> = cells.keys().copied().collect();
    let mut blocks = vec![];
    for (&[x, y, z], &[r, g, b]) in cells {
        if !left.contains(&[x, y, z]) {
            continue;
        }
        let same = |p: Point| left.contains(&p) && cells.get(&p) == Some(&[r, g, b]);
        let (mut a, mut j, mut k) = (x + 1, y + 1, z + 1);
        while same([a, y, z]) {
            a += 1
        }
        while (x..a).all(|i| same([i, y, k])) {
            k += 1
        }
        while (x..a).all(|i| (z..k).all(|h| same([i, j, h]))) {
            j += 1
        }
        for i in x..a {
            for m in y..j {
                for h in z..k {
                    left.remove(&[i, m, h]);
                }
            }
        }
        blocks.push(Block {
            low: [x, y, z].map(|v| v as f32),
            size: [a - x, j - y, k - z].map(|v| v as f32),
            color: [r, g, b, 0],
        });
    }
    blocks
}
#[derive(Default)]
pub struct Cache(HashMap<usize, (Weak<Cells>, Vec<Block>)>);
pub struct Draw {
    view: View,
    instances: Vec<Block>,
    uniforms: [[f32; 4]; 3],
    shadows: Vec<u8>,
}
impl Cache {
    pub fn begin(&mut self, view: View) -> Draw {
        self.0.retain(|_, (weak, _)| weak.strong_count() > 0);
        let mut uniforms = [[0.; 4]; 3];
        for (i, v) in view.basis().iter().enumerate() {
            uniforms[i][..3].copy_from_slice(v);
        }
        uniforms[0][3] = view.zoom * 2. / W as f32;
        uniforms[1][3] = view.zoom * 2. / H as f32;
        Draw {
            view,
            instances: vec![],
            uniforms,
            shadows: vec![0; 96 * 96],
        }
    }
    pub fn add(
        &mut self,
        draw: &mut Draw,
        cells: &Arc<Cells>,
        origin: [f32; 3],
        highlight: bool,
        shadow: bool,
    ) {
        let offset: [f32; 3] = std::array::from_fn(|i| origin[i] - draw.view.center[i]);
        if (0..3).any(|i| {
            offset[i] >= VOLUME[i] as f32 * 0.5 || offset[i] + 64. <= -0.5 * VOLUME[i] as f32
        }) {
            return;
        }
        let (_, mesh) = self
            .0
            .entry(Arc::as_ptr(cells) as usize)
            .or_insert_with(|| (Arc::downgrade(cells), merge(cells)));
        'blocks: for mut b in mesh.iter().copied() {
            for i in 0..3 {
                let h = VOLUME[i] as f32 * 0.5;
                let x = offset[i] + b.low[i];
                b.low[i] = x.max(-h);
                b.size[i] = (x + b.size[i]).min(h) - b.low[i];
                if b.size[i] <= 0. {
                    continue 'blocks;
                }
            }
            // Lowest caster per 2x2 column. One byte holds height + 57,
            // with zero reserved for an empty column.
            if shadow {
                let range = |i: usize| {
                    let start = (b.low[i] + 96.) * 0.5;
                    start.floor() as usize..((start + b.size[i] * 0.5).ceil() as usize).min(96)
                };
                let h = (b.low[1].round() + 57.) as u8;
                for z in range(2) {
                    for x in range(0) {
                        let cell = &mut draw.shadows[z * 96 + x];
                        if *cell == 0 || h < *cell {
                            *cell = h
                        }
                    }
                }
            }
            b.color[3] = if highlight { 255 } else { 0 };
            draw.instances.push(b);
        }
    }
}
struct Resources {
    pipeline: RenderPipeline,
    group: BindGroup,
    uniform: Buffer,
    blocks: Buffer,
}
fn buffer(device: &Device, usage: BufferUsages, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("Voxamatic"),
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
pub fn setup(state: &egui_wgpu::RenderState) {
    let d = &state.device;
    let shader = d.create_shader_module(include_wgsl!("voxel.wgsl"));
    let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Voxel surfaces"),
        layout: None,
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[VertexBufferLayout {
                array_stride: 28,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Unorm8x4],
            }],
        },
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(state.target_format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth24Plus,
            depth_write_enabled: true,
            depth_compare: CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let uniform = buffer(d, BufferUsages::UNIFORM, 48 + 96 * 96);
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let blocks = buffer(d, BufferUsages::VERTEX, 65536);
    state.renderer.write().callback_resources.insert(Resources {
        pipeline,
        group,
        uniform,
        blocks,
    });
}
impl CallbackTrait for Draw {
    fn prepare(
        &self,
        d: &Device,
        q: &Queue,
        _: &ScreenDescriptor,
        _: &mut CommandEncoder,
        res: &mut CallbackResources,
    ) -> Vec<CommandBuffer> {
        let r = res.get_mut::<Resources>().unwrap();
        let bytes = bytemuck::cast_slice(&self.instances);
        if bytes.len() as u64 > r.blocks.size() {
            r.blocks = buffer(
                d,
                BufferUsages::VERTEX,
                (bytes.len() as u64).next_power_of_two(),
            );
        }
        q.write_buffer(&r.uniform, 0, bytemuck::cast_slice(&self.uniforms));
        q.write_buffer(&r.uniform, 48, &self.shadows);
        if !bytes.is_empty() {
            q.write_buffer(&r.blocks, 0, bytes);
        }
        vec![]
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        res: &CallbackResources,
    ) {
        let r = res.get::<Resources>().unwrap();
        pass.set_pipeline(&r.pipeline);
        pass.set_bind_group(0, &r.group, &[]);
        pass.set_vertex_buffer(0, r.blocks.slice(..));
        pass.draw(0..18, 0..self.instances.len() as u32);
    }
}
impl Draw {
    pub fn ghost(&mut self, first: usize) {
        for instance in &mut self.instances[first..] {
            instance.color[3] = 64;
        }
    }
    pub fn effects(&mut self, voxels: impl Iterator<Item = crate::effects::Voxel>) {
        for voxel in voxels {
            let low = std::array::from_fn(|i| voxel.at[i] as f32 - self.view.center[i]);
            if (0..3).any(|i| {
                low[i] >= VOLUME[i] as f32 * 0.5 || low[i] + 1. <= -(VOLUME[i] as f32) * 0.5
            }) {
                continue;
            }
            let [r, g, b] = voxel.color;
            self.instances.push(Block {
                low,
                size: [1.; 3],
                color: [r, g, b, 0],
            });
        }
    }
    // Alpha 128 selects the HUD projection. Keep glyphs in the same
    // instanced draw as world blocks, with depth reserved in front.
    pub fn hud(&mut self, glyphs: &[crate::script::Glyph]) {
        for g in glyphs {
            let [r, gc, b] = g.rgb;
            for (row, bits) in crate::font::rows(g.ch).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        self.instances.push(Block {
                            low: [
                                (g.x * 2 + col * 3) as f32,
                                (g.y * 2 + row as i32 * 3) as f32,
                                0.,
                            ],
                            size: [3.; 3],
                            color: [r, gc, b, 128],
                        });
                    }
                }
            }
        }
    }
    pub fn fit(&mut self, pixels_per_unit: f32, size: egui::Vec2) {
        self.uniforms[0][3] = 2. * self.view.zoom * pixels_per_unit / size.x;
        self.uniforms[1][3] = 2. * self.view.zoom * pixels_per_unit / size.y;
    }
    pub fn count(&self) -> usize {
        self.instances.len()
    }
    // Intersect a single orthographic ray with the clipped blocks added for one placement.
    pub fn hit(&self, start: usize, delta: egui::Vec2) -> Option<f32> {
        let [right, down, eye] = self.view.basis();
        self.instances[start..]
            .iter()
            .filter_map(|b| {
                let mut near = f32::NEG_INFINITY;
                let mut far = f32::INFINITY;
                for i in 0..3 {
                    let origin = (right[i] * delta.x + down[i] * delta.y) / self.view.zoom;
                    let a = b.low[i] - origin;
                    let z = a + b.size[i];
                    if eye[i].abs() < 1e-6 {
                        if a > 0. || z < 0. {
                            return None;
                        }
                    } else {
                        let (a, z) = (a / eye[i], z / eye[i]);
                        near = near.max(a.min(z));
                        far = far.min(a.max(z));
                    }
                }
                (near <= far).then_some(far)
            })
            .max_by(f32::total_cmp)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merging_preserves_holes_and_colors() {
        let mut cells = Cells::new();
        for x in 0..8 {
            for z in 0..8 {
                cells.insert([x, 0, z], [1, 2, 3]);
            }
        }
        assert_eq!(merge(&cells).len(), 1);
        cells.remove(&[0; 3]);
        cells.insert([3, 0, 3], [5, 4, 6]);
        let mesh = merge(&cells);
        assert!(mesh.len() > 1);
        assert_eq!(
            mesh.iter()
                .map(|b| b.size.iter().product::<f32>())
                .sum::<f32>(),
            63.
        );
        assert_eq!(mesh.iter().filter(|b| b.color[0] == 5).count(), 1);
    }
}
