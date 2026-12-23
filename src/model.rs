use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Arc};
pub type Point = [i32; 3];
pub type Color = [u8; 3];
pub type Cells = BTreeMap<Point, Color>;
// Signed, one-based source axes for each output axis. Integer transforms
// preserve voxel centers, including even-sized models with half-cell pivots.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(try_from = "[i8; 3]")]
pub struct Transform([i8; 3]);
impl Default for Transform {
    fn default() -> Self {
        Self([1, 2, 3])
    }
}
impl TryFrom<[i8; 3]> for Transform {
    type Error = &'static str;
    fn try_from(axes: [i8; 3]) -> Result<Self, Self::Error> {
        let mut idx = axes.map(i8::unsigned_abs);
        idx.sort_unstable();
        if idx == [1, 2, 3] {
            Ok(Self(axes))
        } else {
            Err("Expected three distinct signed axes")
        }
    }
}
impl Transform {
    pub fn identity(&self) -> bool {
        *self == Self::default()
    }
    pub fn turn(mut self, axis: usize, quarters: i32) -> Self {
        // Positive Y turns take east (+X) to south (+Z).
        let (a, b) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            2 => (0, 1),
            _ => return self,
        };
        for _ in 0..quarters.rem_euclid(4) {
            self.0.swap(a, b);
            self.0[a] *= -1;
        }
        self
    }
    pub fn flip(mut self, axis: usize) -> Self {
        if let Some(a) = self.0.get_mut(axis) {
            *a *= -1;
        }
        self
    }
    pub fn apply(self, point: Point, size: i32) -> Point {
        self.0.map(|axis| {
            let v = point[axis.unsigned_abs() as usize - 1];
            if axis < 0 {
                size - 1 - v
            } else {
                v
            }
        })
    }
    pub fn inverse(self) -> Self {
        let mut axes = [0; 3];
        for (i, a) in self.0.into_iter().enumerate() {
            axes[a.unsigned_abs() as usize - 1] = a.signum() * (i as i8 + 1);
        }
        Self(axes)
    }
    pub fn orient(self, cells: &Arc<Cells>, size: i32) -> Arc<Cells> {
        if self.identity() {
            return cells.clone();
        }
        Arc::new(
            cells
                .iter()
                .map(|(&p, &c)| (self.apply(p, size), c))
                .collect(),
        )
    }
    pub fn axes(self) -> [i8; 3] {
        self.0
    }
}

