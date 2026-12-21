use crate::{model::Scene, physics::World};
use anyhow::{ensure, Result};
use wasmi::{
    Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub ch: char,
    pub rgb: [u8; 3],
}
struct State {
    hud: Vec<Glyph>,
    world: World,
    limits: StoreLimits,
    held: i32,
    pressed: i32,
    seed: u32,
    cost: i32,
}
impl State {
    fn call(&mut self, op: i32, a: i32, b: i32, c: i32, d: i32, e: i32) -> i32 {
        self.cost -= match op {
            6 | 7 | 15 => 128,
            // Old cartridges can target fragments by the original asset ID.
            // Solid fragments exit strike before any geometry work.
            8 if self
                .world
                .entities
                .get(&a)
                .is_some_and(|e| e.join != crate::model::Join::Solid) =>
            {
                1536
            }
            18 => 256,
            _ => 1,
        };
        if self.cost < 0 {
            return 0;
        }
        let w = &mut self.world;
        match op {
            0 => self.held,
            1 => self.pressed,
            2 => w.tick as i32,
            3 => w.entities.get(&a).map_or(0, |x| x.asset as i32 + 1),
            4 => w
                .entities
                .get(&a)
                .and_then(|x| w.position(x).get(b as usize).copied())
                .unwrap_or_default()
                .round() as i32,
            5 => w.motion(a, [b as f32, c as f32, d as f32], e != 0) as i32,
            6 => w.spawn(a as usize, [b, c, d], e != 0, None),
            7 => w.remove(a) as i32,
            8 => w.strike(a, [b, c, d], e) as i32,
            9 => {
                w.camera = [a as f32, b as f32, c as f32];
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
            16 if self.hud.len() < 512 && (32..127).contains(&c) => {
                self.hud.push(Glyph {
                    x: a,
                    y: b,
                    ch: c as u8 as char,
                    rgb: [(d >> 16) as u8, (d >> 8) as u8, d as u8],
                });
                1
            }
            17 => {
                let Some(body) = w.entities.get(&a) else {
                    return 0;
                };
                let p = w.position(body);
                let vel = w.velocity(a).unwrap();
                let lead = e.clamp(0, 500) as f32 / 1000.;
                w.camera = [
                    p[0] + b as f32 + lead * vel[0],
                    p[1] + c as f32,
                    p[2] + d as f32 + lead * vel[2],
                ];
                1
            }
            18 => {
                let Some(origin) = w.entities.get(&a) else {
                    return 0;
                };
                let p = w.position(origin);
                let radius = b.clamp(0, 4096) as f32;
                w.entities
                    .iter()
                    .filter(|(&id, body)| id != a && body.join != crate::model::Join::Solid)
                    .filter_map(|(&id, body)| {
                        let q = w.position(body);
                        let d2 = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>();
                        (d2 <= radius * radius).then_some((id, d2))
                    })
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map_or(0, |x| x.0)
            }
            _ => 0,
        }
    }
}
pub struct Game {
    store: Store<State>,
    update: TypedFunc<(), ()>,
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
                s.data_mut().call(op, a, b, c, d, e)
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
                world: World::new(scene)?,
                hud: vec![],
                limits,
                held: 0,
                pressed: 0,
                seed: 42,
                cost: 8192,
            },
        );
        store.limiter(|s| &mut s.limits);
        store.set_fuel(1_000_000)?;
        let instance = linker.instantiate(&mut store, &module)?.start(&mut store)?;
        if instance.get_export(&store, "init").is_some() {
            instance
                .get_typed_func::<(), ()>(&store, "init")?
                .call(&mut store, ())?;
        }
        ensure!(store.data().cost >= 0, "Init host call budget exceeded");
        let update = instance.get_typed_func(&store, "update")?;
        Ok(Self { store, update })
    }
    pub fn hud(&self) -> &[Glyph] {
        &self.store.data().hud
    }
    pub fn world(&self) -> &World {
        &self.store.data().world
    }
    pub fn step(&mut self, held: i32, edges: i32) -> Result<()> {
        self.store.set_fuel(1_000_000)?;
        let s = self.store.data_mut();
        s.cost = 8192;
        s.hud.clear();
        s.pressed = edges | (held & !s.held);
        s.held = held;
        self.update.call(&mut self.store, ())?;
        ensure!(self.store.data().cost >= 0, "Host call budget exceeded");
        self.store.data_mut().world.step();
        Ok(())
    }
}
