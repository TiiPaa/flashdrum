//! [334]/[336] CROWN — synthesised 80s snare, in three sizes:
//! One instrument: the complete source engine (29 specials).
use super::*;

const FULL_STD: &[StandardParamDef] = &[
    s(StandardField::Freq, "Tuning", ParamFamily::Osc, 70.0, 260.0, false, Some(" Hz")),
    s(StandardField::Attack, "Attack", ParamFamily::Env, 0.0001, 0.03, false, Some(" s")),
    s(StandardField::Decay, "Decay", ParamFamily::Env, 0.015, 0.3, false, Some(" s")),
    s(StandardField::Volume, "Volume", ParamFamily::Output, 0.0, 2.0, false, None),
];

const fn p(
    name: &'static str,
    label: &'static str,
    default: f32,
    min: f32,
    max: f32,
    special_index: usize,
    family: ParamFamily,
    unit: Option<&'static str>,
) -> SpecialParamDef {
    SpecialParamDef {
        name,
        label,
        default,
        min,
        max,
        special_index,
        family,
        continuous: true,
        unit,
        curve: 1.0,
        options: None,
        display: SpecialValueDisplay::Number,
        group: None,
    }
}

/// Same as [`p`], with a sub-heading inside its section.
#[allow(clippy::too_many_arguments)]
const fn pg(
    name: &'static str,
    label: &'static str,
    default: f32,
    min: f32,
    max: f32,
    special_index: usize,
    family: ParamFamily,
    unit: Option<&'static str>,
    group: &'static str,
) -> SpecialParamDef {
    let mut def = p(name, label, default, min, max, special_index, family, unit);
    def.group = Some(group);
    def
}

/// [334] CROWN: the complete engine, grouped by what the control does.
pub(super) const CROWN: InstrumentDef = InstrumentDef {
    index: 40,
    name: "Crown",
    label: "CR",
    full_name: "CROWN",
    midi_note: 70,
    algo_count: 1,
    standard_params: FULL_STD,
    special_params: &[
        // ---- Tone (pitched body) ----
        pg("crown_sweep", "Pitch Sweep", 6.32, 0.0, 14.0, 0, ParamFamily::Osc, Some(" st"), "Body"),
        pg("crown_sweep_time", "Sweep Time", 33.05, 3.0, 120.0, 1, ParamFamily::Osc, Some(" ms"), "Body"),
        pg("crown_tone", "Tone", 0.32, 0.05, 2.0, 8, ParamFamily::Osc, None, "Body"),
        pg("crown_tone_curve", "Tone Curve", 1.2, 0.6, 2.5, 3, ParamFamily::Osc, None, "Body"),
        pg("crown_partial_ratio", "Partial Ratio", 1.63, 1.3, 3.2, 5, ParamFamily::Osc, Some(" x"), "Body"),
        pg("crown_partial", "Partial Level", 0.5, 0.0, 0.8, 6, ParamFamily::Osc, None, "Body"),
        pg("crown_drive", "Drive", 0.1, 0.0, 1.0, 7, ParamFamily::Saturation, None, "Body"),
        // ---- Attack (stick, click, snap) ----
        pg("crown_snap", "Snap", 0.99, -3.0, 3.0, 21, ParamFamily::Osc, None, "Click"),
        pg("crown_snap_width", "Snap Width", 0.16, 0.15, 3.0, 22, ParamFamily::Osc, Some(" ms"), "Click"),
        pg("crown_click", "Click", 2.7, 0.0, 3.0, 23, ParamFamily::Osc, None, "Click"),
        pg("crown_click_freq", "Click Freq", 1000.0, 800.0, 6000.0, 24, ParamFamily::Osc, Some(" Hz"), "Click"),
        pg("crown_click_decay", "Click Decay", 1.8, 0.5, 30.0, 25, ParamFamily::Osc, Some(" ms"), "Click"),
        pg("crown_phase", "Start Phase", 0.08, 0.0, 1.0, 20, ParamFamily::Osc, Some(" tr"), "Click"),
        pg("crown_delay", "Body Delay", 2.39, 0.0, 40.0, 26, ParamFamily::Osc, Some(" ms"), "Click"),
        // ---- Pitch ----
        p("crown_drift", "Pitch Drift", 0.0, -6.0, 2.0, 2, ParamFamily::Pitch, Some(" st")),
        // ---- Noise (filtered) ----
        p("crown_noise", "Noise", 0.4, 0.05, 4.0, 9, ParamFamily::Filter, None),
        p("crown_noise_highpass", "Noise High Pass", 330.0, 300.0, 5000.0, 10, ParamFamily::Filter, Some(" Hz")),
        p("crown_noise_lowpass", "Noise Low Pass", 12000.0, 3000.0, 16000.0, 11, ParamFamily::Filter, Some(" Hz")),
        p("crown_noise_peak", "Noise Peak Freq", 6300.0, 1500.0, 9000.0, 12, ParamFamily::Filter, Some(" Hz")),
        p("crown_noise_peak_gain", "Noise Peak Gain", 10.0, -6.0, 15.0, 13, ParamFamily::Filter, Some(" dB")),
        // ---- Noise envelope ----
        pg("crown_noise_attack", "Noise Attack", 1.9, 0.1, 40.0, 14, ParamFamily::Env, Some(" ms"), "Noise Envelope"),
        pg("crown_noise_decay", "Noise Decay", 300.0, 15.0, 400.0, 15, ParamFamily::Env, Some(" ms"), "Noise Envelope"),
        pg("crown_noise_curve", "Noise Curve", 1.2, 0.6, 3.0, 16, ParamFamily::Env, None, "Noise Envelope"),
        pg("crown_tail", "Noise Tail", 0.3, 0.0, 0.5, 18, ParamFamily::Env, None, "Noise Envelope"),
        pg("crown_tail_decay", "Tail Decay", 165.0, 50.0, 600.0, 19, ParamFamily::Env, Some(" ms"), "Noise Envelope"),
        // ---- Modulation ----
        p("crown_noise_mod", "Noise Mod", 0.2, 0.0, 0.9, 17, ParamFamily::Modulation, None),
        p("crown_mod_rate", "Mod Rate", 30.0, 5.0, 80.0, 30, ParamFamily::Modulation, Some(" Hz")),
        // ---- Gate ----
        pg("crown_gate", "Gate", 1000.0, 40.0, 1000.0, 27, ParamFamily::Env, Some(" ms"), "Gate"),
        pg("crown_gate_release", "Gate Release", 40.0, 0.5, 60.0, 28, ParamFamily::Env, Some(" ms"), "Gate"),
        // ---- Output ----
        p("crown_density", "Density", 0.0, 0.0, 1.0, 29, ParamFamily::Saturation, None),
    ],
    sound_settings_default: [136.95, 0.15, 1.0, 12000.0, 0.0003, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.0, 0.0],
    filter_type_label: "",
    freq_display_ratio: 1.0,
    is_sampler: false,
    freq_as_notes: true,
    analog_fixed: true,
};

