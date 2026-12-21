use crate::model::Point;
use crate::model::*;
use anyhow::{ensure, Result};
use rapier3d::prelude::*;
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

pub const HZ: u32 = 60;
pub const MAX_BODIES: usize = 4096;
pub struct Entity {
    pub cells: Arc<Cells>,
    pub join: Join,
    pub asset: usize,
    previous: [f32; 3],
    handle: RigidBodyHandle,
}
#[derive(Default)]
pub struct World {
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    joints: ImpulseJointSet,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
    pub entities: BTreeMap<i32, Entity>,
    next: i32,
    templates: Vec<(Arc<Cells>, Option<SharedShape>, Join)>,
    pub camera: [f32; 3],
    pub tick: u32,
}

// Merge occupied cells into disjoint cuboids. Keep holes in the collision mesh.
fn mesh(cells: &Cells) -> Option<SharedShape> {
    let mut left: HashSet<Point> = cells.keys().copied().collect();
    let mut boxes = vec![];
    for &[x, y, z] in cells.keys() {
        if !left.contains(&[x, y, z]) {
            continue;
        }
        let (mut a, mut b, mut c) = (x + 1, y + 1, z + 1);
        while left.contains(&[a, y, z]) {
            a += 1
        }
        while (x..a).all(|i| left.contains(&[i, y, c])) {
            c += 1
        }
        while (x..a).all(|i| (z..c).all(|k| left.contains(&[i, b, k]))) {
            b += 1
        }
        for i in x..a {
            for j in y..b {
                for k in z..c {
                    left.remove(&[i, j, k]);
                }
            }
        }
        let half = |n: i32| n as f32 * 0.5;
        boxes.push((
            Isometry::translation(half(x + a), half(y + b), half(z + c)),
            SharedShape::cuboid(half(a - x), half(b - y), half(c - z)),
        ));
    }
    (!boxes.is_empty()).then(|| SharedShape::compound(boxes))
}
impl World {
    pub fn new(scene: &Scene) -> Result<Self> {
        ensure!(
            scene.objects.len() <= MAX_BODIES,
            "Too many objects for simulation"
        );
        let mut w = Self {
            camera: scene.camera.map(|v| v as f32),
            ..Default::default()
        };
        for (a, c) in scene.assets.iter().zip(scene.compile()?) {
            let shape = mesh(&c);
            w.templates.push((c, shape, a.join));
        }
        for o in &scene.objects {
            ensure!(
                w.spawn(o.asset, o.at, o.dynamic, Some(o.join)) != 0,
                "Cannot place empty asset {}",
                o.asset
            );
        }
        Ok(w)
    }
    pub fn spawn(&mut self, asset: usize, at: Point, dynamic: bool, join: Option<Join>) -> i32 {
        let Some((cells, Some(shape), default)) = self.templates.get(asset).cloned() else {
            return 0;
        };
        self.insert(
            Entity {
                cells,
                asset,
                join: join.unwrap_or(default),
                previous: [0.; 3],
                handle: RigidBodyHandle::invalid(),
            },
            shape,
            at.map(|v| v as f32),
            dynamic,
        )
    }
    fn insert(&mut self, mut e: Entity, shape: SharedShape, at: [f32; 3], dynamic: bool) -> i32 {
        if self.entities.len() >= MAX_BODIES || self.next == i32::MAX {
            return 0;
        }
        e.previous = at;
        self.next += 1;
        let body = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        };
        e.handle = self.bodies.insert(
            body.translation(at.into())
                .lock_rotations()
                .ccd_enabled(dynamic)
                .user_data(self.next as u128),
        );
        self.colliders.insert_with_parent(
            ColliderBuilder::new(shape).friction(0.58).restitution(0.08),
            e.handle,
            &mut self.bodies,
        );
        self.entities.insert(self.next, e);
        self.next
    }
    pub fn position(&self, e: &Entity) -> [f32; 3] {
        (*self.bodies[e.handle].translation()).into()
    }
    pub fn velocity(&self, id: i32) -> Option<[f32; 3]> {
        Some((*self.bodies[self.entities.get(&id)?.handle].linvel()).into())
    }
    pub fn motion(&mut self, id: i32, v: [f32; 3], add: bool) -> bool {
        let Some(e) = self.entities.get(&id) else {
            return false;
        };
        let b = &mut self.bodies[e.handle];
        if !b.is_dynamic() {
            return false;
        }
        let mut target = Vector::from(v);
        if add {
            target += b.linvel()
        }
        b.set_linvel(target.cap_magnitude(512.), true);
        true
    }
    pub fn contact(&self, id: i32, other: i32) -> bool {
        let Some(e) = self.entities.get(&id) else {
            return false;
        };
        let h = self.bodies[e.handle].colliders()[0];
        self.narrow.contact_pairs_with(h).any(|p| {
            let peer = if p.collider1 == h {
                p.collider2
            } else {
                p.collider1
            };
            p.has_any_active_contact
                && self
                    .colliders
                    .get(peer)
                    .and_then(|c| c.parent())
                    .is_some_and(|b| other == 0 || self.bodies[b].user_data == other as u128)
        })
    }
    pub fn teleport(&mut self, id: i32, at: Point) -> bool {
        let Some(e) = self.entities.get(&id) else {
            return false;
        };
        self.bodies[e.handle].set_translation(at.map(|v| v as f32).into(), true);
        true
    }
    pub fn set_asset(&mut self, id: i32, asset: usize) -> bool {
        let Some((cells, Some(shape), join)) = self.templates.get(asset).cloned() else {
            return false;
        };
        let Some(e) = self.entities.get_mut(&id) else {
            return false;
        };
        e.cells = cells;
        e.asset = asset;
        e.join = join;
        self.colliders[self.bodies[e.handle].colliders()[0]].set_shape(shape);
        self.bodies[e.handle].wake_up(true);
        true
    }
    pub fn remove(&mut self, id: i32) -> bool {
        let Some(e) = self.entities.remove(&id) else {
            return false;
        };
        self.bodies.remove(
            e.handle,
            &mut self.islands,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            true,
        );
        true
    }
    // One strike releases complete groups within a local sphere. Keep the original
    // handle for the remainder so scripts can hit a large structure repeatedly.
    pub fn strike(&mut self, id: i32, local: Point, radius: i32) -> usize {
        let Some(e) = self.entities.get(&id) else {
            return 0;
        };
        if e.join == Join::Solid || !inside(local, 64) {
            return 0;
        }
        let r2 = radius.clamp(0, 112).pow(2);
        let mut keys = HashSet::new();
        for &p in e.cells.keys() {
            if (0..3).map(|i| (p[i] - local[i]).pow(2)).sum::<i32>() <= r2 {
                keys.insert(e.join.group(p));
            }
            if keys.len() > 512 {
                return 0;
            }
        }
        if keys.is_empty() {
            return 0;
        }
        let mut pieces = BTreeMap::new();
        let mut rest = Cells::new();
        for (&p, &c) in e.cells.iter() {
            let k = e.join.group(p);
            if keys.contains(&k) {
                pieces.entry(k).or_insert_with(Cells::new).insert(p, c);
            } else {
                rest.insert(p, c);
            }
        }
        if pieces.len() + self.entities.len() - usize::from(rest.is_empty()) > MAX_BODIES {
            return 0;
        }
        let pos = self.position(e);
        let speed = self.velocity(id).unwrap();
        let asset = e.asset;
        if let Some(shape) = mesh(&rest) {
            let e = self.entities.get_mut(&id).unwrap();
            e.cells = Arc::new(rest);
            self.colliders[self.bodies[e.handle].colliders()[0]].set_shape(shape);
            self.bodies[e.handle].wake_up(true);
        } else {
            self.remove(id);
        }
        let count = pieces.len();
        for (_, cells) in pieces {
            let p = *cells.keys().next().unwrap();
            let shape = mesh(&cells).unwrap();
            let n = self.insert(
                Entity {
                    asset,
                    cells: Arc::new(cells),
                    join: Join::Solid,
                    previous: [0.; 3],
                    handle: RigidBodyHandle::invalid(),
                },
                shape,
                pos,
                true,
            );
            let v = std::array::from_fn(|i| {
                speed[i]
                    + if i == 1 {
                        12. + (p[1] % 4) as f32
                    } else {
                        (p[i] - local[i]) as f32 * 2.
                    }
            });
            self.motion(n, v, false);
        }
        count
    }
    pub fn visible_position(&self, e: &Entity, alpha: f32, snap: bool) -> [f32; 3] {
        let p = self.position(e);
        if snap {
            return p.map(f32::round);
        }
        std::array::from_fn(|i| e.previous[i] + (p[i] - e.previous[i]) * alpha)
    }
    pub fn dynamic(&self, e: &Entity) -> bool {
        self.bodies[e.handle].is_dynamic()
    }
    pub fn step(&mut self) {
        for e in self.entities.values_mut() {
            e.previous = (*self.bodies[e.handle].translation()).into();
        }
        let params = IntegrationParameters {
            dt: 1. / HZ as f32,
            length_unit: 8.,
            max_ccd_substeps: 4,
            ..Default::default()
        };
        self.pipeline.step(
            &vector![0., -80., 0.],
            &params,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            &mut self.ccd,
            None,
            &(),
            &(),
        );
        self.tick = self.tick.wrapping_add(1)
    }
}
