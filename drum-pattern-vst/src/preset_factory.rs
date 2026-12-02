//! Dev tooling (tests only): generator of the starter instrument presets.
//!
//! `cargo test --lib --locked generate_starter_presets -- --ignored --nocapture`
//! rebuilds `assets/presets/default-user/instruments/<prefix>-<name>.fdinst.json`
//! for every instrument that has fewer than six presets. Each recipe is a list of
//! `(control label, value in the control's own unit)` applied over the
//! instrument's defaults, clamped to the control's range. Every preset is then
//! rendered through the real engine: the volume is set so the hit peaks as loud
//! as the instrument's default hit (presets of one instrument stay level), and
//! the run reports the length, brightness and loudness of each one.
use crate::instrument_registry::{ParamWidget, StandardField, INSTRUMENTS};
use crate::presets::{InstrumentPreset, PRESET_FORMAT_VERSION};
use crate::synthesis::{DrumSynthesizer, VoiceSettings};
use crate::track::{TrackInstrumentKind as K, TrackLayoutState, TrackSlot};

const SR: f32 = 48_000.0;

type Recipe = (&'static str, &'static [(&'static str, f32)]);

/// Standard field -> index in the preset's 13 `standards`.
fn std_index(field: StandardField) -> usize {
    use StandardField as F;
    match field {
        F::Freq => 0,
        F::Decay => 1,
        F::Volume => 2,
        F::FilterFreq => 3,
        F::Attack => 4,
        F::Release => 5,
        F::DecayCurve => 6,
        F::ReleaseCurve => 7,
        F::Hold => 8,
        F::FilterEnvAmount => 9,
        F::FilterEnvDecay => 10,
        F::Analog => 11,
        F::Stereo => 12,
    }
}

/// The instrument's default preset (defaults of every control).
fn default_preset(kind: K) -> InstrumentPreset {
    let def = kind.instrument_def();
    let specials = def.special_params.iter().map(|p| p.default).collect();
    InstrumentPreset {
        version: PRESET_FORMAT_VERSION,
        name: String::new(),
        kind: kind.index(),
        standards: def.sound_settings_default,
        algo: 0,
        specials,
        user_texture: None,
        instrument_image: None,
        inserts: None,
    }
}

/// Applies `set` over `base`. Panics on an unknown label (a typo must not pass).
fn apply(kind: K, base: &InstrumentPreset, set: &[(&str, f32)]) -> InstrumentPreset {
    let def = kind.instrument_def();
    let mut p = base.clone();
    for &(label, value) in set {
        if label == "Algo" {
            p.algo = value as u8;
            continue;
        }
        if let Some(sp) = def.standard_params.iter().find(|s| s.label == label) {
            let v = match sp.widget {
                ParamWidget::Slider { min, max, .. } => {
                    if value < min - 1e-6 || value > max + 1e-6 {
                        println!("  ! {} {label}: {value} outside {min}..{max}, clamped", def.full_name);
                    }
                    value.clamp(min, max)
                }
                ParamWidget::Checkbox => value.clamp(0.0, 1.0),
            };
            p.standards[std_index(sp.field)] = v;
        } else if let Some(i) = def.special_params.iter().position(|s| s.label == label) {
            let sp = &def.special_params[i];
            if value < sp.min - 1e-6 || value > sp.max + 1e-6 {
                println!("  ! {} {label}: {value} outside {}..{}, clamped", def.full_name, sp.min, sp.max);
            }
            p.specials[i] = value.clamp(sp.min, sp.max);
        } else {
            panic!("{}: no control labelled {label:?}", def.full_name);
        }
    }
    p
}

struct Hit {
    mono: Vec<f32>,
}

/// One full-velocity hit through the real engine, mono sum, 2.5 s.
fn render(kind: K, preset: &InstrumentPreset) -> Hit {
    let def = kind.instrument_def();
    let s = &preset.standards;
    let mut special = [0.0f32; 32];
    for (i, sp) in def.special_params.iter().enumerate() {
        special[sp.special_index] = preset.specials[i];
    }
    if def.is_sampler {
        // Hidden "relative pitch" marker (semitones, not the legacy Hz), and a
        // fixed sample so the measurement does not depend on the random pick
        // Analog Mode makes at every hit.
        special[10] = 1.0;
        special[0] = 0.0;
    }
    let settings = VoiceSettings {
        frequency: s[0],
        decay: s[1],
        volume: s[2],
        filter_freq: s[3],
        attack: s[4],
        release: s[5],
        decay_curve: s[6],
        release_curve: s[7],
        hold: s[8],
        filter_env_amount: s[9],
        filter_env_decay: s[10],
        analog: s[11],
        stereo: s[12],
        algo: preset.algo,
        special,
    };
    let mut layout = TrackLayoutState::empty_layout();
    layout.slots[0] = TrackSlot::active_with_kind(kind);
    let mut synth = DrumSynthesizer::new();
    synth.initialize_with_layout(SR, &layout);
    synth.set_voice_settings(0, settings);
    let mut out = [[0.0f32; 2]; crate::track::MAX_TRACKS];
    // Settings reach a voice at the next processed block, like in the plugin
    // (they are pushed before the hit's block): let one go by before the hit.
    for _ in 0..64 {
        synth.process_voice_samples_stereo(&mut out);
    }
    synth.trigger(0, 1.0);
    let mut mono = Vec::with_capacity((SR * 2.5) as usize);
    for _ in 0..(SR * 2.5) as usize {
        synth.process_voice_samples_stereo(&mut out);
        mono.push(0.5 * (out[0][0] + out[0][1]));
    }
    Hit { mono }
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

/// Time (s) after which the 5 ms RMS envelope stays under -40 dB of its maximum.
fn length_s(x: &[f32]) -> f32 {
    let w = (SR * 0.005) as usize;
    let env: Vec<f32> = x.chunks(w).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let m = env.iter().cloned().fold(0.0f32, f32::max);
    let last = env.iter().rposition(|&e| e > m * 0.01).unwrap_or(0);
    (last + 1) as f32 * 0.005
}

/// Spectral centroid (Hz) of the first 8192 samples (Hann), a brightness hint.
fn centroid_hz(x: &[f32]) -> f32 {
    const N: usize = 8192;
    let mut re = vec![0.0f64; N];
    let mut im = vec![0.0f64; N];
    for i in 0..N.min(x.len()) {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N as f64).cos();
        re[i] = x[i] as f64 * w;
    }
    // Iterative radix-2 FFT.
    let mut j = 0;
    for i in 1..N {
        let mut bit = N >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= N {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        for start in (0..N).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
    let (mut num, mut den) = (0.0f64, 0.0f64);
    for k in 1..N / 2 {
        let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
        num += mag * (k as f64 * SR as f64 / N as f64);
        den += mag;
    }
    if den > 0.0 {
        (num / den) as f32
    } else {
        0.0
    }
}

fn slug(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Every instrument's recipes: `(kind, file/name prefix, recipes)`.
fn plan() -> Vec<(K, &'static str, Vec<Recipe>)> {
    super::preset_recipes::all()
}

fn presets_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/presets/default-user/instruments")
}

#[test]
#[ignore]
fn explore_samples() {
    // Which of the eight embedded samples is what, for the sampler voices.
    for kind in [K::Bd6smp, K::Sd6smp, K::Ch6smp, K::Oh6smp] {
        let base = default_preset(kind);
        let def = kind.instrument_def();
        let ref_peak = peak(&render(kind, &base).mono);
        println!("== {} (default peak {ref_peak:.3})", def.full_name);
        for n in 1..=8 {
            let p = apply(kind, &base, &[("Analog Mode", 0.0), ("Sample", n as f32)]);
            let hit = render(kind, &p);
            println!("  sample {n}: peak {:.3}  length {:.2}s  centroid {:.0} Hz", peak(&hit.mono), length_s(&hit.mono), centroid_hz(&hit.mono));
        }
    }
}

#[test]
#[ignore]
fn generate_starter_presets() {
    let dir = presets_dir();
    let mut table = Vec::new();
    for (kind, prefix, recipes) in plan() {
        let def = kind.instrument_def();
        let base = default_preset(kind);
        let ref_hit = render(kind, &base);
        // Presets match the default hit's level, never above -1 dBFS.
        let ref_peak = peak(&ref_hit.mono).min(0.9);
        assert!(peak(&ref_hit.mono) > 1e-3, "{}: the default hit is silent", def.full_name);
        println!("== {} ({prefix}): default peak {ref_peak:.3}, length {:.2}s, centroid {:.0} Hz", def.full_name, length_s(&ref_hit.mono), centroid_hz(&ref_hit.mono));
        let mut seen: Vec<(String, f32, f32)> = Vec::new();
        for (name, set) in recipes {
            let mut p = apply(kind, &base, set);
            // Level: as loud as the default hit.
            let mut hit = render(kind, &p);
            let pk = peak(&hit.mono);
            assert!(pk.is_finite() && pk > 1e-3, "{prefix} {name}: silent or not finite (peak {pk})");
            let vol_def = base.standards[2];
            if !set.iter().any(|(l, _)| *l == "Volume") {
                p.standards[2] = (vol_def * ref_peak / pk).clamp(0.05, 2.0);
                hit = render(kind, &p);
            }
            let (pk, len, cen) = (peak(&hit.mono), length_s(&hit.mono), centroid_hz(&hit.mono));
            assert!(hit.mono.iter().all(|v| v.is_finite()), "{prefix} {name}: not finite");
            assert!(pk < 1.6, "{prefix} {name}: peak {pk} too hot");
            for (other, l, c) in &seen {
                if (len - l).abs() <= 0.02 && (cen / c.max(1.0) - 1.0).abs() <= 0.08 {
                    println!("  ~ {prefix} {name} is close to {other} (length {len:.2}/{l:.2}, centroid {cen:.0}/{c:.0})");
                }
            }
            seen.push((name.to_string(), len, cen));
            // The name is short (the loader lists one instrument's presets at a
            // time); the file name keeps the instrument, so two instruments can
            // both have a "Tight".
            p.name = name.to_string();
            let file_stem = format!("{prefix} {name}");
            println!("  {:<28} peak {pk:.2}  vol {:.2}  length {len:.2}s  centroid {cen:.0} Hz", file_stem, p.standards[2]);
            let json = serde_json::to_string_pretty(&p).unwrap();
            let file = dir.join(format!("{}.fdinst.json", slug(&file_stem)));
            std::fs::write(&file, json + "\n").unwrap();
            table.push(file_stem.clone());
        }
    }
    println!("{} presets written", table.len());
}

#[test]
#[ignore]
fn dump_catalog() {
    use std::fmt::Write;
    let mut out = String::new();
    for def in INSTRUMENTS.iter() {
        let _ = writeln!(out, "## {} | idx {}", def.full_name, def.index);
    }
    std::fs::write(std::env::temp_dir().join("catalog.txt"), out).unwrap();
}
