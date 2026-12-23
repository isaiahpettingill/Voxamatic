use crate::model::*;
use crate::model::{Point, Transform};
use anyhow::{ensure, Result};
use rapier3d::prelude::*;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::Arc,
};

pub const HZ: u32 = 60;
// The solver works in camera-relative chunks. Dormant bodies retain their
// integer coordinates and velocity, including across a camera teleport.
fn relative(at: Point, origin: Point) -> [f32; 3] {
    std::array::from_fn(|i| (at[i] as i64 - origin[i] as i64) as f32)
}
fn active(p: [f32; 3]) -> bool {
    p.iter().all(|v| v.abs() <= 4096.)
}
type Pieces = Box<dyn ExactSizeIterator<Item = Cells> + Send + Sync>;
struct Fracture {
    pieces: Pieces,
    asset: usize,
    transform: Transform,
    pos: Point,
    speed: [f32; 3],
    local: Point,
}

pub struct Entity {
    pub cells: Arc<Cells>,
    pub join: Join,
    pub asset: usize,
    pub transform: Transform,
    damaged: bool,
    animation: Option<(usize, u32)>,
    pub at: Point,
    pub(crate) previous: Point,
    // Accumulate motion smaller than one voxel without moving the collider off-grid.
    carry: [f32; 3],
    handle: RigidBodyHandle,
}
#[derive(Default)]
pub struct World {
    pipeline: PhysicsPipeline,
    flush_removals: bool,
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
    pub names: HashMap<i32, i32>,
    sizes: Vec<i32>,
    clips: Vec<Vec<(usize, u32)>>,
    variants: HashMap<(usize, Transform), (Arc<Cells>, Geometry)>,
    templates: Vec<(Arc<Cells>, Option<Geometry>, Join)>,
    pub camera: [f64; 3],
    pub origin: Point,
    fractures: VecDeque<Fracture>,
    debris: VecDeque<(u32, i32)>,
    pub debris_lifetime: u32,
    pub tick: u32,
    pub effects: crate::effects::Effects,
}

// Keep the model origin on its voxel grid even when the only box is offset.
// A direct cuboid avoids a compound hierarchy and its extra collision dispatch.
#[derive(Clone)]
struct Geometry {
    offset: Isometry<Real>,
    shape: SharedShape,
}
impl Geometry {
    fn apply(self, collider: &mut Collider) {
        collider.set_position_wrt_parent(self.offset);
        collider.set_shape(self.shape);
    }
}

