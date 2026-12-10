//! Live equipment and gauge synthesis recipes plus fallback WAV clip synthesis.

use std::f32::consts::{PI, TAU};

use hearken::audio::ClipSource;
use hearken::synth::fundsp::prelude32::*;
use hearken::synth::{wav_bytes, Params, SAMPLE_RATE};
use hearken::MadeClips;

const SR: f32 = SAMPLE_RATE as f32;

/// All non-band built-in clip keys synthesized by [`builtin_clips`].
pub const BUILTIN_CLIP_KEYS: &[&str] = &[
    "sfx/horn",
    "sfx/backup_beeper",
    "sfx/dig_dirt",
    "sfx/dig_rock",
    "sfx/dump_gravel",
    "sfx/concrete_pour",
    "sfx/concrete_vibrator",
    "sfx/crane_latch",
    "sfx/steel_clank",
    "sfx/utility_strike",
    "sfx/phase_complete",
    "sfx/radio_squelch",
    "sfx/beacon_ping",
    "sfx/hydraulic_loop",
    "sfx/diesel_idle",
    "ambience/site_bed",
    "ambience/wind",
    "ambience/rain",
    "music/title",
    "music/office",
    "music/tier1_grade",
    "music/tier2_municipal",
    "music/tier3_commercial",
    "music/tier4_civil",
    "music/tier5_mega",
    "music/emergency",
];

#[inline]
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[inline]
fn norm_rpm(raw: f32) -> f32 {
    if !raw.is_finite() {
        return 0.25;
    }
    if raw > 2.0 {
        ((raw - 600.0) / 1800.0).clamp(0.0, 1.0)
    } else {
        raw.clamp(0.0, 1.0)
    }
}

/// Live diesel engine voice controlled by `rpm`, `load`, and `heavy`.
///
/// `rpm` accepts either normalized `0.0..=1.0` or engine RPM `600..=2400`.
/// `load` (`0.0..=1.0`) opens combustion harmonics, exhaust rumble, and turbo whine.
/// `heavy` (`0.0..=1.0`) lowers fundamental firing frequency for heavier blocks.
pub fn diesel_engine(p: &Params) -> Box<dyn AudioUnit> {
    let rpm = p.get("rpm");
    let load = p.get("load");
    let heavy = p.get("heavy");

    let fire_hz = (var(&rpm) | var(&heavy))
        >> map(|i: &Frame<f32, U2>| {
            let r = norm_rpm(i[0]);
            let h = clamp_finite(i[1], 0.0, 1.0, 0.0);
            (14.0 + r * 38.0 - h * 5.0).clamp(9.0, 75.0)
        })
        >> follow(0.025);

    let combustion = (((fire_hz.clone() * 0.5) >> sine()) * 0.45
        + (fire_hz.clone() >> saw()) * 0.35
        + ((fire_hz | dc(0.32)) >> pulse()) * 0.25)
        >> shape(Tanh(1.6));

    let cutoff_hz = (var(&rpm) | var(&load) | var(&heavy))
        >> map(|i: &Frame<f32, U3>| {
            let r = norm_rpm(i[0]);
            let l = clamp_finite(i[1], 0.0, 1.0, 0.2);
            let h = clamp_finite(i[2], 0.0, 1.0, 0.0);
            (110.0 + r * 360.0 + l * 420.0 - h * 45.0).clamp(60.0, 2200.0)
        })
        >> follow(0.025);

    let body = (combustion | cutoff_hz | dc(0.9)) >> lowpass();

    let exhaust_hz =
        var_fn(&rpm, |r| (75.0 + norm_rpm(r) * 160.0).clamp(40.0, 600.0)) >> follow(0.03);
    let exhaust = (pink() | exhaust_hz | dc(1.6)) >> bandpass();
    let exhaust_gain =
        var_fn(&load, |l| 0.14 + clamp_finite(l, 0.0, 1.0, 0.2) * 0.24) >> follow(0.03);

    let turbo_hz = var_fn(&rpm, |r| 1400.0 + norm_rpm(r) * 2200.0) >> follow(0.03);
    let turbo_gain = (var(&rpm) | var(&load))
        >> map(|i: &Frame<f32, U2>| norm_rpm(i[0]) * clamp_finite(i[1], 0.0, 1.0, 0.0) * 0.035)
        >> follow(0.03);
    let turbo = (turbo_hz >> sine()) * turbo_gain;

    Box::new((body * 0.45 + exhaust * exhaust_gain + turbo) >> dcblock() >> clip_to(-0.95, 0.95))
}

