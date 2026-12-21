//! Interface sounds, made in code. A small thread owns the audio device and lets go of it after a while.
use rodio::{DeviceSinkBuilder, buffer::SamplesBuffer};
use std::{num::NonZero, sync::{OnceLock, mpsc}, time::Duration};

const RATE: u32 = 48_000;
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Style { Soft, Deep, Crisp }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Click, On, Off, Done }

pub fn click(style: Style, pitch: f32) -> Vec<f32> {
    // falling tone from..to, its length, loudness of tone and tick, brightness of the tick
    let (from, to, len, body, tick, cut) = match style {
        Style::Soft => (620.0, 360.0, 0.060, 0.30, 0.10, 1700.0),
        Style::Deep => (400.0, 220.0, 0.080, 0.40, 0.07, 1100.0),
        Style::Crisp => (1400.0, 880.0, 0.028, 0.17, 0.22, 3800.0),
    };
    let (n, mut phase, mut a, mut b, mut seed) = ((RATE as f32 * (len + 0.02)) as usize, 0f32, 0f32, 0f32, 0x2545_f491u32);
    let k = 1.0 - (-std::f32::consts::TAU * cut * pitch / RATE as f32).exp();
    let env = |t: f32, rise: f32, len: f32| if t < rise { t / rise } else { (-(t - rise) * 5.0 / len).exp() };
    (0..n).map(|i| {
        let t = i as f32 / RATE as f32;
        phase += std::f32::consts::TAU * from * pitch * (to / from as f32).powf((t / len).min(1.0)) / RATE as f32;
        seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
        a += k * (seed as f32 / u32::MAX as f32 * 2.0 - 1.0 - a);
        b += k * (a - b);
        let end = ((n - i) as f32 / 480.0).min(1.0); // fade so it never ends with a pop
        (phase.sin() * body * env(t, 0.004, len) + b * 2.2 * tick * env(t, 0.002, 0.012)) * end
    }).collect()
}
fn done() -> Vec<f32> {
    (0..RATE as usize * 45 / 100).map(|i| {
        let t = i as f32 / RATE as f32;
        [(587.3, 0.0), (880.0, 0.09)].iter().map(|&(f, at): &(f32, f32)| {
            let u = t - at;
            if u < 0.0 { 0.0 } else { (u / 0.012).min(1.0) * (-u * 13.0).exp() * (std::f32::consts::TAU * f * u).sin() * 0.13 }
        }).sum()
    }).collect()
}

static TX: OnceLock<mpsc::Sender<Vec<f32>>> = OnceLock::new();
pub fn start() {
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    if TX.set(tx).is_err() { return; }
    std::thread::spawn(move || while let Ok(first) = rx.recv() {
        let Ok(mut sink) = DeviceSinkBuilder::open_default_sink() else { continue };
        sink.log_on_drop(false);
        let mut next = Some(first);
        while let Some(s) = next {
            sink.mixer().add(SamplesBuffer::new(NonZero::new(1).unwrap(), NonZero::new(RATE).unwrap(), s));
            next = rx.recv_timeout(Duration::from_secs(30)).ok();
        }
    });
}
/// Silent until `start` was called, so tests never make a noise.
pub fn play(kind: Kind, style: Style, volume: u32) {
    let Some(tx) = TX.get() else { return };
    let gain = volume as f32 / 100.0;
    let mut s = match kind { Kind::Click => click(style, 1.0), Kind::On => click(style, 1.12), Kind::Off => click(style, 0.9), Kind::Done => done() };
    s.iter_mut().for_each(|x| *x *= gain);
    _ = tx.send(s);
}
