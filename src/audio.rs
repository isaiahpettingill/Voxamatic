//! Four independent handheld-style APUs. Note triggers are mailboxes.
//! The audio callback never waits on the VM or the editor.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    atomic::{AtomicU64, AtomicU8, Ordering},
    Arc,
};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Output = cpal::Stream;

// CPAL schedules overlapping Web Audio buffers. Closing the context from
// Stop leaves their completion handlers trying to queue into a closed context.
// Keep a single stream for the page and switch the active cartridge instead.
#[cfg(target_arch = "wasm32")]
thread_local! {
    static STREAM:std::cell::RefCell<Option<cpal::Stream>>=const {std::cell::RefCell::new(None)};
    static PLAYING:std::cell::RefCell<Option<Synth>>=const {std::cell::RefCell::new(None)};
}
#[cfg(target_arch = "wasm32")]
pub(crate) struct Output {
    synth: Synth,
}
#[cfg(target_arch = "wasm32")]
impl Drop for Output {
    fn drop(&mut self) {
        PLAYING.with_borrow_mut(|current| {
            if current
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(&s.0, &self.synth.0))
            {
                *current = None;
                STREAM.with_borrow(|stream| {
                    if let Some(stream) = stream {
                        let _ = stream.pause();
                    }
                });
            }
        });
    }
}