/// Live hydraulic pump and relief-valve voice controlled by `strain` and `speed`.
pub fn hydraulic_system(p: &Params) -> Box<dyn AudioUnit> {
    let strain = p.get("strain");
    let speed = p.get("speed");

    let pump_hz = (var(&strain) | var(&speed))
        >> map(|i: &Frame<f32, U2>| {
            let st = clamp_finite(i[0], 0.0, 1.0, 0.0);
            let sp = clamp_finite(i[1], 0.0, 1.0, 0.0);
            (240.0 + sp * 420.0 + st * 260.0).clamp(120.0, 1600.0)
        })
        >> follow(0.02);

    let tone = (pump_hz.clone() >> saw()) * 0.35 + ((pump_hz.clone() * 1.015) >> triangle()) * 0.25;
    let tone_filt = (tone | (pump_hz * 2.2) | dc(1.4)) >> lowpass();

    let hiss_hz =
        var_fn(&strain, |s| 800.0 + clamp_finite(s, 0.0, 1.0, 0.0) * 1800.0) >> follow(0.02);
    let hiss = (pink() | hiss_hz | dc(2.2)) >> bandpass();

    let gain = (var(&strain) | var(&speed))
        >> map(|i: &Frame<f32, U2>| {
            let st = clamp_finite(i[0], 0.0, 1.0, 0.0);
            let sp = clamp_finite(i[1], 0.0, 1.0, 0.0);
            (sp.max(st * 0.65) * 0.42).clamp(0.0, 0.45)
        })
        >> follow(0.025);

    Box::new(((tone_filt * 0.55 + hiss * 0.65) * gain) >> dcblock() >> clip_to(-0.95, 0.95))
}

/// Live vibratory compactor drum voice controlled by `freq`, `density`, and `active`.
pub fn compactor_drum(p: &Params) -> Box<dyn AudioUnit> {
    let freq = p.get("freq");
    let density = p.get("density");
    let active = p.get("active");

    let drum_hz = var_fn(&freq, |f| {
        if !f.is_finite() {
            32.0
        } else if f > 2.0 {
            f.clamp(18.0, 90.0)
        } else {
            26.0 + f.clamp(0.0, 1.0) * 28.0
        }
    }) >> follow(0.02);

    let eccentric = ((drum_hz.clone() >> sine()) * 0.55
        + ((drum_hz.clone() * 2.0) >> triangle()) * 0.3)
        >> shape(Tanh(1.4));

    let pulse_mod = (drum_hz >> sine()) * 0.45 + 0.55;
    let shell_hz =
        var_fn(&density, |d| 140.0 + clamp_finite(d, 0.0, 1.0, 0.5) * 260.0) >> follow(0.03);
    let shell = ((pink() | shell_hz | dc(3.0)) >> bandpass()) * pulse_mod;
    let shell_mix =
        var_fn(&density, |d| 0.25 + clamp_finite(d, 0.0, 1.0, 0.5) * 0.55) >> follow(0.03);

    let amp = var_fn(&active, |a| clamp_finite(a, 0.0, 1.0, 0.0) * 0.48) >> follow(0.025);

    Box::new(((eccentric * 0.65 + shell * shell_mix) * amp) >> dcblock() >> clip_to(-0.95, 0.95))
}

/// Live concrete mixer drum rotation voice controlled by `rpm` and `slump`.
pub fn mixer_drum(p: &Params) -> Box<dyn AudioUnit> {
    let rpm = p.get("rpm");
    let slump = p.get("slump");

    let slosh_hz = var_fn(&rpm, |r| {
        let nr = if !r.is_finite() {
            0.0
        } else if r > 1.5 {
            (r / 20.0).clamp(0.0, 1.0)
        } else {
            r.clamp(0.0, 1.0)
        };
        0.35 + nr * 1.45
    }) >> follow(0.04);

    let slosh_env = (slosh_hz >> sine()) * 0.38 + 0.62;
    let rumble_hz = var_fn(&slump, |s| {
        240.0 + (1.0 - clamp_finite(s, 0.0, 1.0, 0.7)) * 320.0
    }) >> follow(0.04);
    let gravel = ((brown() | rumble_hz | dc(0.9)) >> lowpass()) * slosh_env;

    let scrape_hz = var_fn(&slump, |s| {
        650.0 + (1.0 - clamp_finite(s, 0.0, 1.0, 0.7)) * 1100.0
    }) >> follow(0.04);
    let scrape = (pink() | scrape_hz | dc(2.4)) >> bandpass();
    let scrape_gain = var_fn(&slump, |s| {
        0.08 + (1.0 - clamp_finite(s, 0.0, 1.0, 0.7)) * 0.35
    }) >> follow(0.04);

    let drive_amp = var_fn(&rpm, |r| {
        let nr = if !r.is_finite() {
            0.0
        } else if r > 1.5 {
            (r / 20.0).clamp(0.0, 1.0)
        } else {
            r.clamp(0.0, 1.0)
        };
        (nr * 0.55).clamp(0.0, 0.55)
    }) >> follow(0.04);

    Box::new(
        ((gravel * 0.55 + scrape * scrape_gain) * drive_amp) >> dcblock() >> clip_to(-0.95, 0.95),
    )
}

