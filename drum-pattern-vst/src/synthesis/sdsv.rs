//! [356] SDS-V: the Simmons SDS-V tom module as a Flash Drum voice.
//!
//! The DSP is `sdsv_voice` (the `sdsv-voice` 0.3 crate: triangle VCO, filtered
//! noise, RC envelopes, click; two models, Schematic and Classic, chosen by the
//! lane's algorithm). This wrapper adds what
//! the plugin contract asks for:
//! * [179] every hit starts from a fresh state, with `RetrigDeclick` absorbing
//!   the discontinuity (the crate's own warm retrigger is not used);
//! * the hit velocity reaches the engine through `set_hit_velocity` (bend,
//!   filter sweep and rimshot depend on it); the level itself is applied by
//!   the host, so the engine's final VCA stays neutral;
//! * continuous controls (tone, bend, filter, balance, click, decay) follow the
//!   sliders while a hit plays, with no envelope recreated in `set_settings`.
use super::dsp;
use super::sdsv_voice::{self, Model, Params};
use super::{Voice, VoiceSettings};

pub struct SdsvVoice {
    engine: sdsv_voice::Voice,
    settings: VoiceSettings,
    params: Params,
    velocity: f32,
    declick: dsp::RetrigDeclick,
    last: f32,
}

/// Engine parameters from the lane's settings (the engine clamps every range).
fn params_from(s: &VoiceSettings) -> Params {
    let sp = &s.special;
    Params {
        // The lane's algorithm is the engine model ([358], sdsv-voice 0.3).
        model: if s.algo == 1 { Model::Classic } else { Model::Schematic },
        vel_bright: sp[12],
        tone: s.frequency,
        bend: sp[0],
        bend_time: sp[1],
        bend_vel: sp[2] >= 0.5,
        decay: s.decay,
        cutoff: s.filter_freq,
        sweep: sp[3],
        reso: sp[5],
        bal: sp[6],
        click: sp[7],
        click_ms: sp[8],
        click_level: sp[9],
        rim: sp[10],
        rc: sp[11] >= 0.5,
    }
}

impl SdsvVoice {
    pub fn new(sample_rate: f32) -> Self {
        let settings = VoiceSettings::sdsv();
        let mut engine = sdsv_voice::Voice::new(sample_rate);
        engine.set_velocity_vca(false);
        Self {
            engine,
            params: params_from(&settings),
            settings,
            velocity: 1.0,
            declick: dsp::RetrigDeclick::new(sample_rate),
            last: 0.0,
        }
    }
}

impl Voice for SdsvVoice {
    fn set_hit_velocity(&mut self, velocity: f32) {
        self.velocity = velocity;
    }

    fn trigger(&mut self) {
        // [179] fresh state; the previous tail fades through the declick.
        self.declick.arm(self.last);
        self.engine.reset();
        self.engine.trigger(&self.params, self.velocity);
    }

    fn trigger_hard(&mut self) {
        self.trigger();
    }

    fn process_sample(&mut self) -> f32 {
        if !self.engine.is_active() && !self.declick.is_active() {
            return 0.0;
        }
        let out = self.engine.next_sample() * self.settings.volume + self.declick.next();
        self.last = out;
        out
    }

    fn is_active(&self) -> bool {
        self.engine.is_active() || self.declick.is_active()
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.declick.reset();
        self.last = 0.0;
    }

    fn set_settings(&mut self, s: VoiceSettings) {
        use crate::instrument_registry::{ParamWidget, INSTRUMENTS};
        let def = &INSTRUMENTS[super::DrumVoice::Sdsv as usize];
        // Only the controls the instrument shows are read; anything else a
        // blob stores keeps the registry default.
        let mut resolved = VoiceSettings::sdsv();
        for p in def.standard_params {
            let id = crate::param_id::ParamId::Std(p.field);
            let mut v = s.get(id);
            if !v.is_finite() {
                v = def.sound_settings_default[p.field as usize];
            }
            v = match p.widget {
                ParamWidget::Slider { min, max, .. } => v.clamp(min, max),
                ParamWidget::Checkbox => v.clamp(0.0, 1.0),
            };
            resolved.set(id, v);
        }
        for p in def.special_params {
            let mut v = s.special[p.special_index];
            if !v.is_finite() {
                v = p.default;
            }
            resolved.special[p.special_index] = v.clamp(p.min, p.max);
        }
        resolved.algo = s.algo.min(1);
        self.settings = resolved;
        self.params = params_from(&resolved);
        self.engine.update_params(&self.params);
    }

