//! [359] Mutate: nudge a lane's Sound-tab settings at random.
//!
//! Pure functions, no UI and no audio thread: the Lane Editor calls
//! [`mutate_sound`] on a copy of the lane's settings and writes the result back.
//! Every continuous slider the instrument shows moves by a random amount of its
//! own travel (the position of its handle), so a logarithmic cutoff moves in
//! octaves and a curved special moves the way its slider does. Volume, switches,
//! named choices, lane-global specials and hit-structure parameters stay put: a
//! mutation changes the character of a sound, it does not turn one instrument
//! into another or change the level.

use crate::instrument_registry::{
    param_is_lane_global, ParamWidget, SpecialValueDisplay, StandardField, INSTRUMENTS,
};
use crate::param_id::ParamId;
use crate::sound_settings::SoundSettings;

/// Default Amount (share of a slider's travel a parameter may move by).
pub const DEFAULT_AMOUNT: f32 = 0.20;

/// Tiny xorshift generator: the UI has no `rand` dependency and a mutation
/// only needs well-spread numbers, not cryptographic ones.
pub struct MutateRng(u64);

impl MutateRng {
    pub fn new(seed: u64) -> Self {
        // splitmix64 step so that nearby seeds (consecutive frames) diverge.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self(z | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Uniform in `[-1, 1)`.
    fn signed(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn std_value(s: &mut SoundSettings, field: StandardField) -> &mut f32 {
    match field {
        StandardField::Freq => &mut s.frequency,
        StandardField::Decay => &mut s.decay,
        StandardField::Volume => &mut s.volume,
        StandardField::FilterFreq => &mut s.filter_freq,
        StandardField::Attack => &mut s.attack,
        StandardField::Release => &mut s.release,
        StandardField::DecayCurve => &mut s.decay_curve,
        StandardField::ReleaseCurve => &mut s.release_curve,
        StandardField::Hold => &mut s.hold,
        StandardField::FilterEnvAmount => &mut s.filter_env_amount,
        StandardField::FilterEnvDecay => &mut s.filter_env_decay,
        StandardField::Analog => &mut s.analog,
        StandardField::Stereo => &mut s.stereo,
    }
}

/// Moves `value` by up to `±amount` of its slider travel, inside `min..=max`.
/// `to_pos` / `from_pos` convert between the value and the handle position
/// (0..=1); a non-finite value is left alone.
fn nudge(
    value: f32,
    amount: f32,
    rng: &mut MutateRng,
    to_pos: impl Fn(f32) -> f32,
    from_pos: impl Fn(f32) -> f32,
) -> f32 {
    if !value.is_finite() {
        return value;
    }
    let pos = (to_pos(value) + rng.signed() * amount).clamp(0.0, 1.0);
    let out = from_pos(pos);
    if out.is_finite() {
        out
    } else {
        value
    }
}

/// Mutates `settings` in place for the instrument `voice_idx`. `amount` is
/// clamped to `0..=1` (1 = a parameter may land anywhere on its slider).
pub fn mutate_sound(settings: &mut SoundSettings, voice_idx: usize, amount: f32, rng: &mut MutateRng) {
    let Some(def) = INSTRUMENTS.get(voice_idx) else {
        return;
    };
    let amount = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
    if amount <= 0.0 {
        return;
    }
    for p in def.standard_params {
        if p.field == StandardField::Volume {
            continue;
        }
        let ParamWidget::Slider { min, max, logarithmic, .. } = p.widget else {
            continue;
        };
        if max <= min {
            continue;
        }
        let slot = std_value(settings, p.field);
        *slot = if logarithmic && min > 0.0 {
            let (lo, hi) = (min.ln(), max.ln());
            nudge(
                (*slot).clamp(min, max),
                amount,
                rng,
                |v| (v.ln() - lo) / (hi - lo),
                |t| (lo + t * (hi - lo)).exp(),
            )
        } else {
            nudge((*slot).clamp(min, max), amount, rng, |v| (v - min) / (max - min), |t| min + t * (max - min))
        }
        .clamp(min, max);
    }
    for p in def.special_params {
        let skip = p.options.is_some()
            || !p.continuous
            || p.display != SpecialValueDisplay::Number
            || p.max <= p.min
            || param_is_lane_global(voice_idx, ParamId::Special(p.special_index));
        if skip || p.special_index >= settings.special.len() {
            continue;
        }
        let curve = if p.curve.is_finite() && p.curve > 0.0 { p.curve } else { 1.0 };
        let (min, max) = (p.min, p.max);
        let v = settings.special[p.special_index].clamp(min, max);
        settings.special[p.special_index] = nudge(
            v,
            amount,
            rng,
            |v| ((v - min) / (max - min)).powf(1.0 / curve),
            |t| min + (max - min) * t.powf(curve),
        )
        .clamp(min, max);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synthesis::DrumVoice;

    fn lane(voice: DrumVoice) -> SoundSettings {
        let def = &INSTRUMENTS[voice as usize];
        let [f, d, v, fl, at, r, dc, rc, h, fea, fed, a, s] = def.sound_settings_default;
        let mut out = SoundSettings {
            frequency: f,
            decay: d,
            volume: v,
            filter_freq: fl,
            attack: at,
            release: r,
            decay_curve: dc,
            release_curve: rc,
            hold: h,
            filter_env_amount: fea,
            filter_env_decay: fed,
            analog: a,
            stereo: s,
            ..Default::default()
        };
        for p in def.special_params {
            out.special[p.special_index] = p.default;
        }
        out
    }

    fn floats(s: &SoundSettings) -> Vec<f32> {
        let mut v = vec![
            s.frequency, s.decay, s.volume, s.filter_freq, s.attack, s.release, s.decay_curve,
            s.release_curve, s.hold, s.filter_env_amount, s.filter_env_decay, s.analog, s.stereo,
        ];
        v.extend_from_slice(&s.special);
        v
    }

    #[test]
    fn zero_amount_changes_nothing() {
        for voice in [DrumVoice::Kick, DrumVoice::Sdsv, DrumVoice::Rift, DrumVoice::Crown] {
            let before = lane(voice);
            let mut after = before.clone();
            mutate_sound(&mut after, voice as usize, 0.0, &mut MutateRng::new(1));
            assert_eq!(floats(&before), floats(&after), "{voice:?}");
        }
    }

    #[test]
    fn mutation_changes_the_sound_and_stays_in_range() {
        for idx in 0..DrumVoice::COUNT {
            let def = &INSTRUMENTS[idx];
            let before = {
                let [f, d, v, fl, at, r, dc, rc, h, fea, fed, a, s] = def.sound_settings_default;
                let mut x = SoundSettings {
                    frequency: f, decay: d, volume: v, filter_freq: fl, attack: at, release: r,
                    decay_curve: dc, release_curve: rc, hold: h, filter_env_amount: fea,
                    filter_env_decay: fed, analog: a, stereo: s, ..Default::default()
                };
                for p in def.special_params {
                    x.special[p.special_index] = p.default;
                }
                x
            };
            for seed in 0..20u64 {
                let mut after = before.clone();
                mutate_sound(&mut after, idx, 1.0, &mut MutateRng::new(seed));
                assert!(floats(&after).iter().all(|v| v.is_finite()), "{}", def.name);
                for p in def.standard_params {
                    if let ParamWidget::Slider { min, max, .. } = p.widget {
                        let v = *std_value(&mut after.clone(), p.field);
                        assert!(v >= min - 1e-3 && v <= max + 1e-3, "{} {}: {v}", def.name, p.label);
                    }
                }
                for p in def.special_params {
                    let v = after.special[p.special_index];
                    assert!(v >= p.min - 1e-3 && v <= p.max + 1e-3, "{} {}: {v}", def.name, p.label);
                }
            }
        }
        // And it really moves something on a rich instrument.
        let before = lane(DrumVoice::Sdsv);
        let mut after = before.clone();
        mutate_sound(&mut after, DrumVoice::Sdsv as usize, 0.5, &mut MutateRng::new(7));
        assert_ne!(floats(&before), floats(&after));
    }

    #[test]
    fn volume_choices_and_lane_globals_are_left_alone() {
        let voice = DrumVoice::Sdsv;
        let before = lane(voice);
        for seed in 0..30u64 {
            let mut after = before.clone();
            mutate_sound(&mut after, voice as usize, 1.0, &mut MutateRng::new(seed));
            assert_eq!(before.volume, after.volume);
            assert_eq!(before.analog, after.analog);
            assert_eq!(before.stereo, after.stereo);
            // Bend Mode (2) and Waveform (11) are named choices; 4 is reserved.
            for i in [2usize, 4, 11] {
                assert_eq!(before.special[i], after.special[i], "special {i}");
            }
        }
    }

    #[test]
    fn a_small_amount_moves_less_than_a_large_one() {
        let voice = DrumVoice::Kick;
        let before = lane(voice);
        let spread = |amount: f32| -> f32 {
            (0..40u64)
                .map(|seed| {
                    let mut a = before.clone();
                    mutate_sound(&mut a, voice as usize, amount, &mut MutateRng::new(seed));
                    (a.frequency / before.frequency).ln().abs()
                })
                .sum::<f32>()
        };
        assert!(spread(0.1) < spread(0.8));
    }

    #[test]
    fn same_seed_same_mutation() {
        let before = lane(DrumVoice::Rift);
        let (mut a, mut b) = (before.clone(), before.clone());
        mutate_sound(&mut a, DrumVoice::Rift as usize, 0.4, &mut MutateRng::new(99));
        mutate_sound(&mut b, DrumVoice::Rift as usize, 0.4, &mut MutateRng::new(99));
        assert_eq!(floats(&a), floats(&b));
    }

    #[test]
    fn out_of_range_inputs_do_not_panic() {
        let mut s = SoundSettings::default();
        s.frequency = f32::NAN;
        s.special = [f32::INFINITY; 32];
        mutate_sound(&mut s, 9999, 0.5, &mut MutateRng::new(1));
        mutate_sound(&mut s, DrumVoice::Kick as usize, f32::NAN, &mut MutateRng::new(1));
        mutate_sound(&mut s, DrumVoice::Kick as usize, 5.0, &mut MutateRng::new(1));
    }
}