/// Live grade-laser audio gauge controlled by `offset` (meters) and `active`.
///
/// Within `+-0.03` meters the gauge holds a steady center tone; outside tolerance
/// it pulses higher above grade or lower below grade.
pub fn grade_laser(p: &Params) -> Box<dyn AudioUnit> {
    let offset = p.get("offset");
    let active = p.get("active");

    let tone_hz = var_fn(&offset, |o| {
        if !o.is_finite() || o.abs() <= 0.03 {
            587.33
        } else if o > 0.03 {
            660.0 + (o - 0.03).min(1.5) * 260.0
        } else {
            (494.0 - (-o - 0.03).min(1.5) * 160.0).max(180.0)
        }
    }) >> follow(0.015);

    let on_grade = var_fn(&offset, |o| {
        if !o.is_finite() || o.abs() <= 0.03 {
            1.0
        } else {
            0.0
        }
    }) >> follow(0.015);

    let pulse_hz = var_fn(&offset, |o| {
        if !o.is_finite() || o.abs() <= 0.03 {
            2.0
        } else {
            2.5 + o.abs().min(1.5) * 5.5
        }
    }) >> follow(0.02);

    let pulse_wave =
        (pulse_hz >> sine()) >> shape_fn(|x| if x >= 0.0 { 1.0 } else { 0.08 }) >> lowpole_hz(90.0);
    let gate = on_grade.clone() + (1.0 - on_grade) * pulse_wave;

    let tone = (tone_hz.clone() >> sine()) * 0.72 + ((tone_hz * 2.0) >> sine()) * 0.14;
    let amp = var_fn(&active, |a| clamp_finite(a, 0.0, 1.0, 0.0) * 0.24) >> follow(0.015);

    Box::new((tone * gate * amp) >> clip_to(-0.95, 0.95))
}

/// Live buried-utility locator gauge controlled by `proximity` (`0..=1`) and `kind_pitch`.
pub fn utility_locator(p: &Params) -> Box<dyn AudioUnit> {
    let proximity = p.get("proximity");
    let kind_pitch = p.get("kind_pitch");

    let carrier_hz = var_fn(&kind_pitch, |k| {
        if !k.is_finite() || k <= 0.0 {
            520.0
        } else if k > 20.0 {
            k.clamp(120.0, 2400.0)
        } else {
            360.0 + k.clamp(0.0, 4.0) * 200.0
        }
    }) >> follow(0.02);

    let ping_hz =
        var_fn(&proximity, |pr| 1.2 + clamp_finite(pr, 0.0, 1.0, 0.0) * 9.5) >> follow(0.02);
    let ping_gate =
        (ping_hz >> sine()) >> shape_fn(|x| if x > 0.35 { 1.0 } else { 0.0 }) >> lowpole_hz(80.0);

    let amp = var_fn(&proximity, |pr| clamp_finite(pr, 0.0, 1.0, 0.0) * 0.28) >> follow(0.02);
    let tone = (carrier_hz.clone() >> sine()) * 0.75 + ((carrier_hz * 1.5) >> sine()) * 0.15;

    Box::new((tone * ping_gate * amp) >> clip_to(-0.95, 0.95))
}

/// Live crane Load Moment Indicator (LMI) alarm controlled by `load_ratio`.
///
/// Silent below `0.85`, slow warning tone from `0.85..1.0`, fast high alarm at `>= 1.0`.
pub fn lmi_alarm(p: &Params) -> Box<dyn AudioUnit> {
    let load_ratio = p.get("load_ratio");

    let gain = var_fn(&load_ratio, |r| {
        let r = clamp_finite(r, 0.0, 2.0, 0.0);
        if r < 0.85 {
            0.0
        } else if r < 1.0 {
            0.22
        } else {
            0.32
        }
    }) >> follow(0.015);

    let beep_hz = var_fn(&load_ratio, |r| {
        let r = clamp_finite(r, 0.0, 2.0, 0.0);
        if r >= 1.0 {
            7.5
        } else {
            2.4
        }
    }) >> follow(0.015);

    let gate =
        (beep_hz >> sine()) >> shape_fn(|x| if x >= 0.0 { 1.0 } else { 0.0 }) >> lowpole_hz(110.0);

    let pitch_hz = var_fn(&load_ratio, |r| {
        let r = clamp_finite(r, 0.0, 2.0, 0.0);
        if r >= 1.0 {
            1240.0
        } else {
            880.0
        }
    }) >> follow(0.015);

    let piezo = ((pitch_hz.clone() >> triangle()) * 0.7 + ((pitch_hz * 2.0) >> sine()) * 0.25)
        >> lowpass_hz(3200.0, 0.8);

    Box::new((piezo * gate * gain) >> clip_to(-0.95, 0.95))
}

/// Built-in [`ClipSource`] synthesizing all SFX, ambience, fallback music tracks,
/// and dynamic-band instrument/drum samples as mono 16-bit WAV clips.
pub fn builtin_clips() -> Box<dyn ClipSource> {
    Box::new(MadeClips::new(|key| {
        synthesize_key(key).map(|samples| wav_bytes(&samples, SAMPLE_RATE))
    }))
}