    fn set_algo(&mut self, algo: u8) {
        // Read at the next hit, like every other control; a hit that is playing
        // keeps its model (the laws differ in how the envelopes are shaped).
        self.settings.algo = algo.min(1);
        self.params = params_from(&self.settings);
    }

    fn set_special_param(&mut self, index: usize, value: f32) {
        if let Some(v) = self.settings.special.get_mut(index) {
            *v = value;
        }
        self.set_settings(self.settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(v: &mut SdsvVoice, vel: f32, n: usize) -> Vec<f32> {
        v.set_hit_velocity(vel);
        v.trigger();
        (0..n).map(|_| v.process_sample()).collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0f32, |a, b| a.max(b.abs()))
    }

    fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn a_hit_sounds_then_goes_silent() {
        let mut v = SdsvVoice::new(48_000.0);
        let out = render(&mut v, 0.8, 48_000);
        assert!(out.iter().all(|s| s.is_finite()));
        assert!(peak(&out) > 0.05, "peak {}", peak(&out));
        assert!(peak(&out[40_000..]) < 1e-4);
        assert!(!v.is_active());
    }

    #[test]
    fn velocity_changes_the_pitch_bend_not_only_the_level() {
        // Bend follows velocity on the default tom: a soft hit starts lower.
        let mut v = SdsvVoice::new(48_000.0);
        let soft = render(&mut v, 0.2, 4_800);
        v.reset();
        let hard = render(&mut v, 1.0, 4_800);
        assert!(crossings(&hard) > crossings(&soft), "{} vs {}", crossings(&hard), crossings(&soft));
    }

    #[test]
    fn retrigger_is_continuous() {
        let mut v = SdsvVoice::new(48_000.0);
        let _ = render(&mut v, 1.0, 2_000);
        let before = v.last;
        let after = render(&mut v, 1.0, 4);
        assert!((after[0] - before).abs() < 0.05, "{} -> {}", before, after[0]);
        assert!(after.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn tone_slider_moves_a_playing_hit() {
        let mut v = SdsvVoice::new(48_000.0);
        let _ = render(&mut v, 1.0, 2_400);
        let mut s = VoiceSettings::sdsv();
        s.frequency = 800.0;
        v.set_settings(s);
        let high: Vec<f32> = (0..2_400).map(|_| v.process_sample()).collect();
        let mut w = SdsvVoice::new(48_000.0);
        let _ = render(&mut w, 1.0, 2_400);
        let low: Vec<f32> = (0..2_400).map(|_| w.process_sample()).collect();
        assert!(crossings(&high) > crossings(&low));
    }

    #[test]
    fn extreme_and_invalid_settings_stay_finite() {
        let mut v = SdsvVoice::new(44_100.0);
        let mut s = VoiceSettings::sdsv();
        s.frequency = f32::NAN;
        s.decay = f32::INFINITY;
        s.special = [f32::NAN; 32];
        v.set_settings(s);
        let out = render(&mut v, f32::NAN, 8_000);
        assert!(out.iter().all(|x| x.is_finite()));
    }

    /// [356] The twelve starter presets match the registry: kind, number of
    /// specials, every value inside its range, and each one makes sound.
    #[test]
    fn starter_presets_match_the_registry_and_sound() {
        use crate::instrument_registry::{ParamWidget, INSTRUMENTS};
        let files = [
            include_str!("../../assets/presets/default-user/instruments/hexa-bass.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-snare.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-tom-1.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-tom-2.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-tom-3.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-sub.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-bass.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-snare.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-tom-1.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-tom-2.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-tom-3.fdinst.json"),
            include_str!("../../assets/presets/default-user/instruments/hexa-classic-sub.fdinst.json"),
        ];
        let def = &INSTRUMENTS[crate::synthesis::DrumVoice::Sdsv as usize];
        for text in files {
            // Only the fields this test needs (`presets` is not part of the
            // standalone harness, which also compiles this module).
            #[derive(serde::Deserialize)]
            struct Preset {
                name: String,
                kind: usize,
                standards: [f32; 13],
                algo: u8,
                specials: Vec<f32>,
            }
            let preset: Preset = serde_json::from_str(text).unwrap();
            assert_eq!(preset.kind, crate::track::TrackInstrumentKind::Sdsv.index());
            assert_eq!(preset.specials.len(), def.special_params.len(), "{}", preset.name);
            let mut vs = VoiceSettings::sdsv();
            vs.algo = preset.algo;
            for p in def.standard_params {
                let v = preset.standards[p.field as usize];
                if let ParamWidget::Slider { min, max, .. } = p.widget {
                    assert!(v >= min && v <= max, "{} {}: {v}", preset.name, p.label);
                }
                vs.set(crate::param_id::ParamId::Std(p.field), v);
            }
            for (p, v) in def.special_params.iter().zip(&preset.specials) {
                assert!(*v >= p.min && *v <= p.max, "{} {}: {v}", preset.name, p.label);
                vs.special[p.special_index] = *v;
            }
            let mut v = SdsvVoice::new(48_000.0);
            v.set_settings(vs);
            let out = render(&mut v, 0.9, 48_000);
            assert!(peak(&out) > 0.1 && peak(&out) < 1.0, "{} peak {}", preset.name, peak(&out));
        }
    }

    #[test]
    fn every_exposed_control_changes_the_hit() {
        use crate::instrument_registry::{StandardField, INSTRUMENTS};
        let def = &INSTRUMENTS[crate::synthesis::DrumVoice::Sdsv as usize];
        let base = VoiceSettings::sdsv();
        let render_settings = |s: VoiceSettings| {
            let mut v = SdsvVoice::new(48_000.0);
            v.set_settings(s);
            // Below full velocity Fixed and Follows velocity are observably
            // different; at 1.0 they intentionally denote the same bend.
            render(&mut v, 0.8, 96_000)
        };
        let reference = render_settings(base);
        for p in def.special_params {
            // Velocity Brightness is read by the Classic model only.
            let mut low = base;
            low.algo = u8::from(p.name == "sdsv_vel_bright");
            low.special[p.special_index] = p.min;
            let mut high = low;
            high.special[p.special_index] = p.max;
            let a = render_settings(low);
            let b = render_settings(high);
            let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
            assert!(diff > 0.001, "{} does nothing", p.name);
        }
        for (field, value) in [
            (StandardField::Freq, 400.0),
            (StandardField::Decay, 0.05),
            (StandardField::FilterFreq, 60.0),
            (StandardField::Volume, 0.3),
        ] {
            let mut changed = base;
            changed.set(crate::param_id::ParamId::Std(field), value);
            let other = render_settings(changed);
            let diff: f32 = reference.iter().zip(&other).map(|(x, y)| (x - y).abs()).sum();
            assert!(diff > 0.001, "{field:?} does nothing");
        }
    }

    #[test]
    fn the_algorithm_selects_the_engine_model() {
        let mut v = SdsvVoice::new(48_000.0);
        let schematic = render(&mut v, 0.9, 24_000);
        let mut s = VoiceSettings::sdsv();
        s.algo = 1;
        let mut w = SdsvVoice::new(48_000.0);
        w.set_settings(s);
        let classic = render(&mut w, 0.9, 24_000);
        let diff: f32 = schematic.iter().zip(&classic).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 1.0, "algorithms sound the same ({diff})");
        // `set_algo` (the p-lock / lane switch) lands on the next hit.
        let mut x = SdsvVoice::new(48_000.0);
        x.set_algo(1);
        let via_set_algo = render(&mut x, 0.9, 24_000);
        assert_eq!(classic, via_set_algo);
    }

    #[test]
    fn plays_at_every_supported_rate_without_allocating() {
        for sr in [44_100.0, 48_000.0, 96_000.0] {
            let mut v = SdsvVoice::new(sr);
            v.set_settings(VoiceSettings::sdsv());
            v.set_hit_velocity(0.85);
            v.trigger();
            assert_no_alloc::assert_no_alloc(|| {
                for _ in 0..(sr as usize / 4) {
                    assert!(v.process_sample().is_finite());
                }
                v.trigger();
                v.set_settings(VoiceSettings::sdsv());
                for _ in 0..256 {
                    assert!(v.process_sample().is_finite());
                }
            });
        }
    }

    #[test]
    fn registry_kind_and_generator_role_are_connected() {
        let kind = crate::track::TrackInstrumentKind::Sdsv;
        let def = kind.instrument_def();
        assert_eq!(kind.index(), 39);
        assert_eq!(kind.drum_voice_index(), 41);
        assert_eq!(def.index, 41);
        assert_eq!(def.midi_note, 71);
        assert_eq!(def.full_name, "HEXA DRUM");
        assert_eq!(def.special_params.len(), 12);
        assert_eq!(def.algo_count, 2);
        assert_eq!(kind.category(), crate::track::InstrumentCategory::Perc);
    }
}