pub const SIZES: [i32; 4] = [8, 16, 32, 64];
pub const PALETTE: [Color; 12] = [
    [36, 40, 61],
    [77, 84, 114],
    [133, 148, 167],
    [245, 239, 212],
    [179, 62, 76],
    [251, 107, 75],
    [255, 199, 84],
    [185, 222, 104],
    [50, 173, 149],
    [83, 211, 231],
    [71, 107, 188],
    [163, 119, 213],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Join {
    #[default]
    Solid,
    Chunk,
    Slice,
    Voxel,
}
impl Join {
    pub fn group(self, [x, y, z]: Point) -> Point {
        match self {
            Self::Solid => [0; 3],
            Self::Chunk => [x / 4, y / 4, z / 4],
            Self::Slice => [0, y, 0],
            Self::Voxel => [x, y, z],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Part {
    #[serde(default, skip_serializing_if = "Transform::identity")]
    pub transform: Transform,
    pub asset: usize,
    pub at: Point,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Asset {
    pub name: String,
    pub size: i32,
    pub tile: bool,
    pub join: Join,
    pub paint: Vec<(Point, Color)>,
    pub parts: Vec<Part>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<(usize, u32)>,
}
pub fn frame_at(frames: &[(usize, u32)], tick: u64) -> Option<usize> {
    let length: u64 = frames.iter().map(|f| u64::from(f.1)).sum();
    let mut time = tick.checked_rem(length)?;
    for &(id, n) in frames {
        if time < u64::from(n) {
            return Some(id);
        }
        time -= u64::from(n);
    }
    None
}
impl Asset {
    pub fn new(name: &str, size: i32, tile: bool) -> Self {
        Self {
            name: name.into(),
            size,
            tile,
            join: Join::Solid,
            paint: vec![],
            parts: vec![],
            frames: vec![],
        }
    }
    pub fn brush(&mut self, p: Point, c: Option<Color>) {
        if let Some(i) = self.paint.iter().position(|v| v.0 == p) {
            self.paint.swap_remove(i);
        }
        if let Some(c) = c {
            self.paint.push((p, c))
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Placement {
    #[serde(default)]
    pub info: ObjectInfo,
    #[serde(default, skip_serializing_if = "Transform::identity")]
    pub transform: Transform,
    pub asset: usize,
    pub at: Point,
    pub dynamic: bool,
    pub join: Join,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    #[serde(default)]
    pub last_id: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<Color>,
    #[serde(default)]
    pub score: crate::tracker::Score,
    #[serde(default)]
    pub meta: crate::cartridge::Metadata,
    pub assets: Vec<Asset>,
    pub objects: Vec<Placement>,
    pub camera: Point,
}
pub fn inside(p: Point, n: i32) -> bool {
    p.iter().all(|v| (0..n).contains(v))
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ObjectInfo {
    pub id: i32,
    pub name: String,
    pub group: String,
    pub locked: bool,
    pub hidden: bool,
}
pub fn name_key(name: &str) -> i32 {
    name.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}
impl Scene {
    // Legacy scenes used one-based placement order. Reserve explicit IDs first.
    pub fn ids(&self) -> Result<(Vec<i32>, i32)> {
        let mut last = self.last_id.max(0);
        let mut used = std::collections::HashSet::new();
        for p in &self.objects {
            let id = p.info.id;
            ensure!(
                id >= 0 && (id == 0 || used.insert(id)),
                "Invalid or repeated object ID {id}"
            );
            last = last.max(id);
        }
        let mut ids = Vec::with_capacity(self.objects.len());
        for p in &self.objects {
            ids.push(if p.info.id == 0 {
                last = last
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("Object IDs exhausted"))?;
                last
            } else {
                p.info.id
            });
        }
        ensure!(last < i32::MAX, "Object IDs exhausted");
        Ok((ids, last))
    }
    pub fn assign_ids(&mut self) -> Result<()> {
        let (ids, last) = self.ids()?;
        self.last_id = last;
        for (p, id) in self.objects.iter_mut().zip(ids) {
            p.info.id = id;
        }
        Ok(())
    }

    pub fn compile(&self) -> Result<Vec<Arc<Cells>>> {
        self.ids()?;
        self.score.validate()?;
        ensure!(!self.assets.is_empty(), "Add an asset");
        let mut budget = 4_000_000usize;
        let mut compiled: Vec<Arc<Cells>> = vec![];
        for (id, a) in self.assets.iter().enumerate() {
            ensure!(SIZES.contains(&a.size), "Invalid size for asset {id}");
            for &(frame, ticks) in &a.frames {
                ensure!(
                    ticks > 0 && self.assets.get(frame).is_some_and(|f| f.size == a.size),
                    "Invalid frame in {}",
                    a.name
                );
            }
            let mut cells = Cells::new();
            for part in &a.parts {
                ensure!(part.asset < id, "Parts must reference earlier assets");
                ensure!(
                    inside(part.at, a.size - self.assets[part.asset].size + 1),
                    "Part outside {}",
                    a.name
                );
                ensure!(
                    compiled[part.asset].len() <= budget,
                    "Too many linked cells"
                );
                budget -= compiled[part.asset].len();
                for (p, c) in compiled[part.asset].iter() {
                    let p = part.transform.apply(*p, self.assets[part.asset].size);
                    cells.insert(std::array::from_fn(|i| p[i] + part.at[i]), *c);
                }
            }
            for &(p, c) in &a.paint {
                ensure!(inside(p, a.size), "Paint outside {}", a.name);
                cells.insert(p, c);
            }
            compiled.push(Arc::new(cells));
        }
        for o in &self.objects {
            ensure!(o.asset < compiled.len(), "Missing asset {}", o.asset);
        }
        Ok(compiled)
    }
    pub fn load(path: &Path) -> Result<Self> {
        let scene: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        scene.compile()?;
        Ok(scene)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.compile()?;
        let tmp = path.with_added_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
    pub fn sample() -> Self {
        let mut bot = Asset::new("Beacon", 8, false);
        let mut crate_box = Asset::new("Citrus", 8, true);
        crate_box.join = Join::Chunk;
        let mut deck = Asset::new("Pier", 16, true);
        for x in 0..8 {
            for z in 0..8 {
                for y in 0..8 {
                    let edge = |i| i == 0 || i == 7;
                    if edge(x) || edge(y) || edge(z) {
                        let rim = (edge(x) as u8 + edge(y) as u8 + edge(z) as u8) >= 2;
                        crate_box.paint.push((
                            [x, y, z],
                            PALETTE[if rim {
                                6
                            } else if x == y || y == z {
                                5
                            } else {
                                4
                            }],
                        ));
                    }
                    if (1..7).contains(&x) && (1..7).contains(&z) {
                        let color = match y {
                            0 | 1 if x == 3 || x == 4 => continue,
                            0 | 1 => 0,
                            2 => 10,
                            4 | 5 if z == 6 && (x == 2 || x == 5) => 9,
                            4 | 5 if z == 6 => 0,
                            7 if x != 3 || z != 3 => continue,
                            7 => 5,
                            _ => 3,
                        };
                        bot.paint.push(([x, y, z], PALETTE[color]));
                    }
                }
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..2 {
                    deck.paint.push((
                        [x, y, z],
                        PALETTE[if y == 0 {
                            0
                        } else if x == 0 || z == 0 {
                            10
                        } else {
                            1
                        }],
                    ));
                }
            }
        }
        let mut tower = Asset::new("Stack", 16, true);
        tower.join = Join::Slice;
        for y in [0, 8] {
            tower.parts.push(Part {
                transform: Default::default(),
                asset: 1,
                at: [0, y, 0],
            });
        }
        let mut objects = vec![Placement {
            info: Default::default(),
            transform: Default::default(),
            asset: 0,
            at: [-4, 0, 4],
            dynamic: true,
            join: Join::Solid,
        }];
        for x in -4..4 {
            for z in -3..3 {
                objects.push(Placement {
                    info: Default::default(),
                    transform: Default::default(),
                    asset: 2,
                    at: [16 * x, -2, 16 * z],
                    dynamic: false,
                    join: Join::Solid,
                });
            }
        }
        for (x, z, asset, join) in [
            (-25, -12, 1, Join::Voxel),
            (-13, -16, 3, Join::Slice),
            (14, 4, 1, Join::Chunk),
            (22, -7, 3, Join::Chunk),
        ] {
            objects.push(Placement {
                info: Default::default(),
                transform: Default::default(),
                asset,
                at: [x, 0, z],
                dynamic: false,
                join,
            });
        }
        Self {
            last_id: 0,
            palette: vec![],
            score: Default::default(),
            assets: vec![bot, crate_box, deck, tower],
            objects,
            camera: [0, 6, 0],
            meta: crate::cartridge::Metadata {
                title: "Pier".into(),
                ..Default::default()
            },
        }
    }
}
