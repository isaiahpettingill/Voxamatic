use crate::model::*;
use crate::model::{Point, Transform};
use anyhow::{ensure, Result};
use rapier3d::prelude::*;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

pub const HZ: u32 = 60;
pub const MAX_BODIES: usize = 4096;
pub struct Entity {
    pub cells: Arc<Cells>,
    pub join: Join,
    pub asset: usize,
    pub transform: Transform,
    damaged: bool,
    pub at: Point,
    pub(crate) previous: Point,
    // Accumulate motion smaller than one voxel without moving the collider off-grid.
    carry: [f32; 3],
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
    sizes: Vec<i32>,
    variants: HashMap<(usize, Transform), (Arc<Cells>, SharedShape)>,
    templates: Vec<(Arc<Cells>, Option<SharedShape>, Join)>,
    pub camera: [f32; 3],
    pub tick: u32,
    pub effects: crate::effects::Effects,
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
        // Avoid corner contacts with the next floor tile on a grid seam.
        // Leave Y flush so feet rest exactly on the floor.
        boxes.push((
            Isometry::translation(half(x + a), half(y + b), half(z + c)),
            SharedShape::cuboid(half(a - x) - 0.03, half(b - y), half(c - z) - 0.03),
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
            w.sizes.push(a.size);
            w.templates.push((c, shape, a.join));
        }
        for o in &scene.objects {
            let id = w.spawn(o.asset, o.at, o.dynamic, Some(o.join));
            ensure!(
                id != 0 && w.set_transform(id, o.transform),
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
                transform: Transform::default(),
                damaged: false,
                join: join.unwrap_or(default),
                at: [0; 3],
                previous: [0; 3],
                carry: [0.; 3],
                handle: RigidBodyHandle::invalid(),
            },
            shape,
            at,
            dynamic,
        )
    }
    fn insert(&mut self, mut e: Entity, shape: SharedShape, at: Point, dynamic: bool) -> i32 {
        if self.entities.len() >= MAX_BODIES || self.next == i32::MAX {
            return 0;
        }
        e.at = at;
        e.previous = at;
        self.next += 1;
        let body = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        };
        e.handle = self.bodies.insert(
            body.translation(at.map(|x| x as f32).into())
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
    pub fn position(&self, e: &Entity) -> Point {
        e.at
    }
    pub fn velocity(&self, id: i32) -> Option<[f32; 3]> {
        Some((*self.bodies[self.entities.get(&id)?.handle].linvel()).into())
    }
    pub fn shoot(&mut self, owner: i32, v: Point, color: Color) -> i32 {
        let Some(e) = self.entities.get(&owner) else {
            return 0;
        };
        let at = e.at.map(|x| x.saturating_add(self.sizes[e.asset] / 2));
        self.effects.shoot(owner, at, v, color)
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
        let Some(e) = self.entities.get_mut(&id) else {
            return false;
        };
        e.previous = at;
        e.at = at;
        e.carry = [0.; 3];
        self.bodies[e.handle].set_translation(at.map(|v| v as f32).into(), true);
        true
    }
    fn variant(&mut self, asset: usize, t: Transform) -> Option<(Arc<Cells>, SharedShape)> {
        let (source, shape, _) = self.templates.get(asset)?;
        if t.identity() {
            return Some((source.clone(), shape.clone()?));
        }
        if let Some(pair) = self.variants.get(&(asset, t)) {
            return Some(pair.clone());
        }
        let cells = t.orient(source, self.sizes[asset]);
        let shape = mesh(&cells)?;
        self.variants
            .insert((asset, t), (cells.clone(), shape.clone()));
        Some((cells, shape))
    }
    pub fn set_transform(&mut self, id: i32, t: Transform) -> bool {
        let Some(e) = self.entities.get(&id) else {
            return false;
        };
        if e.transform == t {
            return true;
        }
        let (cells, shape) = if e.damaged {
            // Reorient surviving voxels only. Never restore a broken model.
            let size = self.sizes[e.asset];
            let inverse = e.transform.inverse();
            let cells = Arc::new(
                e.cells
                    .iter()
                    .map(|(&p, &c)| (t.apply(inverse.apply(p, size), size), c))
                    .collect::<Cells>(),
            );
            let Some(shape) = mesh(&cells) else {
                return false;
            };
            (cells, shape)
        } else {
            let Some(pair) = self.variant(e.asset, t) else {
                return false;
            };
            pair
        };
        let e = self.entities.get_mut(&id).unwrap();
        e.transform = t;
        e.cells = cells;
        self.colliders[self.bodies[e.handle].colliders()[0]].set_shape(shape);
        self.bodies[e.handle].wake_up(true);
        true
    }
    pub fn set_asset(&mut self, id: i32, asset: usize) -> bool {
        let Some(e) = self.entities.get(&id) else {
            return false;
        };
        let Some((cells, shape)) = self.variant(asset, e.transform) else {
            return false;
        };
        let e = self.entities.get_mut(&id).unwrap();
        e.cells = cells;
        e.asset = asset;
        e.damaged = false;
        e.join = self.templates[asset].2;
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
        let transform = e.transform;
        let inverse = transform.inverse();
        let group = |p| e.join.group(inverse.apply(p, self.sizes[e.asset]));
        let mut keys = HashSet::new();
        for &p in e.cells.keys() {
            if (0..3).map(|i| (p[i] - local[i]).pow(2)).sum::<i32>() <= r2 {
                keys.insert(group(p));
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
            let k = group(p);
            if keys.contains(&k) {
                pieces.entry(k).or_insert_with(Cells::new).insert(p, c);
            } else {
                rest.insert(p, c);
            }
        }
        if pieces.len() + self.entities.len() - usize::from(rest.is_empty()) > MAX_BODIES {
            return 0;
        }
        let pos = e.at;
        let speed = self.velocity(id).unwrap();
        let asset = e.asset;
        if let Some(shape) = mesh(&rest) {
            let e = self.entities.get_mut(&id).unwrap();
            e.cells = Arc::new(rest);
            e.damaged = true;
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
                    transform,
                    damaged: true,
                    cells: Arc::new(cells),
                    join: Join::Solid,
                    at: [0; 3],
                    previous: [0; 3],
                    carry: [0.; 3],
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
    pub fn visible_position(&self, e: &Entity, alpha: f32) -> Point {
        crate::effects::sample(e.previous, e.at, alpha)
    }
    pub fn dynamic(&self, e: &Entity) -> bool {
        self.bodies[e.handle].is_dynamic()
    }
    pub fn step(&mut self) {
        for e in self.entities.values_mut() {
            e.previous = e.at;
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
        // The solver can integrate continuously inside a tick. Publish only
        // lattice positions and start the next solve at those same positions.
        for e in self.entities.values_mut() {
            let body = &mut self.bodies[e.handle];
            if !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            for axis in 0..3 {
                let travel = body.translation()[axis] - e.at[axis] as f32 + e.carry[axis];
                let whole = (travel + 0.5).floor();
                e.at[axis] = e.at[axis].saturating_add(whole as i32);
                e.carry[axis] = travel - whole;
            }
            body.set_translation(e.at.map(|x| x as f32).into(), false);
        }
        self.effects.step(&self.entities, &self.sizes);
        self.tick = self.tick.wrapping_add(1)
    }
}