#[derive(Default, Clone)]
pub(crate) struct Synth(Arc<[Chip; 4]>, pub Arc<crate::tracker::Deck>);
struct Chip {
    trigger: [AtomicU64; 4],
    settings: [AtomicU64; 4],
    ram: [AtomicU8; 32],
}
impl Default for Chip {
    fn default() -> Self {
        Self {
            trigger: Default::default(),
            settings: Default::default(),
            ram: std::array::from_fn(|i| AtomicU8::new(i.min(31 - i) as u8)),
        }
    }
}
fn trigger_bits(hz: i32, ticks: i32, mode: i32, level: i32) -> u64 {
    1 << 63
        | hz.clamp(0, 20000) as u64
        | ((ticks.clamp(0, 65535) as u64) << 16)
        | ((mode.clamp(0, 3) as u64) << 32)
        | ((level.clamp(0, 15) as u64) << 40)
}
fn settings_bits(pan: i32, envelope: i32, sweep: i32, period: i32) -> u64 {
    pan.signum() as u8 as u64
        | ((envelope.clamp(-7, 7) as u8 as u64) << 8)
        | ((sweep.clamp(-7, 7) as u8 as u64) << 16)
        | ((period.clamp(0, 7) as u64) << 24)
}
impl Synth {
    fn voice(&self, index: i32) -> Option<(&Chip, usize)> {
        Some((self.0.get(index as usize / 4)?, index as usize % 4))
    }
    pub fn sample(&self, chip: i32, index: i32, value: i32) -> i32 {
        let Some(slot) = self
            .0
            .get(chip as usize)
            .and_then(|c| c.ram.get(index as usize))
        else {
            return 0;
        };
        slot.store(value.clamp(0, 15) as u8, Ordering::Release);
        1
    }
    pub fn configure(&self, index: i32, pan: i32, envelope: i32, sweep: i32, period: i32) -> i32 {
        let Some((chip, n)) = self.voice(index) else {
            return 0;
        };
        let settings = settings_bits(pan, envelope, sweep, period);
        chip.settings[n].store(settings, Ordering::Release);
        1
    }
    pub fn note(&self, index: i32, hz: i32, ticks: i32, mode: i32, level: i32) -> i32 {
        let Some((chip, n)) = self.voice(index) else {
            return 0;
        };
        let bits = trigger_bits(hz, ticks, mode, level);
        chip.trigger[n].store(bits, Ordering::Release);
        1
    }
    #[cfg(target_arch = "wasm32")]
    pub fn open(&self) -> Option<Output> {
        STREAM.with_borrow_mut(|stream| {
            if let Some(s) = stream {
                // Resume the existing schedule. Calling play again would start
                // a second pair of buffer callbacks.
                let cpal::platform::StreamInner::WebAudio(web) = s.as_inner();
                let _ = web.audio_context().resume().ok()?;
            } else {
                *stream = Some(self.device_stream()?);
            }
            PLAYING.with_borrow_mut(|p| *p = Some(self.clone()));
            Some(Output {
                synth: self.clone(),
            })
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&self) -> Option<Output> {
        self.device_stream()
    }
    fn device_stream(&self) -> Option<cpal::Stream> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        match config.sample_format() {
            cpal::SampleFormat::F32 => self.stream::<f32>(device, config.into()),
            cpal::SampleFormat::I16 => self.stream::<i16>(device, config.into()),
            cpal::SampleFormat::U16 => self.stream::<u16>(device, config.into()),
            _ => None,
        }
    }
    fn stream<T: cpal::SizedSample + cpal::FromSample<f32>>(
        &self,
        device: cpal::Device,
        config: cpal::StreamConfig,
    ) -> Option<cpal::Stream> {
        #[cfg(not(target_arch = "wasm32"))]
        let synth = self.clone();
        #[cfg(target_arch = "wasm32")]
        let mut previous = None::<Synth>;
        let rate = config.sample_rate.0;
        let channels = config.channels as usize;
        let mut mixer = Mixer::default();
        let output = device
            .build_output_stream(
                &config,
                move |samples: &mut [T], _| {
                    #[cfg(target_arch = "wasm32")]
                    let synth = {
                        let Some(active) = PLAYING.with_borrow(Clone::clone) else {
                            samples.fill(T::from_sample(0.0));
                            return;
                        };
                        if !previous
                            .as_ref()
                            .is_some_and(|p| Arc::ptr_eq(&p.0, &active.0))
                        {
                            mixer = Mixer::default();
                            previous = Some(active.clone());
                        }
                        active
                    };
                    mixer.sync(&synth, rate);
                    for frame in samples.chunks_exact_mut(channels) {
                        mixer.sequence(&synth, rate);
                        let [l, r] = mixer.next();
                        frame.fill(T::from_sample((l + r) * 0.5));
                        if channels >= 2 {
                            frame[0] = T::from_sample(l);
                            frame[1] = T::from_sample(r);
                        }
                    }
                },
                |err| eprintln!("Audio output failed {err}"),
                None,
            )
            .ok()?;
        output.play().ok()?;
        Some(output)
    }
}
#[derive(Default)]
struct Mixer {
    clock: crate::tracker::Clock,
    voices: [[Voice; 4]; 4],
    ram: [[u8; 32]; 4],
}
impl Mixer {
    fn sync(&mut self, synth: &Synth, rate: u32) {
        for (i, chip) in synth.0.iter().enumerate() {
            if self.clock.owned & (1 << (i * 4 + 2)) == 0 {
                self.ram[i] = std::array::from_fn(|k| chip.ram[k].load(Ordering::Acquire));
            }
        }
        let stop = self.clock.sync(&synth.1, rate);
        let mute = synth.1.mute.load(Ordering::Acquire);
        for ch in 0..16 {
            let mask = 1 << ch;
            if (stop | mute) & mask != 0 {
                self.voices[ch / 4][ch % 4].remaining = 0;
            }
            if self.consume(synth, ch, rate) {
                self.clock.owned &= !mask;
            }
        }
    }
    fn consume(&mut self, synth: &Synth, ch: usize, rate: u32) -> bool {
        let (i, n) = (ch / 4, ch % 4);
        let chip = &synth.0[i];
        let bits = chip.trigger[n].swap(0, Ordering::AcqRel);
        if bits == 0 {
            return false;
        }
        if n == 2 {
            self.ram[i] = std::array::from_fn(|k| chip.ram[k].load(Ordering::Acquire));
        }
        self.voices[i][n] = Voice::new(bits, chip.settings[n].load(Ordering::Acquire), rate, n);
        true
    }
    fn sequence(&mut self, synth: &Synth, rate: u32) {
        let Some(&row) = self.clock.advance(&synth.1, rate) else {
            return;
        };
        let mute = synth.1.mute.load(Ordering::Acquire);
        for (ch, note) in row.into_iter().enumerate() {
            let Some(note) = note else { continue };
            if mute & (1 << ch) != 0 {
                continue;
            }
            let patch = &self.clock.score.as_ref().unwrap().patches[note.patch];
            // Tracker events must never consume or overwrite a pending SFX command.
            if ch % 4 == 2 {
                self.ram[ch / 4] = patch.wave;
            }
            let bits = trigger_bits(note.hz(), note.ticks as i32, patch.mode, note.level as i32);
            let settings = settings_bits(patch.pan, patch.envelope, patch.sweep, patch.period);
            self.voices[ch / 4][ch % 4] = Voice::new(bits, settings, rate, ch % 4);
            self.clock.owned |= 1 << ch;
        }
    }
    fn next(&mut self) -> [f32; 2] {
        let mut stereo = [0.; 2];
        for (chip, ram) in self.voices.iter_mut().zip(&self.ram) {
            for (n, v) in chip.iter_mut().enumerate() {
                if v.remaining == 0 {
                    continue;
                }
                let value = v.sample(n, ram);
                if v.pan <= 0 {
                    stereo[0] += value
                }
                if v.pan >= 0 {
                    stereo[1] += value
                }
            }
        }
        stereo.map(|x| x / (1. + x.abs()))
    }
}
#[derive(Default)]
struct Voice {
    phase: f32,
    step: f32,
    remaining: u64,
    level: i8,
    mode: usize,
    pan: i8,
    lfsr: u16,
    envelope: i8,
    sweep: i8,
    env_timer: u32,
    sweep_timer: u32,
    env_period: u32,
    sweep_period: u32,
}
impl Voice {
    fn new(bits: u64, settings: u64, rate: u32, n: usize) -> Self {
        let hz = (bits & 65535) as u32;
        let envelope = (settings >> 8) as i8;
        let sweep = (settings >> 16) as i8;
        Self {
            step: hz as f32 / rate as f32,
            remaining: if hz == 0 {
                0
            } else {
                ((bits >> 16) & 65535) * rate as u64 / 60
            },
            level: (bits >> 40) as i8,
            mode: ((bits >> 32) & 3) as usize,
            pan: settings as i8,
            lfsr: 0x7fff,
            envelope,
            sweep,
            env_period: if n == 2 {
                0
            } else {
                rate * envelope.unsigned_abs() as u32 / 64
            },
            sweep_period: if n == 0 && sweep != 0 {
                rate * (settings >> 24) as u32 / 128
            } else {
                0
            },
            ..Self::default()
        }
    }
    fn sample(&mut self, n: usize, ram: &[u8; 32]) -> f32 {
        self.remaining -= 1;
        if self.env_period != 0 {
            self.env_timer += 1;
            if self.env_timer >= self.env_period {
                self.env_timer = 0;
                self.level = (self.level + self.envelope.signum()).clamp(0, 15);
            }
        }
        if self.sweep_period != 0 {
            self.sweep_timer += 1;
            if self.sweep_timer >= self.sweep_period {
                self.sweep_timer = 0;
                self.step += self.step * self.sweep.signum() as f32
                    / (1 << self.sweep.unsigned_abs()) as f32;
                if self.step >= 0.5 {
                    self.remaining = 0;
                    return 0.;
                }
            }
        }
        self.phase += self.step;
        while self.phase >= 1. {
            self.phase -= 1.;
            if n == 3 {
                let feedback = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                self.lfsr = (self.lfsr >> 1) | (feedback << 14);
                if self.mode & 1 != 0 {
                    self.lfsr = (self.lfsr & !(1 << 6)) | (feedback << 6)
                }
            }
        }
        let sample = match n {
            0 | 1 => {
                if self.phase < [0.125, 0.25, 0.5, 0.75][self.mode] {
                    1.
                } else {
                    -1.
                }
            }
            2 => ram[(self.phase * 32.) as usize] as f32 / 7.5 - 1.,
            _ => {
                if self.lfsr & 1 == 0 {
                    1.
                } else {
                    -1.
                }
            }
        };
        sample * (self.level as f32 / 100.) * (self.remaining as f32 / 96.).min(1.)
    }
}
#[test]
fn four_chips_isolate_wave_ram_pan_and_all_sixteen_channels() {
    let synth = Synth::default();
    let mut mix = Mixer::default();
    for chip in 0..4 {
        synth.sample(chip, 0, chip + 1);
        for n in 0..4 {
            synth.configure(chip * 4 + n, -1, -1, 2, 1);
            assert_eq!(synth.note(chip * 4 + n, 440, 2, 2, 15), 1);
        }
    }
    assert_eq!(synth.note(16, 440, 1, 2, 15), 0);
    mix.sync(&synth, 48000);
    for i in 0..4 {
        assert_eq!(mix.ram[i][0], i as u8 + 1);
    }
    assert!(mix.voices.iter().flatten().all(|v| v.remaining == 1600));
    for _ in 0..800 {
        assert_eq!(mix.next()[1], 0.)
    }
    for chip in &mix.voices {
        assert!(chip[0].step > chip[1].step);
        assert_eq!(chip[1].level, 14);
        assert_eq!(chip[2].level, 15);
        assert_ne!(chip[3].lfsr, 0x7fff);
    }
    for _ in 0..800 {
        mix.next();
    }
    assert_eq!(mix.next(), [0.; 2]);
}