/// Synthesizes raw mono `f32` samples for any game clip key.
pub fn synthesize_key(key: &str) -> Option<Vec<f32>> {
    if let Some(rest) = key.strip_prefix("band/") {
        return synth_band_key(rest);
    }
    match key {
        "sfx/horn" => Some(sfx_horn()),
        "sfx/backup_beeper" => Some(sfx_backup_beeper()),
        "sfx/dig_dirt" => Some(sfx_dig_dirt()),
        "sfx/dig_rock" => Some(sfx_dig_rock()),
        "sfx/dump_gravel" => Some(sfx_dump_gravel()),
        "sfx/concrete_pour" => Some(sfx_concrete_pour()),
        "sfx/concrete_vibrator" => Some(sfx_concrete_vibrator()),
        "sfx/crane_latch" => Some(sfx_crane_latch()),
        "sfx/steel_clank" => Some(sfx_steel_clank()),
        "sfx/utility_strike" => Some(sfx_utility_strike()),
        "sfx/phase_complete" => Some(sfx_phase_complete()),
        "sfx/radio_squelch" => Some(sfx_radio_squelch()),
        "sfx/beacon_ping" => Some(sfx_beacon_ping()),
        "sfx/hydraulic_loop" => Some(sfx_hydraulic_loop()),
        "sfx/diesel_idle" => Some(sfx_diesel_idle()),
        "ambience/site_bed" => Some(ambience_site_bed()),
        "ambience/wind" => Some(ambience_wind()),
        "ambience/rain" => Some(ambience_rain()),
        "music/title" => Some(music_loop(110.0, &[0, 4, 7, 11], 92.0, false)),
        "music/office" => Some(music_loop(130.81, &[0, 3, 7, 10], 84.0, false)),
        "music/tier1_grade" => Some(music_loop(98.0, &[0, 4, 7, 9], 102.0, false)),
        "music/tier2_municipal" => Some(music_loop(116.54, &[0, 3, 7, 10], 112.0, false)),
        "music/tier3_commercial" => Some(music_loop(130.81, &[0, 5, 7, 10], 120.0, false)),
        "music/tier4_civil" => Some(music_loop(87.31, &[0, 3, 7, 11], 106.0, false)),
        "music/tier5_mega" => Some(music_loop(82.41, &[0, 3, 7, 10], 124.0, true)),
        "music/emergency" => Some(music_loop(110.0, &[0, 1, 6, 7], 142.0, true)),
        _ => None,
    }
}

fn synth_band_key(rest: &str) -> Option<Vec<f32>> {
    if let Some(hit) = rest.strip_prefix("drums/") {
        return synth_drum(hit);
    }
    let (inst, midi_str) = rest.split_once('/')?;
    let midi: u8 = midi_str.parse().ok()?;
    let hz = 440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0);
    match inst {
        "bass" => Some(band_bass(hz)),
        "guitar" => Some(band_guitar(hz)),
        "organ" => Some(band_organ(hz)),
        _ => None,
    }
}

fn render_unit(mut unit: Box<dyn AudioUnit>, seconds: f32, seed: u64) -> Vec<f32> {
    unit.set_sample_rate(SAMPLE_RATE as f64);
    unit.set_hash(seed);
    let n = (seconds * SR) as usize;
    (0..n).map(|_| unit.get_mono()).collect()
}

fn seamless(rendered: &[f32], seconds: f32, fade_s: f32) -> Vec<f32> {
    let n = std::cmp::min((seconds * SR).round() as usize, rendered.len());
    let x = std::cmp::min(
        std::cmp::min((fade_s * SR) as usize, n / 2),
        rendered.len().saturating_sub(n),
    );
    let mut out = rendered[..n].to_vec();
    for (i, sample) in out.iter_mut().enumerate().take(x) {
        let w = i as f32 / x as f32 * (PI * 0.5);
        *sample = rendered[i] * w.sin() + rendered[n + i] * w.cos();
    }
    out
}

fn normalize_peak(samples: &mut [f32], target: f32) {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 1e-6 {
        let scale = target / peak;
        for s in samples {
            *s *= scale;
        }
    }
}

fn normalize_rms(samples: &mut [f32], target: f32) {
    if samples.is_empty() {
        return;
    }
    let mean_sq = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    let rms = mean_sq.sqrt();
    if rms > 1e-6 {
        let scale = target / rms;
        for s in samples {
            *s = (*s * scale).clamp(-0.98, 0.98);
        }
    }
}

fn envelope_ar(samples: &mut [f32], attack_s: f32, release_s: f32) {
    let n = samples.len();
    let att = (attack_s * SR).max(1.0) as usize;
    let rel = (release_s * SR).max(1.0) as usize;
    for (i, s) in samples.iter_mut().enumerate() {
        let a = if i < att { i as f32 / att as f32 } else { 1.0 };
        let r = if i + rel >= n {
            (n - i) as f32 / rel as f32
        } else {
            1.0
        };
        *s *= a * r.clamp(0.0, 1.0);
    }
}

