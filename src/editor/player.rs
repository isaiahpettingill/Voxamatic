//! Keep a complete render snapshot available while the solver is running.
use super::*;
use crate::{
    effects::Voxel,
    script::{Glyph, FRAME_SLICE},
};
use anyhow::Result;

pub(super) struct Snapshot {
    pub origin: Point,
    pub camera: [f64; 3],
    pub view: Option<[f32; 3]>,
    pub tick: u32,
    pub bodies: usize,
    pub watches: [i32; 16],
    pub trace: std::collections::VecDeque<[i32; 3]>,
    pub queues: [usize; 3],
    pub models: Vec<(Arc<Cells>, Point, bool)>,
    pub effects: Vec<Voxel>,
    pub hud: Vec<Glyph>,
}
impl Snapshot {
    fn capture(game: &Game, alpha: f32) -> Self {
        let w = game.world();
        let (watches, trace, queues) = game.debug();
        Self {
            origin: w.origin,
            camera: w.camera,
            view: game.view(),
            tick: w.tick,
            bodies: w.entities.len(),
            watches,
            trace,
            queues,
            models: w
                .entities
                .values()
                .filter_map(|e| {
                    let p = w.visible_position(e, alpha);
                    if (0..3).any(|i| (p[i] as f64 - w.camera[i]).abs() > 256.) {
                        return None;
                    }
                    Some((e.cells.clone(), p, w.dynamic(e)))
                })
                .collect(),
            effects: w.effects.visible(alpha).collect(),
            hud: game.hud().to_vec(),
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Mailbox {
    pending: Option<(i32, i32, f64)>,
    ready: Option<Result<Snapshot>>,
    quit: bool,
}
pub(super) struct Player {
    pub image: Snapshot,
    synth: crate::audio::Synth,
    #[cfg(target_arch = "wasm32")]
    game: Game,
    #[cfg(not(target_arch = "wasm32"))]
    shared: Arc<std::sync::Mutex<Mailbox>>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: std::thread::JoinHandle<()>,
}
impl Player {
    pub fn new(game: Game) -> Result<Self> {
        let image = Snapshot::capture(&game, 1.);
        let synth = game.synth();
        #[cfg(target_arch = "wasm32")]
        {
            Ok(Self { image, synth, game })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let shared = Arc::new(std::sync::Mutex::new(Mailbox::default()));
            let inbox = shared.clone();
            let worker = std::thread::Builder::new()
                .name("simulation".into())
                .spawn(move || {
                    let mut game = game;
                    loop {
                        let request = {
                            let mut lock = inbox.lock().unwrap();
                            if lock.quit {
                                return;
                            }
                            lock.pending.take()
                        };
                        let Some((held, edges, ticks)) = request else {
                            std::thread::park();
                            continue;
                        };
                        let frame = game
                            .frame(held, edges, ticks, Some(FRAME_SLICE))
                            .map(|alpha| Snapshot::capture(&game, alpha));
                        let failed = frame.is_err();
                        let previous = inbox.lock().unwrap().ready.replace(frame);
                        drop(previous);
                        if failed {
                            return;
                        }
                    }
                })?;
            Ok(Self {
                image,
                synth,
                worker,
                shared,
            })
        }
    }
    pub fn audio(&self) -> Option<crate::audio::Output> {
        self.synth.open()
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn submit(&self, held: i32, edges: i32, ticks: f64) {
        let mut lock = self.shared.lock().unwrap();

        // Never build a FIFO of obsolete input states. Keep every pressed
        // bit, the latest held state and the elapsed simulation time.
        let (_, pressed, elapsed) = lock.pending.unwrap_or_default();
        lock.pending = Some((held, pressed | edges, elapsed + ticks));
        drop(lock);
        self.worker.thread().unpark();
    }
    pub fn advance(&mut self, held: i32, edges: i32, ticks: f64) -> Result<()> {
        #[cfg(target_arch = "wasm32")]
        {
            let alpha = self.game.frame(held, edges, ticks, Some(FRAME_SLICE))?;
            self.image = Snapshot::capture(&self.game, alpha);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.submit(held, edges, ticks);
            let ready = self.shared.lock().unwrap().ready.take();
            if let Some(frame) = ready {
                self.image = frame?;
            } else if self.worker.is_finished() {
                anyhow::bail!("Simulation thread stopped");
            }
        }
        Ok(())
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Player {
    fn drop(&mut self) {
        self.shared.lock().unwrap().quit = true;
        self.worker.thread().unpark();
    }
}