// Merge occupied cells into disjoint cuboids. Keep holes in the collision mesh.
fn mesh(cells: &Cells) -> Option<Geometry> {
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
    let (offset, shape) = match boxes.len() {
        0 => return None,
        1 => boxes.pop().unwrap(),
        _ => (Isometry::identity(), SharedShape::compound(boxes)),
    };
    Some(Geometry { offset, shape })
}
impl World {
    pub fn new(scene: &Scene) -> Result<Self> {
        let mut w = Self {
            camera: scene.camera.map(f64::from),
            origin: scene.camera,
            debris_lifetime: HZ * 10,
            ..Default::default()
        };
        for (a, c) in scene.assets.iter().zip(scene.compile()?) {
            let shape = mesh(&c);
            w.sizes.push(a.size);
            w.clips.push(a.frames.clone());
            w.templates.push((c, shape, a.join));
        }
        let (ids, last) = scene.ids()?;
        for (o, id) in scene.objects.iter().zip(ids) {
            if !o.info.name.is_empty() {
                ensure!(
                    w.names
                        .insert(crate::model::name_key(&o.info.name), id)
                        .is_none(),
                    "Object names must be unique. Rename {}",
                    o.info.name
                );
            }
            w.next = id - 1;
            let id = w.spawn(o.asset, o.at, o.dynamic, Some(o.join));
            ensure!(
                id != 0 && w.set_transform(id, o.transform),
                "Cannot place empty asset {}",
                o.asset
            );
        }
        w.next = last;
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
                animation: None,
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
    fn insert(&mut self, mut e: Entity, shape: Geometry, at: Point, dynamic: bool) -> i32 {
        if self.next == i32::MAX {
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
            body.translation(relative(at, self.origin).into())
                .enabled(active(relative(at, self.origin)))
                .lock_rotations()
                .ccd_enabled(dynamic)
                .user_data(self.next as u128),
        );
        self.colliders.insert_with_parent(
            ColliderBuilder::new(shape.shape)
                .position(shape.offset)
                .friction(0.58)
                .restitution(0.08),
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
        let p = relative(at, self.origin);
        self.bodies[e.handle].set_enabled(active(p));
        self.bodies[e.handle].set_translation(p.into(), true);
        true
    }
    fn variant(&mut self, asset: usize, t: Transform) -> Option<(Arc<Cells>, Geometry)> {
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
        shape.apply(&mut self.colliders[self.bodies[e.handle].colliders()[0]]);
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
        e.animation = None;
        e.join = self.templates[asset].2;
        shape.apply(&mut self.colliders[self.bodies[e.handle].colliders()[0]]);
        self.bodies[e.handle].wake_up(true);
        true
    }
    pub fn animate(&mut self, id: i32, clip: i32) -> bool {
        let Some(e) = self.entities.get_mut(&id) else {
            return false;
        };
        if clip == -1 {
            e.animation = None;
            return true;
        }
        let Some(frames) = self.clips.get(clip as usize) else {
            return false;
        };
        if frames.is_empty()
            || e.damaged
            || frames
                .iter()
                .any(|&(asset, _)| self.templates[asset].1.is_none())
        {
            return false;
        }
        e.animation = Some((clip as usize, self.tick));
        true
    }
    fn advance_animation(&mut self) {
        let changes: Vec<_> = self
            .entities
            .iter()
            .filter_map(|(&id, e)| {
                let (clip, start) = e.animation?;
                let asset = crate::model::frame_at(
                    &self.clips[clip],
                    self.tick.wrapping_sub(start) as u64,
                )?;
                (asset != e.asset).then_some((id, asset, e.animation, e.join))
            })
            .collect();
        for (id, asset, animation, join) in changes {
            self.set_asset(id, asset);
            let e = self.entities.get_mut(&id).unwrap();
            e.animation = animation;
            e.join = join;
        }
    }
    pub fn remove(&mut self, id: i32) -> bool {
        let Some(e) = self.entities.remove(&id) else {
            return false;
        };
        self.flush_removals = true;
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
        let hit = |p: Point| (0..3).map(|i| (p[i] - local[i]).pow(2)).sum::<i32>() <= r2;
        let mut rest = Cells::new();
        let pieces: Pieces = if e.join == Join::Voxel {
            // Defer one-cell tree allocations until the corresponding body
            // is ready. A large burst only needs a compact list of cells.
            let mut detached = Vec::new();
            for (&p, &c) in e.cells.iter() {
                if hit(p) {
                    detached.push((p, c))
                } else {
                    rest.insert(p, c);
                }
            }
            Box::new(detached.into_iter().map(|cell| Cells::from([cell])))
        } else {
            let keys: HashSet<_> = e
                .cells
                .keys()
                .copied()
                .filter(|&p| hit(p))
                .map(group)
                .collect();
            let mut groups = BTreeMap::new();
            for (&p, &c) in e.cells.iter() {
                let key = group(p);
                if keys.contains(&key) {
                    groups.entry(key).or_insert_with(Cells::new).insert(p, c);
                } else {
                    rest.insert(p, c);
                }
            }
            Box::new(groups.into_values())
        };
        if pieces.len() == 0 {
            return 0;
        }
        let pos = e.at;
        let speed = self.velocity(id).unwrap();
        let asset = e.asset;
        if let Some(shape) = mesh(&rest) {
            let e = self.entities.get_mut(&id).unwrap();
            e.cells = Arc::new(rest);
            e.damaged = true;
            e.animation = None;
            shape.apply(&mut self.colliders[self.bodies[e.handle].colliders()[0]]);
            self.bodies[e.handle].wake_up(true);
        } else {
            self.remove(id);
        }
        let count = pieces.len();
        self.fractures.push_back(Fracture {
            pieces,
            asset,
            transform,
            pos,
            speed,
            local,
        });
        // Small breaks stay synchronous. Larger bursts yield between batches.
        if count <= 16 && self.fractures.len() == 1 {
            self.release(count, None);
        }
        count
    }
    pub fn pending_fragments(&self) -> usize {
        self.fractures.iter().map(|f| f.pieces.len()).sum()
    }
    fn release(&mut self, batch: usize, deadline: Option<web_time::Instant>) {
        for _ in 0..batch {
            let Some(mut job) = self.fractures.pop_front() else {
                break;
            };
            let Fracture {
                asset,
                transform,
                pos,
                speed,
                local,
                ..
            } = job;
            let cells = job.pieces.next().unwrap();
            if job.pieces.len() > 0 {
                self.fractures.push_back(job);
            }

            let p = *cells.keys().next().unwrap();
            let shape = mesh(&cells).unwrap();
            let n = self.insert(
                Entity {
                    asset,
                    transform,
                    damaged: true,
                    animation: None,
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
            if n != 0 {
                self.debris.push_back((self.tick, n));
            }
            if deadline.is_some_and(|d| web_time::Instant::now() >= d) {
                break;
            }
        }
    }
    pub fn visible_position(&self, e: &Entity, alpha: f32) -> Point {
        crate::effects::sample(e.previous, e.at, alpha)
    }
    pub fn dynamic(&self, e: &Entity) -> bool {
        self.bodies[e.handle].is_dynamic()
    }
    pub fn step(&mut self) {
        self.step_until(None);
    }
    pub(crate) fn step_until(&mut self, deadline: Option<web_time::Instant>) {
        while let Some(&(born, id)) = self.debris.front() {
            if self.debris_lifetime == 0 || self.tick.wrapping_sub(born) < self.debris_lifetime {
                break;
            }
            self.debris.pop_front();
            self.remove(id);
            if deadline.is_some_and(|d| web_time::Instant::now() >= d) {
                break;
            }
        }
        self.advance_animation();
        let focus = self.camera.map(|v| v.round() as i32);
        let rebase = relative(focus, self.origin).iter().any(|x| x.abs() >= 128.);
        if rebase {
            self.origin = focus;
        }
        // Mutable indexing marks a Rapier body as modified. Read fixed and
        // sleeping bodies without putting them back into the update queue.
        let mut solve = std::mem::take(&mut self.flush_removals);
        for e in self.entities.values_mut() {
            let body = &self.bodies[e.handle];
            let dynamic = body.is_dynamic();
            solve |= dynamic;
            if rebase {
                let p = relative(e.at, self.origin);
                let body = &mut self.bodies[e.handle];
                body.set_enabled(active(p));
                if active(p) {
                    body.set_translation(p.into(), true);
                }
            } else if dynamic && body.is_enabled() && !active(relative(e.at, self.origin)) {
                self.bodies[e.handle].set_enabled(false);
            }
            e.previous = e.at;
        }
        // Fixed bodies cannot collide with each other. Their pending changes
        // are synchronized on the next dynamic step. Shots use the voxel grid.
        if solve {
            self.solve();
        }
        self.effects.step(&self.entities, &self.sizes);
        // Input, motion and projectile hits take priority over debris.
        self.release(32, deadline);
        self.tick = self.tick.wrapping_add(1);
    }
    fn solve(&mut self) {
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
            let body = &self.bodies[e.handle];
            if !body.is_enabled() || !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            for axis in 0..3 {
                let travel =
                    body.translation()[axis] - relative(e.at, self.origin)[axis] + e.carry[axis];
                let whole = (travel + 0.5).floor();
                e.at[axis] = e.at[axis].saturating_add(whole as i32);
                e.carry[axis] = travel - whole;
            }
            self.bodies[e.handle].set_translation(relative(e.at, self.origin).into(), false);
        }
    }
}
