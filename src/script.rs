use crate::{model::Scene, physics::World};
use anyhow::{ensure, Result};
use std::{collections::VecDeque, time::Duration};
use wasmi::{
    Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
    TypedResumableCall, TypedResumableInvocation, Val,
};
use web_time::Instant;
// Wasm-only loops cannot reach a cooperative scheduling point.
pub const FRAME_SLICE: Duration = Duration::from_millis(6);
const WATCHDOG: u64 = 1_000_000;
fn expired(deadline: Option<Instant>) -> bool {
    deadline.is_some_and(|d| Instant::now() >= d)
}
enum Task {
    Init,
    Input,
    Update,
}
#[derive(Clone)]
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub ch: char,
    pub rgb: [u8; 3],
}
struct State {
    synth: crate::audio::Synth,
    hud: Vec<Glyph>,
    pending_hud: Vec<Glyph>,
    pending_fx: Vec<crate::effects::Voxel>,
    view: Option<[f32; 3]>,
    world: World,
    trace: VecDeque<[i32; 3]>,
    watches: [i32; 16],
    limits: StoreLimits,
    held: i32,
    pressed: i32,
    seed: u32,
    deadline: Option<Instant>,
    reply: Option<i32>,
    queues: [VecDeque<[i32; 6]>; 3],
}
impl State {
    fn call(&mut self, op: i32, a: i32, b: i32, c: i32, d: i32, e: i32) -> i32 {
        // Queue only explicitly deferred writes. Reads and ordinary writes
        // retain the original synchronous ABI and return values.
        if (0x100..0x400).contains(&op) {
            let kind = op & 255;
            if !matches!(kind, 5..=9 | 14 | 15 | 17 | 21..=25 | 28) {
                return 0;
            }
            self.queues[(op as usize >> 8) - 1].push_back([kind, a, b, c, d, e]);
            return 1;
        }
        if op == 19 {
            // Packed ASCII label, up to four glyphs per transition.
            for (offset, ch) in c.to_le_bytes().into_iter().enumerate() {
                if ch == 0 {
                    break;
                }
                self.call(16, a.saturating_add(offset as i32 * 9), b, ch.into(), d, 0);
            }
            return 1;
        }
        let rgb = |n: i32| [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        let w = &mut self.world;
        match op {
            0 => self.held,
            1 => self.pressed,
            2 => w.tick as i32,
            3 => w.entities.get(&a).map_or(0, |x| x.asset as i32 + 1),
            4 => w
                .entities
                .get(&a)
                .and_then(|x| x.at.get(b as usize).copied())
                .unwrap_or_default(),
            5 => w.motion(a, [b as f32, c as f32, d as f32], e != 0) as i32,
            6 => w.spawn(a as usize, [b, c, d], e != 0, None),
            7 => w.remove(a) as i32,
            8 => w.strike(a, [b, c, d], e) as i32,
            9 => {
                w.camera = [a as f64, b as f64, c as f64];
                1
            }
            10 => w.contact(a, b) as i32,
            11 => {
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (self.seed >> 1) as i32
            }
            12 => w
                .velocity(a)
                .and_then(|v| v.get(b as usize).copied())
                .unwrap_or_default()
                .round() as i32,
            13 => w
                .entities
                .range((std::ops::Bound::Excluded(a), std::ops::Bound::Unbounded))
                .next()
                .map_or(0, |(&id, _)| id),
            14 => w.teleport(a, [b, c, d]) as i32,
            15 => w.set_asset(a, b as usize) as i32,
            16 if (32..127).contains(&c) && (-8..640).contains(&a) && (-14..416).contains(&b) => {
                self.pending_hud.push(Glyph {
                    x: a,
                    y: b,
                    ch: c as u8 as char,
                    rgb: rgb(d),
                });
                1
            }
            17 => {
                let Some(body) = w.entities.get(&a) else {
                    return 0;
                };
                let p = body.at.map(f64::from);
                let vel = w.velocity(a).unwrap().map(f64::from);
                let lead = e.clamp(0, 500) as f64 / 1000.;
                w.camera = [
                    p[0] + b as f64 + lead * vel[0],
                    p[1] + c as f64,
                    p[2] + d as f64 + lead * vel[2],
                ];
                1
            }
            18 => {
                let Some(origin) = w.entities.get(&a) else {
                    return 0;
                };
                let p = w.position(origin);
                let radius = b.clamp(0, 4096) as f64;
                w.entities
                    .iter()
                    .filter(|(&id, body)| id != a && body.join != crate::model::Join::Solid)
                    .filter_map(|(&id, body)| {
                        let q = w.position(body);
                        let d2 = (0..3)
                            .map(|i| (p[i] as f64 - q[i] as f64).powi(2))
                            .sum::<f64>();
                        (d2 <= radius * radius).then_some((id, d2))
                    })
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map_or(0, |x| x.0)
            }
            21..=23 => {
                let Some(body) = w.entities.get(&a) else {
                    return 0;
                };
                let t = match op {
                    21 => crate::model::Transform::default().turn(1, b),
                    22 if (0..3).contains(&b) => body.transform.turn(b as usize, c),
                    23 if (0..3).contains(&b) => body.transform.flip(b as usize),
                    _ => return 0,
                };
                w.set_transform(a, t) as i32
            }
            20 => {
                self.view = Some([
                    (a as f32).to_radians(),
                    (b.clamp(7, 89) as f32).to_radians(),
                    c.clamp(100, 1200) as f32 / 100.,
                ]);
                1
            }
            24 => {
                self.pending_fx.push(crate::effects::Voxel {
                    at: [a, b, c],
                    color: rgb(d),
                });
                1
            }
            25 => w.shoot(a, [b, c, d], rgb(e)),
            26 => w.effects.hits.get(&a).map_or(0, |h| h.target),
            27 => w
                .effects
                .hits
                .get(&a)
                .and_then(|h| h.local.get(b as usize))
                .copied()
                .unwrap_or(-1),
            29 => w.effects.trajectory(a, b, c) as i32,
            38 => {
                if self.trace.len() == 32 {
                    self.trace.pop_front();
                }
                self.trace.push_back([w.tick as i32, a, b]);
                1
            }
            39 => {
                if let Some(slot) = self.watches.get_mut(a as usize) {
                    *slot = b;
                    1
                } else {
                    0
                }
            }
            37 => w.names.get(&a).copied().unwrap_or(0),
            30 => w.animate(a, b) as i32,
            31 => self.synth.note(a, b, c, d, e),
            33 => self.synth.sample(a, b, c),
            34 => self.synth.configure(a, b, c, d, e),
            35 => {
                if a >= 0
                    && self
                        .synth
                        .1
                        .score
                        .read()
                        .unwrap()
                        .as_ref()
                        .is_none_or(|s| a as usize >= s.songs.len())
                {
                    return 0;
                }
                self.synth.1.play(a, b != 0);
                1
            }
            36 => {
                let bank = self.synth.1.score.read().unwrap();
                let Some(p) = bank.as_ref().and_then(|s| s.patches.get(a as usize)) else {
                    return 0;
                };
                crate::tracker::Note {
                    patch: a as usize,
                    key: b.clamp(0, 127) as u8,
                    ticks: d.clamp(1, 255) as u8,
                    level: e.clamp(0, 15) as u8,
                }
                .trigger(&self.synth, p, c)
            }
            32 => {
                w.debris_lifetime = a.max(0) as u32;
                1
            }
            28 => {
                let Some(ch) = char::from_u32(d as u32) else {
                    return 0;
                };
                for (row, bits) in crate::font::rows(ch).into_iter().enumerate() {
                    for col in 0..5 {
                        if bits & (16 >> col) != 0 {
                            self.pending_fx.push(crate::effects::Voxel {
                                at: [a.saturating_add(col), b.saturating_add(6 - row as i32), c],
                                color: rgb(e),
                            });
                        }
                    }
                }
                1
            }
            _ => 0,
        }
    }
}
pub struct Game {
    store: Store<State>,
    update: TypedFunc<(), ()>,
    input: Option<TypedFunc<(), ()>>,
    paused: Option<(Task, TypedResumableInvocation<()>)>,
    pending_input: bool,
    physics_pending: bool,
    last_solve: Duration,
    keys: i32,
    input_edges: i32,
    tick_edges: i32,
    ticks: f64,
}
impl Game {
    pub fn new(scene: &Scene, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 4 * 1024 * 1024, "Module exceeds 4 MiB");
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes)?;
        let mut linker = Linker::<State>::new(&engine);
        linker.func_wrap(
            "env",
            "vox",
            |mut s: Caller<'_, State>, op: i32, a: i32, b: i32, c: i32, d: i32, e: i32| {
                let state = s.data_mut();
                let result = state.call(op, a, b, c, d, e);
                if expired(state.deadline) {
                    state.reply = Some(result);
                    return Err(wasmi::Error::new("resume next frame"));
                }
                Ok(result)
            },
        )?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(16 << 20)
            .instances(1)
            .tables(1)
            .memories(1)
            .table_elements(4096)
            .build();
        let mut store = Store::new(
            &engine,
            State {
                synth: Default::default(),
                world: World::new(scene)?,
                trace: Default::default(),
                watches: [0; 16],
                hud: vec![],
                pending_hud: vec![],
                pending_fx: vec![],
                view: None,
                limits,
                held: 0,
                pressed: 0,
                seed: 42,
                deadline: None,
                reply: None,
                queues: Default::default(),
            },
        );
        store.data().synth.1.publish(&scene.score);
        store.limiter(|s| &mut s.limits);
        store.set_fuel(WATCHDOG)?;
        let instance = linker.instantiate(&mut store, &module)?.start(&mut store)?;
        let init = instance
            .get_export(&store, "init")
            .map(|_| instance.get_typed_func(&store, "init"))
            .transpose()?;
        let input = instance
            .get_export(&store, "input")
            .map(|_| instance.get_typed_func(&store, "input"))
            .transpose()?;
        let update = instance.get_typed_func(&store, "update")?;
        let mut game = Self {
            store,
            update,
            input,
            paused: None,
            pending_input: false,
            physics_pending: false,
            last_solve: Duration::ZERO,
            keys: 0,
            input_edges: 0,
            tick_edges: 0,
            ticks: 0.,
        };
        if let Some(init) = init {
            game.store.data_mut().deadline = Some(Instant::now() + FRAME_SLICE);
            game.invoke(Task::Init, init, 0)?;
        }
        Ok(game)
    }
    pub(crate) fn synth(&self) -> crate::audio::Synth {
        self.store.data().synth.clone()
    }
    pub fn view(&self) -> Option<[f32; 3]> {
        self.store.data().view
    }
    pub fn hud(&self) -> &[Glyph] {
        &self.store.data().hud
    }
    pub(crate) fn debug(&self) -> ([i32; 16], VecDeque<[i32; 3]>, [usize; 3]) {
        let state = self.store.data();
        (
            state.watches,
            state.trace.clone(),
            std::array::from_fn(|i| state.queues[i].len()),
        )
    }
    pub fn world(&self) -> &World {
        &self.store.data().world
    }
    /// Run one complete simulation tick for headless tools.
    pub fn step(&mut self, held: i32, edges: i32) -> Result<()> {
        self.frame(held, edges, 1., None)?;
        Ok(())
    }

    /// Accumulate fixed ticks, then share a single deadline across the render frame.
    /// Input edges belong to both the optional immediate handler and the next update.
    pub fn frame(
        &mut self,
        held: i32,
        edges: i32,
        ticks: f64,
        budget: Option<Duration>,
    ) -> Result<f32> {
        let deadline = budget.and_then(|d| Instant::now().checked_add(d));
        self.store.data_mut().deadline = deadline;
        let pressed = edges | (held & !self.keys);
        self.pending_input |= held != self.keys || pressed != 0;
        self.keys = held;
        self.input_edges |= pressed;
        self.tick_edges |= pressed;
        self.ticks += ticks;
        let carried_solve = self.physics_pending;
        let mut worked = false;
        let mut background_due = false;
        loop {
            // Never re-enter a paused guest. Resume with the value already computed,
            // so even non-idempotent calls such as spawn run exactly once.
            if let Some((task, stack)) = self.paused.take() {
                let result = self
                    .store
                    .data_mut()
                    .reply
                    .take()
                    .expect("paused host call");
                let call = stack.resume(&mut self.store, &[Val::I32(result)])?;
                self.finish(task, call);
            } else if self.pending_input {
                self.pending_input = false;
                let edges = std::mem::take(&mut self.input_edges);
                if let Some(input) = self.input {
                    self.invoke(Task::Input, input, edges)?;
                } else {
                    continue;
                }
            } else if !self.store.data().queues[0].is_empty() {
                self.batch(0);
            } else if !self.store.data().queues[1].is_empty() {
                self.batch(1);
            } else if self.physics_pending {
                // Rapier is not resumable. If the previous solve would not fit,
                // give this step a fresh slice. Always allow a first operation.
                if worked
                    && !carried_solve
                    && deadline.is_some_and(|d| {
                        d.saturating_duration_since(Instant::now()) < self.last_solve
                    })
                {
                    break;
                }
                let started = Instant::now();
                // Publish complete buffers after deferred writes. A paused guest
                // must not expose half a label or drop effects from input().
                let state = self.store.data_mut();
                std::mem::swap(&mut state.hud, &mut state.pending_hud);
                std::mem::swap(&mut state.world.effects.voxels, &mut state.pending_fx);
                state.pending_hud.clear();
                state.pending_fx.clear();
                state.world.step_until(deadline);
                self.last_solve = started.elapsed();
                background_due = true;
                self.physics_pending = false;
                self.ticks -= 1.;
            } else if !self.store.data().queues[2].is_empty()
                && (self.ticks < 1. || background_due && self.tick_edges == 0)
            {
                // Share catch-up time with background work. Never drain an
                // entire backlog ahead of a newly due update.
                background_due = false;
                self.batch(2);
            } else if self.ticks >= 1. {
                let edges = std::mem::take(&mut self.tick_edges);
                self.invoke(Task::Update, self.update, edges)?;
            } else {
                break;
            }
            worked = true;
            if self.paused.is_some() || expired(deadline) {
                break;
            }
        }
        Ok(self.ticks.min(1.) as f32)
    }
    fn invoke(&mut self, task: Task, f: TypedFunc<(), ()>, pressed: i32) -> Result<()> {
        self.store.set_fuel(WATCHDOG)?;
        let s = self.store.data_mut();
        s.held = self.keys;
        s.pressed = pressed;
        let call = f.call_resumable(&mut self.store, ())?;
        self.finish(task, call);
        Ok(())
    }
    fn finish(&mut self, task: Task, call: TypedResumableCall<()>) {
        match call {
            TypedResumableCall::Resumable(stack) => self.paused = Some((task, stack)),
            TypedResumableCall::Finished(()) => {
                if matches!(task, Task::Update) {
                    self.physics_pending = true;
                }
            }
        }
    }
    fn batch(&mut self, lane: usize) {
        let s = self.store.data_mut();
        let until = if lane == 2 && self.ticks >= 1. {
            s.deadline.map(|d| {
                let now = Instant::now();
                now + d.saturating_duration_since(now) / 4
            })
        } else {
            s.deadline
        };
        while let Some([op, a, b, c, d, e]) = s.queues[lane].pop_front() {
            s.call(op, a, b, c, d, e);
            if expired(until) {
                break;
            }
        }
    }
}
