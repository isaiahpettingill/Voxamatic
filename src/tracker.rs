//! A pattern is shared by reference anywhere in a song's order list.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU16, AtomicU64, Ordering},
    Arc, RwLock,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub name: String,
    pub mode: i32,
    pub pan: i32,
    pub envelope: i32,
    pub sweep: i32,
    pub period: i32,
    pub wave: [u8; 32],
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            name: "Lead".into(),
            mode: 1,
            pan: 0,
            envelope: -2,
            sweep: 0,
            period: 0,
            wave: std::array::from_fn(|i| i.min(31 - i) as u8),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub key: u8,
    pub patch: usize,
    pub level: u8,
    pub ticks: u8,
}
pub type Row = [Option<Note>; 16];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub name: String,
    pub bpm: u16,
    pub order: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub patches: Vec<Patch>,
    pub songs: Vec<Song>,
    pub patterns: Vec<Vec<Row>>,
}
impl Default for Score {
    fn default() -> Self {
        Self {
            patches: vec![
                Patch::default(),
                Patch {
                    name: "Bass".into(),
                    mode: 2,
                    envelope: 0,
                    ..Default::default()
                },
                Patch {
                    name: "Hat".into(),
                    mode: 0,
                    envelope: -1,
                    ..Default::default()
                },
            ],
            songs: vec![Song {
                name: "Track 1".into(),
                bpm: 120,
                order: vec![0],
            }],
            patterns: vec![vec![[None; 16]; 16]],
        }
    }
}
impl Score {
    pub fn snake() -> Self {
        let mut score = Self::default();
        score.songs[0].name = "Snake".into();
        score.songs[0].bpm = 90;
        for (i, key) in [64, 67, 0, 71, 69, 0, 67, 62, 64, 0, 60, 64, 62, 0, 59, 62]
            .into_iter()
            .enumerate()
        {
            let row = &mut score.patterns[0][i];
            if key != 0 {
                row[5] = Some(Note {
                    key,
                    patch: 0,
                    level: 4,
                    ticks: 8,
                });
            }
            if i % 2 == 0 {
                row[10] = Some(Note {
                    key: [48, 45, 41, 43][i / 4],
                    patch: 1,
                    level: 5,
                    ticks: 15,
                });
            }
            row[15] = Some(Note {
                key: if i % 4 == 2 { 97 } else { 117 },
                patch: 2,
                level: 2,
                ticks: 2,
            });
        }
        score
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.songs.is_empty() && !self.patches.is_empty(),
            "Empty music bank"
        );
        for song in &self.songs {
            ensure!(
                (30..=300).contains(&song.bpm)
                    && !song.order.is_empty()
                    && song.order.iter().all(|&i| i < self.patterns.len()),
                "Invalid song order or tempo"
            );
        }
        for pattern in &self.patterns {
            ensure!((1..=256).contains(&pattern.len()), "Invalid pattern length");
            for n in pattern.iter().flatten().flatten() {
                ensure!(
                    n.key <= 127 && n.patch < self.patches.len() && n.ticks > 0 && n.level <= 15,
                    "Invalid tracker note"
                );
            }
        }
        for p in &self.patches {
            ensure!(
                p.wave.iter().all(|v| *v <= 15)
                    && (0..=3).contains(&p.mode)
                    && (-1..=1).contains(&p.pan)
                    && (-7..=7).contains(&p.envelope)
                    && (-7..=7).contains(&p.sweep)
                    && (0..=7).contains(&p.period),
                "Invalid instrument"
            );
        }
        Ok(())
    }
}
impl Note {
    pub fn hz(self) -> i32 {
        (440. * 2f32.powf((self.key as f32 - 69.) / 12.)).round() as i32
    }
    pub(crate) fn trigger(self, synth: &crate::audio::Synth, p: &Patch, ch: i32) -> i32 {
        if !(0..16).contains(&ch) {
            return 0;
        }
        if ch % 4 == 2 {
            for (i, v) in p.wave.iter().enumerate() {
                synth.sample(ch / 4, i as i32, *v as i32);
            }
        }
        synth.configure(ch, p.pan, p.envelope, p.sweep, p.period);
        synth.note(ch, self.hz(), self.ticks as i32, p.mode, self.level as i32)
    }
}
// The audio callback only tries a read at buffer boundaries. Edits are
// published as complete snapshots, so it never waits on the editor.
#[derive(Default)]
pub(crate) struct Deck {
    pub score: RwLock<Option<Arc<Score>>>,
    command: AtomicU64,
    pub position: AtomicU64,
    pub mute: AtomicU16,
}
impl Deck {
    pub fn publish(&self, score: &Score) {
        let copy = Arc::new(score.clone());
        *self.score.write().unwrap() = Some(copy);
    }
    pub fn play(&self, song: i32, repeat: bool) {
        self.command.store(
            if song < 0 {
                1
            } else {
                2 + song as u64 * 2 + repeat as u64
            },
            Ordering::Release,
        );
    }
}
#[derive(Default)]
pub(crate) struct Clock {
    pub score: Option<Arc<Score>>,
    pub song: Option<usize>,
    order: usize,
    row: usize,
    repeat: bool,
    phase: u64,
    pub owned: u16,
}
impl Clock {
    pub fn sync(&mut self, deck: &Deck, rate: u32) -> u16 {
        if let Ok(score) = deck.score.try_read() {
            self.score = score.clone();
        }
        let cmd = deck.command.swap(0, Ordering::AcqRel);
        if cmd == 0 {
            return 0;
        }
        self.song = (cmd >= 2).then(|| ((cmd - 2) / 2) as usize);
        self.repeat = cmd & 1 != 0;
        self.order = 0;
        self.row = 0;
        self.phase = rate as u64 * 15;
        deck.position.store(0, Ordering::Release);
        std::mem::take(&mut self.owned)
    }
    // Four rows per beat. Preserve the fractional sample at each boundary.
    pub fn advance(&mut self, deck: &Deck, rate: u32) -> Option<&Row> {
        let song = self.score.as_ref()?.songs.get(self.song?)?;
        let period = rate as u64 * 15;
        if self.phase < period {
            self.phase += song.bpm as u64;
            return None;
        }
        self.phase = self.phase - period + song.bpm as u64;
        if self.order >= song.order.len() {
            if !self.repeat {
                self.song = None;
                deck.position.store(0, Ordering::Release);
                return None;
            }
            self.order = 0;
        }
        let pattern = &self.score.as_ref()?.patterns[song.order[self.order]];
        self.row %= pattern.len();
        let row = &pattern[self.row];
        deck.position.store(
            1 + ((self.order as u64) << 16) + self.row as u64,
            Ordering::Release,
        );
        self.row += 1;
        if self.row >= pattern.len() {
            self.order += 1;
            self.row = 0;
        }
        Some(row)
    }
}

#[test]
fn sample_clock_orders_loops_and_stops() {
    let mut s = Score::snake();
    s.patterns[0].truncate(1);
    s.patterns.push(vec![[None; 16]; 1]);
    s.songs[0].order = vec![0, 1];
    s.songs[0].bpm = 137;
    let deck = Deck::default();
    deck.publish(&s);
    let mut clock = Clock::default();
    let rate = 44_100;
    deck.play(0, true);
    clock.sync(&deck, rate);
    let mut steps = 0;
    for i in 0..rate * 3 {
        if let Some(row) = clock.advance(&deck, rate) {
            assert_eq!(i, (steps * rate * 15).div_ceil(137));
            assert_eq!(row[5].is_some(), steps % 2 == 0);
            steps += 1;
        }
    }
    assert_eq!(steps, 28);
    deck.play(-1, false);
    clock.sync(&deck, rate);
    assert!(clock.advance(&deck, rate).is_none());
    assert_eq!(deck.position.load(Ordering::Acquire), 0);
}
