//! Todos os sons e a música são sintetizados aqui; não há arquivos externos.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

const RATE: f32 = 22050.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    Hit,
    Kill,
    Dash,
    Fling,
    Hurt,
    Boom,
    Pick,
    Wave,
    Clank,
}
const ALL: [Sfx; 9] = [Sfx::Hit, Sfx::Kill, Sfx::Dash, Sfx::Fling, Sfx::Hurt, Sfx::Boom, Sfx::Pick, Sfx::Wave, Sfx::Clank];

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Oscilador com frequência deslizando de f0 a f1, misturado com ruído.
fn sweep(dur: f32, f0: f32, f1: f32, noise_mix: f32, square: bool, vol: f32) -> Vec<f32> {
    let n = (dur * RATE) as usize;
    let mut phase = 0.0f32;
    let mut seed = 0x1234_5678;
    let mut low = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            phase += (f0 * (f1 / f0).powf(t)) / RATE;
            let mut s = (phase * TAU).sin();
            if square {
                s = s.signum() * 0.5;
            }
            low += (noise(&mut seed) - low) * 0.35;
            let env = (1.0 - t).powi(2) * (i as f32 / 60.0).min(1.0);
            (s * (1.0 - noise_mix) + low * 1.6 * noise_mix) * env * vol
        })
        .collect()
}

fn arpeggio(notes: &[f32], each: f32) -> Vec<f32> {
    notes.iter().flat_map(|&f| sweep(each, f, f, 0.0, true, 0.6)).collect()
}

fn synth(s: Sfx) -> Vec<f32> {
    match s {
        Sfx::Hit => sweep(0.09, 320.0, 90.0, 0.35, false, 0.8),
        Sfx::Kill => sweep(0.16, 600.0, 80.0, 0.45, true, 0.7),
        Sfx::Dash => sweep(0.18, 200.0, 900.0, 0.7, false, 0.5),
        Sfx::Fling => sweep(0.28, 120.0, 700.0, 0.3, false, 0.8),
        Sfx::Hurt => sweep(0.35, 300.0, 50.0, 0.2, true, 0.9),
        Sfx::Boom => sweep(0.55, 140.0, 30.0, 0.6, false, 1.0),
        Sfx::Pick => arpeggio(&[523.0, 659.0, 784.0, 1047.0], 0.06),
        Sfx::Wave => arpeggio(&[392.0, 523.0, 784.0], 0.11),
        Sfx::Clank => sweep(0.1, 1500.0, 1100.0, 0.15, true, 0.5),
    }
}

/// Laço de 4 compassos (lá menor, fá, dó, sol) com bumbo, baixo, chimbal e arpejo.
fn music() -> Vec<f32> {
    let bpm = 138.0;
    let step = (60.0 / bpm / 4.0 * RATE) as usize; // semicolcheia
    let roots = [110.0f32, 87.31, 130.81, 98.0];
    let chords: [[f32; 4]; 4] = [
        [1.0, 1.189, 1.498, 2.0],
        [1.0, 1.26, 1.498, 2.0],
        [1.0, 1.26, 1.498, 2.0],
        [1.0, 1.26, 1.498, 2.0],
    ];
    let mut out = vec![0.0; step * 64];
    let len = out.len();
    let mut add = |at: usize, data: Vec<f32>| {
        for (i, s) in data.into_iter().enumerate() {
            out[(at + i) % len] += s;
        }
    };
    let dur = |steps: f32| steps * step as f32 / RATE;
    for bar in 0..4 {
        for s in 0..16 {
            let at = (bar * 16 + s) * step;
            let root = roots[bar];
            if s % 4 == 0 {
                add(at, sweep(0.14, 150.0, 40.0, 0.0, false, 0.75));
            }
            if s % 8 == 4 {
                add(at, sweep(0.12, 220.0, 120.0, 0.85, false, 0.4));
            }
            if s % 2 == 1 {
                add(at, sweep(0.03, 6000.0, 6000.0, 1.0, false, 0.16));
            }
            if s % 4 == 2 || s % 8 == 7 {
                add(at, sweep(dur(1.6), root / 2.0, root / 2.0, 0.0, true, 0.55));
            }
            let note = root * 4.0 * chords[bar][[0, 2, 1, 3, 2, 1, 3, 2][s % 8]];
            add(at, sweep(dur(1.2), note, note, 0.0, true, if s % 3 == 0 { 0.2 } else { 0.11 }));
        }
    }
    out
}

struct Voice {
    data: Arc<[f32]>,
    pos: f32,
    volume: f32,
    looped: bool,
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
    muted: bool,
}

impl Mixer {
    fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, out: &mut [T], channels: usize, step: f32) {
        for frame in out.chunks_mut(channels) {
            let mut sum = 0.0;
            for v in &mut self.voices {
                let i = v.pos as usize;
                if i < v.data.len() {
                    sum += v.data[i] * v.volume;
                    v.pos += step;
                    if v.looped && v.pos >= v.data.len() as f32 {
                        v.pos -= v.data.len() as f32;
                    }
                }
            }
            self.voices.retain(|v| (v.pos as usize) < v.data.len());
            let s = T::from_sample(if self.muted { 0.0 } else { sum.clamp(-1.0, 1.0) });
            frame.fill(s);
        }
    }
}

pub struct Audio {
    sfx: Vec<Arc<[f32]>>,
    mixer: Arc<Mutex<Mixer>>,
    _stream: cpal::Stream,
}

fn open<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Option<cpal::Stream> {
    let channels = config.channels as usize;
    let step = RATE / config.sample_rate as f32;
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                if let Ok(mut m) = mixer.lock() {
                    m.fill(out, channels, step);
                }
            },
            |e| log::warn!("áudio: {e}"),
            None,
        )
        .ok()
}

impl Audio {
    /// Na web precisa ser chamado depois de um clique ou tecla. Sem placa de som, devolve None.
    pub fn new() -> Option<Audio> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let stream = match format {
            cpal::SampleFormat::F32 => open::<f32>(&device, config, mixer.clone()),
            cpal::SampleFormat::I16 => open::<i16>(&device, config, mixer.clone()),
            cpal::SampleFormat::U16 => open::<u16>(&device, config, mixer.clone()),
            cpal::SampleFormat::I32 => open::<i32>(&device, config, mixer.clone()),
            _ => None,
        }?;
        stream.play().ok()?;
        mixer.lock().ok()?.voices.push(Voice { data: music().into(), pos: 0.0, volume: 0.35, looped: true });
        let sfx = ALL.iter().map(|&s| synth(s).into()).collect();
        Some(Audio { sfx, mixer, _stream: stream })
    }

    pub fn play(&self, s: Sfx) {
        let i = ALL.iter().position(|&x| x == s).unwrap_or(0);
        if let Ok(mut m) = self.mixer.lock() {
            if m.voices.len() < 24 {
                m.voices.push(Voice { data: self.sfx[i].clone(), pos: 0.0, volume: 0.5, looped: false });
            }
        }
    }

    pub fn set_muted(&self, muted: bool) {
        if let Ok(mut m) = self.mixer.lock() {
            m.muted = muted;
        }
    }
}