fn band_bass(hz: f32) -> Vec<f32> {
    let duration = 2.75;
    let n = (duration * SR) as usize;
    let mut out = Vec::with_capacity(n);
    let att = 0.004 * SR;
    for i in 0..n {
        let t = i as f32 / SR;
        let phase = TAU * hz * t;
        let bright = (-t * 14.0).exp();
        let body = phase.sin()
            + 0.45 * (2.0 * phase).sin() * (0.4 + 0.6 * bright)
            + 0.22 * (3.0 * phase).sin() * bright
            + 0.1 * (4.0 * phase).sin() * bright;
        let env = (i as f32 / att).min(1.0) * (-t * 0.85).exp();
        out.push((body * 0.5).tanh() * env);
    }
    envelope_ar(&mut out, 0.004, 0.05);
    normalize_peak(&mut out, 0.72);
    out
}

fn band_guitar(hz: f32) -> Vec<f32> {
    let duration = 2.45;
    let n = (duration * SR) as usize;
    let mut out = Vec::with_capacity(n);
    let att = 0.003 * SR;
    for i in 0..n {
        let t = i as f32 / SR;
        let w = TAU * hz * t;
        let mut s = 0.0f32;
        for k in 1..=6u32 {
            let kf = k as f32;
            if hz * kf > 14_000.0 {
                break;
            }
            let partial_decay = (-t * (1.2 + kf * 0.65)).exp();
            s += (w * kf).sin() * (1.0 / kf.powf(1.15)) * partial_decay;
        }
        let pick = if t < 0.012 {
            ((t * 1100.0 * TAU).sin()) * (1.0 - t / 0.012) * 0.25
        } else {
            0.0
        };
        let env = (i as f32 / att).min(1.0);
        out.push((s * 0.85 + pick).tanh() * env);
    }
    envelope_ar(&mut out, 0.003, 0.05);
    normalize_peak(&mut out, 0.68);
    out
}

fn band_organ(hz: f32) -> Vec<f32> {
    let duration = 3.25;
    let n = (duration * SR) as usize;
    let mut out = Vec::with_capacity(n);
    let drawbars = [
        (0.5, 0.35),
        (1.0, 0.85),
        (1.5, 0.45),
        (2.0, 0.55),
        (3.0, 0.25),
        (4.0, 0.18),
    ];
    for i in 0..n {
        let t = i as f32 / SR;
        let vib = 1.0 + 0.0025 * (TAU * 5.8 * t).sin();
        let mut s = 0.0f32;
        for &(mult, amp) in &drawbars {
            if hz * mult <= 13_500.0 {
                s += (TAU * hz * mult * vib * t).sin() * amp;
            }
        }
        let click = if t < 0.008 {
            (TAU * 1800.0 * t).sin() * (1.0 - t / 0.008) * 0.18
        } else {
            0.0
        };
        out.push(s * 0.36 + click);
    }
    envelope_ar(&mut out, 0.006, 0.08);
    normalize_peak(&mut out, 0.62);
    out
}

fn synth_drum(hit: &str) -> Option<Vec<f32>> {
    match hit {
        "kick" => {
            let n = (0.28 * SR) as usize;
            let mut out = Vec::with_capacity(n);
            let mut phase = 0.0f32;
            for i in 0..n {
                let t = i as f32 / SR;
                let f = 46.0 + 108.0 * (-t * 36.0).exp();
                phase += TAU * f / SR;
                let click = if t < 0.005 {
                    (1.0 - t / 0.005) * 0.45
                } else {
                    0.0
                };
                let s = (phase.sin() * 1.4 + click).tanh() * (-t * 14.0).exp();
                out.push(s);
            }
            envelope_ar(&mut out, 0.001, 0.02);
            normalize_peak(&mut out, 0.85);
            Some(out)
        }
        "snare" => {
            let n = (0.24 * SR) as usize;
            let noise = render_unit(Box::new(noise() >> bandpass_hz(2800.0, 1.1)), 0.24, 17);
            let mut out = Vec::with_capacity(n);
            let mut phase = 0.0f32;
            for (i, &nz) in noise.iter().enumerate().take(n) {
                let t = i as f32 / SR;
                let f = 140.0 + 75.0 * (-t * 42.0).exp();
                phase += TAU * f / SR;
                let tone = phase.sin() * (-t * 24.0).exp() * 0.65;
                let wires = nz * (-t * 18.0).exp() * 1.25;
                out.push((tone + wires).tanh());
            }
            envelope_ar(&mut out, 0.001, 0.025);
            normalize_peak(&mut out, 0.8);
            Some(out)
        }
        "hat" | "open" => {
            let (dur, decay) = if hit == "hat" {
                (0.08, 65.0)
            } else {
                (0.45, 7.5)
            };
            let n = (dur * SR) as usize;
            let noise = render_unit(Box::new(noise() >> highpass_hz(5500.0, 0.8)), dur, 31);
            let mut out = Vec::with_capacity(n);
            for (i, &nz) in noise.iter().enumerate().take(n) {
                let t = i as f32 / SR;
                let metal = ((TAU * 320.0 * t).sin()
                    + (TAU * 487.0 * t).sin()
                    + (TAU * 719.0 * t).sin()
                    + (TAU * 1031.0 * t).sin())
                    * 0.15;
                out.push((nz * 1.4 + metal * 0.4) * (-t * decay).exp());
            }
            envelope_ar(&mut out, 0.001, 0.015);
            normalize_peak(&mut out, 0.62);
            Some(out)
        }
        "crash" => {
            let dur = 1.15;
            let n = (dur * SR) as usize;
            let noise = render_unit(Box::new(noise() >> highpass_hz(3200.0, 0.6)), dur, 47);
            let mut out = Vec::with_capacity(n);
            for (i, &nz) in noise.iter().enumerate().take(n) {
                let t = i as f32 / SR;
                let shimmer =
                    ((TAU * 412.0 * t).sin() + (TAU * 633.0 * t).sin() + (TAU * 941.0 * t).sin())
                        * 0.12;
                out.push((nz + shimmer) * (-t * 3.1).exp());
            }
            envelope_ar(&mut out, 0.002, 0.08);
            normalize_peak(&mut out, 0.7);
            Some(out)
        }
        "rim" => {
            let dur = 0.08;
            let n = (dur * SR) as usize;
            let noise = render_unit(Box::new(noise() >> bandpass_hz(2200.0, 1.5)), dur, 61);
            let mut out = Vec::with_capacity(n);
            for (i, &nz) in noise.iter().enumerate().take(n) {
                let t = i as f32 / SR;
                let wood = ((TAU * 820.0 * t).sin() * 0.7 + (TAU * 1640.0 * t).sin() * 0.45)
                    * (-t * 58.0).exp();
                out.push((wood + nz * (-t * 95.0).exp() * 0.6).tanh());
            }
            envelope_ar(&mut out, 0.001, 0.01);
            normalize_peak(&mut out, 0.72);
            Some(out)
        }
        "perc" => {
            let dur = 0.16;
            let n = (dur * SR) as usize;
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / SR;
                let bell = ((TAU * 540.0 * t).sin() * 0.65 + (TAU * 810.0 * t).sin() * 0.45)
                    * (-t * 26.0).exp();
                out.push(bell.tanh());
            }
            envelope_ar(&mut out, 0.001, 0.02);
            normalize_peak(&mut out, 0.68);
            Some(out)
        }
        _ => None,
    }
}

