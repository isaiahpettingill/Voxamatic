use crate::{
    model::{Color, Point},
    physics::{Entity, HZ},
};
use std::collections::{BTreeMap, HashMap};

pub(crate) fn sample(start: Point, end: Point, alpha: f32) -> Point {
    std::array::from_fn(|i| {
        start[i].saturating_add(
            ((end[i] as i64 - start[i] as i64) as f32 * alpha.clamp(0., 1.)).round() as i32,
        )
    })
}

#[derive(Clone, Copy)]
pub struct Voxel {
    pub at: Point,
    pub color: Color,
}

pub struct Impact {
    pub target: i32,
    pub local: Point,
}

struct Shot {
    id: i32,
    owner: i32,
    previous: Point,
    at: Point,
    velocity: Point,
    credit: Point,
    life: u32,
    gravity: i32,
    fall: i32,
    color: Color,
}

#[derive(Default)]
pub struct Effects {
    // Decorative voxel writes last one update. They never allocate rigid bodies.
    pub voxels: Vec<Voxel>,
    shots: Vec<Shot>,
    next: i32,
    pub hits: BTreeMap<i32, Impact>,
}

impl Effects {
    pub fn shoot(&mut self, owner: i32, at: Point, v: Point, color: Color) -> i32 {
        if v == [0; 3] || self.next == i32::MAX {
            return 0;
        }
        self.next += 1;
        self.shots.push(Shot {
            id: self.next,
            owner,
            at,
            previous: at,
            velocity: v.map(|n| n.clamp(-512, 512)),
            credit: [0; 3],
            life: HZ * 3,
            gravity: 0,
            fall: 0,
            color,
        });
        self.next
    }

    pub fn trajectory(&mut self, id: i32, gravity: i32, ticks: i32) -> bool {
        let Some(s) = self.shots.iter_mut().rev().find(|s| s.id == id) else {
            return false;
        };
        if ticks <= 0 {
            return false;
        }
        s.life = ticks as u32;
        s.gravity = gravity;
        s.fall = 0;
        true
    }

    pub fn visible(&self, alpha: f32) -> impl Iterator<Item = Voxel> + '_ {
        self.voxels
            .iter()
            .copied()
            .chain(self.shots.iter().map(move |s| Voxel {
                at: sample(s.previous, s.at, alpha),
                color: s.color,
            }))
    }

    pub(crate) fn step(&mut self, entities: &BTreeMap<i32, Entity>, sizes: &[i32]) {
        self.hits.clear();
        if self.shots.is_empty() {
            return;
        }
        // Index only chunks that have shots this tick. Pad each moving target's
        // bounds by one tick of travel so each shot needs just one lookup.
        const CHUNK: i32 = 32;
        const PAD: i32 = (512 + HZ as i32 - 1) / HZ as i32;
        let chunk = |p: Point| p.map(|x| x.div_euclid(CHUNK));
        let mut bins: HashMap<Point, Vec<(i32, &Entity)>> = HashMap::new();
        for s in &self.shots {
            bins.entry(chunk(s.at)).or_default();
        }
        for (&id, e) in entities {
            let range = |i: usize| {
                let a = e.previous[i].min(e.at[i]).saturating_sub(PAD);
                let b = e.previous[i]
                    .max(e.at[i])
                    .saturating_add(sizes[e.asset] - 1 + PAD);
                a.div_euclid(CHUNK)..=b.div_euclid(CHUNK)
            };
            for x in range(0) {
                for y in range(1) {
                    for z in range(2) {
                        if let Some(bin) = bins.get_mut(&[x, y, z]) {
                            bin.push((id, e));
                        }
                    }
                }
            }
        }
        self.shots.retain_mut(|shot| {
            shot.previous = shot.at;
            let fall = shot.fall as i64 + shot.gravity as i64;
            shot.velocity[1] = (shot.velocity[1] as i64 - fall / HZ as i64).clamp(-512, 512) as i32;
            shot.fall = (fall % HZ as i64) as i32;
            for i in 0..3 {
                shot.credit[i] += shot.velocity[i];
                let delta = shot.credit[i] / HZ as i32;
                shot.credit[i] %= HZ as i32;
                let Some(p) = shot.at[i].checked_add(delta) else {
                    return false;
                };
                shot.at[i] = p;
            }
            let mut first = None;
            for &(id, e) in &bins[&chunk(shot.previous)] {
                if id == shot.owner {
                    continue;
                }
                let Some((t, local)) = sweep(shot.previous, shot.at, e) else {
                    continue;
                };
                if first.is_none_or(|(time, _, _)| t < time) {
                    first = Some((t, id, local));
                }
            }
            if let Some((_, target, local)) = first {
                self.hits.insert(shot.id, Impact { target, local });
                return false;
            }
            shot.life -= 1;
            shot.life > 0
        });
    }
}

// Traverse the cells crossed by the projectile center in the moving target's
// frame. Step tied axes together at corners. Empty space inside models is safe.
fn sweep(start: Point, end: Point, e: &Entity) -> Option<(f64, Point)> {
    let mut cell = [0; 3];
    let mut step = [0; 3];
    let mut crossing = [f64::INFINITY; 3];
    let mut interval = crossing;
    for i in 0..3 {
        let a = start[i] as i64 - e.previous[i] as i64;
        let b = end[i] as i64 - e.at[i] as i64;
        if a.max(b) < 0 || a.min(b) >= 64 {
            return None;
        }
        cell[i] = a as i32;
        let delta = b - a;
        if delta != 0 {
            step[i] = delta.signum() as i32;
            interval[i] = 1.0 / delta.abs() as f64;
            crossing[i] = interval[i] * 0.5;
        }
    }
    let mut time = 0.;
    loop {
        if e.cells.contains_key(&cell) {
            return Some((time, cell));
        }
        time = crossing.into_iter().fold(f64::INFINITY, f64::min);
        if time > 1. {
            return None;
        }
        for i in 0..3 {
            if crossing[i] <= time + 1e-12 {
                cell[i] += step[i];
                crossing[i] += interval[i];
            }
        }
    }
}