fn sfx_horn() -> Vec<f32> {
    let dur = 0.55;
    let unit: Box<dyn AudioUnit> = Box::new(
        ((saw_hz(293.66) * 0.45 + saw_hz(369.99) * 0.4 + saw_hz(440.0) * 0.3)
            >> lowpass_hz(1800.0, 1.1))
            >> shape(Tanh(1.5)),
    );
    let mut out = render_unit(unit, dur, 101);
    envelope_ar(&mut out, 0.015, 0.08);
    normalize_peak(&mut out, 0.75);
    out
}

fn sfx_backup_beeper() -> Vec<f32> {
    let dur = 0.60;
    let n = (dur * SR) as usize;
    let beep_len = (0.24 * SR) as usize;
    let mut out = vec![0.0f32; n];
    for (i, sample) in out.iter_mut().enumerate().take(beep_len) {
        let t = i as f32 / SR;
        let att = (t / 0.004).min(1.0);
        let rel = ((beep_len - i) as f32 / (0.006 * SR)).min(1.0);
        let wave = (TAU * 1050.0 * t).sin() * 0.75 + (TAU * 2100.0 * t).sin() * 0.18;
        *sample = wave * att * rel;
    }
    normalize_peak(&mut out, 0.68);
    out
}

fn sfx_dig_dirt() -> Vec<f32> {
    let dur = 0.65;
    let unit: Box<dyn AudioUnit> = Box::new(
        (brown() * 0.65 + (pink() >> bandpass_hz(420.0, 1.2)) * 0.55) >> lowpass_hz(950.0, 0.8),
    );
    let mut out = render_unit(unit, dur, 103);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let burst = 0.55 + 0.45 * (TAU * 4.5 * t).sin().abs();
        *s *= burst;
    }
    envelope_ar(&mut out, 0.02, 0.18);
    normalize_peak(&mut out, 0.72);
    out
}

fn sfx_dig_rock() -> Vec<f32> {
    let dur = 0.70;
    let mut out = render_unit(
        Box::new(
            (noise() >> bandpass_hz(850.0, 1.4)) * 0.7 + (brown() >> lowpass_hz(240.0, 0.8)) * 0.6,
        ),
        dur,
        107,
    );
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let pulse = (TAU * 9.0 * t).sin().max(0.0).powf(2.0) * 0.7 + 0.3;
        let thud = (TAU * 68.0 * t).sin() * (-t * 18.0).exp() * 0.55;
        *s = (*s * pulse + thud).tanh();
    }
    envelope_ar(&mut out, 0.005, 0.15);
    normalize_peak(&mut out, 0.78);
    out
}

fn sfx_dump_gravel() -> Vec<f32> {
    let dur = 0.90;
    let mut out = render_unit(
        Box::new(
            (noise() >> bandpass_hz(1650.0, 1.1)) * 0.65
                + (brown() >> lowpass_hz(420.0, 0.7)) * 0.45,
        ),
        dur,
        109,
    );
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let rattle = 0.4 + 0.6 * (TAU * 19.0 * t).sin().abs();
        *s *= rattle;
    }
    envelope_ar(&mut out, 0.03, 0.28);
    normalize_peak(&mut out, 0.72);
    out
}

fn sfx_concrete_pour() -> Vec<f32> {
    let dur = 0.85;
    let mut out = render_unit(
        Box::new((pink() >> lowpass_hz(780.0, 0.9)) + (brown() >> lowpass_hz(260.0, 0.8)) * 0.6),
        dur,
        113,
    );
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let bubble = 0.65 + 0.35 * (TAU * 7.2 * t).sin();
        *s *= bubble;
    }
    envelope_ar(&mut out, 0.04, 0.22);
    normalize_peak(&mut out, 0.65);
    out
}

fn sfx_concrete_vibrator() -> Vec<f32> {
    let dur = 0.50;
    let unit: Box<dyn AudioUnit> = Box::new(
        ((saw_hz(148.0) * 0.55 + square_hz(296.0) * 0.25) >> bandpass_hz(320.0, 1.2))
            + (pink() >> bandpass_hz(950.0, 2.0)) * 0.35,
    );
    let rendered = render_unit(unit, dur + 0.15, 127);
    let mut out = seamless(&rendered, dur, 0.12);
    normalize_rms(&mut out, 0.25);
    out
}

fn sfx_crane_latch() -> Vec<f32> {
    let dur = 0.35;
    let n = (dur * SR) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR;
        let ping = ((TAU * 740.0 * t).sin() * 0.45
            + (TAU * 1180.0 * t).sin() * 0.35
            + (TAU * 1890.0 * t).sin() * 0.25)
            * (-t * 16.0).exp();
        let clunk = (TAU * 112.0 * t).sin() * (-t * 32.0).exp() * 0.7;
        out.push((ping + clunk).tanh());
    }
    envelope_ar(&mut out, 0.002, 0.05);
    normalize_peak(&mut out, 0.78);
    out
}

fn sfx_steel_clank() -> Vec<f32> {
    let dur = 0.55;
    let n = (dur * SR) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR;
        let metal = ((TAU * 282.0 * t).sin() * 0.5
            + (TAU * 447.0 * t).sin() * 0.4
            + (TAU * 691.0 * t).sin() * 0.3
            + (TAU * 1123.0 * t).sin() * 0.2)
            * (-t * 8.5).exp();
        let impact = (TAU * 90.0 * t).sin() * (-t * 38.0).exp() * 0.65;
        out.push((metal + impact).tanh());
    }
    envelope_ar(&mut out, 0.001, 0.08);
    normalize_peak(&mut out, 0.8);
    out
}

fn sfx_utility_strike() -> Vec<f32> {
    let dur = 0.75;
    let mut out = render_unit(
        Box::new(
            ((saw_hz(120.0) * 0.5 + square_hz(60.0) * 0.4) >> lowpass_hz(1600.0, 1.5))
                + (noise() >> bandpass_hz(2200.0, 1.0)) * 0.45,
        ),
        dur,
        131,
    );
    envelope_ar(&mut out, 0.003, 0.14);
    normalize_peak(&mut out, 0.82);
    out
}

fn sfx_phase_complete() -> Vec<f32> {
    let notes = [
        (523.25, 0.00),
        (659.25, 0.11),
        (783.99, 0.22),
        (1046.50, 0.34),
    ];
    let dur = 0.85;
    let n = (dur * SR) as usize;
    let mut out = vec![0.0f32; n];
    for &(hz, start_s) in &notes {
        let start_idx = (start_s * SR) as usize;
        for (i, sample) in out.iter_mut().enumerate().skip(start_idx) {
            let t = (i - start_idx) as f32 / SR;
            let env = (t / 0.006).min(1.0) * (-t * 4.5).exp();
            let tone = (TAU * hz * t).sin() * 0.7 + (TAU * hz * 2.0 * t).sin() * 0.2;
            *sample += tone * env;
        }
    }
    envelope_ar(&mut out, 0.004, 0.10);
    normalize_peak(&mut out, 0.65);
    out
}

fn sfx_radio_squelch() -> Vec<f32> {
    let dur = 0.22;
    let n = (dur * SR) as usize;
    let mut out = render_unit(Box::new(noise() >> bandpass_hz(1900.0, 1.4)), dur, 137);
    for (i, s) in out.iter_mut().enumerate().take(n) {
        let t = i as f32 / SR;
        let chirp = if t < 0.04 {
            (TAU * 1550.0 * t).sin() * 0.45
        } else if t > 0.16 {
            (TAU * 1220.0 * t).sin() * 0.4
        } else {
            0.0
        };
        let burst = if (0.03..=0.17).contains(&t) {
            *s * 0.8
        } else {
            0.0
        };
        *s = chirp + burst;
    }
    envelope_ar(&mut out, 0.002, 0.02);
    normalize_peak(&mut out, 0.62);
    out
}

fn sfx_beacon_ping() -> Vec<f32> {
    let dur = 0.28;
    let n = (dur * SR) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR;
        let env = (t / 0.002).min(1.0) * (-t * 14.0).exp();
        out.push((TAU * 1174.66 * t).sin() * env);
    }
    normalize_peak(&mut out, 0.65);
    out
}

fn sfx_hydraulic_loop() -> Vec<f32> {
    let dur = 1.50;
    let unit: Box<dyn AudioUnit> = Box::new(
        ((saw_hz(290.0) * 0.35 + triangle_hz(580.0) * 0.2) >> lowpass_hz(1100.0, 1.0))
            + (pink() >> bandpass_hz(1400.0, 2.0)) * 0.3,
    );
    let rendered = render_unit(unit, dur + 0.25, 149);
    let mut out = seamless(&rendered, dur, 0.20);
    normalize_rms(&mut out, 0.16);
    out
}

fn sfx_diesel_idle() -> Vec<f32> {
    let dur = 2.0;
    let unit: Box<dyn AudioUnit> = Box::new(
        ((saw_hz(22.0) * 0.45 + sine_hz(11.0) * 0.4) >> lowpass_hz(210.0, 0.9))
            + (pink() >> bandpass_hz(120.0, 1.4)) * 0.35,
    );
    let rendered = render_unit(unit, dur + 0.25, 151);
    let mut out = seamless(&rendered, dur, 0.22);
    normalize_rms(&mut out, 0.18);
    out
}

fn ambience_site_bed() -> Vec<f32> {
    let dur = 3.0;
    let unit: Box<dyn AudioUnit> = Box::new(
        (pink() >> bandpass_hz(320.0, 0.8)) * 0.6 + (brown() >> lowpass_hz(180.0, 0.7)) * 0.5,
    );
    let rendered = render_unit(unit, dur + 0.35, 163);
    let mut out = seamless(&rendered, dur, 0.30);
    normalize_rms(&mut out, 0.08);
    out
}

fn ambience_wind() -> Vec<f32> {
    let dur = 3.0;
    let cutoff = lfo(|t: f32| 380.0 + 180.0 * (TAU * 0.33 * t).sin());
    let unit: Box<dyn AudioUnit> = Box::new((pink() | cutoff | dc(1.3)) >> bandpass());
    let rendered = render_unit(unit, dur + 0.35, 173);
    let mut out = seamless(&rendered, dur, 0.30);
    normalize_rms(&mut out, 0.09);
    out
}

fn ambience_rain() -> Vec<f32> {
    let dur = 3.0;
    let unit: Box<dyn AudioUnit> = Box::new(
        (noise() >> bandpass_hz(2800.0, 0.75)) * 0.55 + (brown() >> lowpass_hz(320.0, 0.7)) * 0.3,
    );
    let rendered = render_unit(unit, dur + 0.35, 181);
    let mut out = seamless(&rendered, dur, 0.30);
    normalize_rms(&mut out, 0.09);
    out
}

/// Seamless procedural fallback loop for one of the 8 soundtrack slots.
fn music_loop(root_hz: f32, intervals: &[i32; 4], bpm: f32, intense: bool) -> Vec<f32> {
    let beat_s = 60.0 / bpm;
    let bars = 2.0;
    let total_s = bars * 4.0 * beat_s;
    let total_n = (total_s * SR).round() as usize;
    let cross_s = 0.15;
    let extra_n = (cross_s * SR) as usize;
    let mut buf = vec![0.0f32; total_n + extra_n];

    let step_s = beat_s * 0.5;
    let total_steps = ((total_s + cross_s) / step_s).ceil() as usize;
    for step in 0..total_steps {
        let t0 = step as f32 * step_s;
        let idx0 = (t0 * SR) as usize;
        let deg = intervals[(step / 4) % intervals.len()];
        let arp_deg = intervals[step % intervals.len()];
        let bass_hz = root_hz * 2f32.powf(deg as f32 / 12.0);
        let lead_hz = root_hz * 2.0 * 2f32.powf(arp_deg as f32 / 12.0);
        let len_n = (step_s * 0.9 * SR) as usize;
        for j in 0..len_n {
            if idx0 + j >= buf.len() {
                break;
            }
            let t = j as f32 / SR;
            let env = (t / 0.008).min(1.0) * (-t * if intense { 5.5 } else { 3.6 }).exp();
            let bass = if step.is_multiple_of(2) {
                (TAU * bass_hz * t).sin() * 0.42 + (TAU * bass_hz * 2.0 * t).sin() * 0.15
            } else {
                0.0
            };
            let lead = (TAU * lead_hz * t).sin() * 0.24
                + if intense {
                    (TAU * lead_hz * 1.5 * t).sin() * 0.10
                } else {
                    0.0
                };
            buf[idx0 + j] += (bass + lead) * env;
        }
    }

    let mut out = seamless(&buf, total_s, cross_s);
    normalize_rms(&mut out, 0.12);
    out
}
