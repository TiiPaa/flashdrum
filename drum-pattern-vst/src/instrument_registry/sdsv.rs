//! [356] SDS-V: analogue drum voice after the Simmons SDS-V tom module.
//! Triangle VCO with a linear bend, filtered noise, RC envelopes, click.
use super::*;

const SDSV_STD: &[StandardParamDef] = &[
    s(StandardField::Freq, "Tone", ParamFamily::Osc, 30.0, 880.0, true, Some(" Hz")),
    s(StandardField::Decay, "Decay", ParamFamily::Env, 0.0047, 0.95, true, Some(" s")),
    s(StandardField::FilterFreq, "Noise Cutoff", ParamFamily::Filter, 60.0, 12000.0, true, Some(" Hz")),
    s(StandardField::Volume, "Volume", ParamFamily::Output, 0.0, 2.0, false, None),
];

const BEND_MODES: &[&str] = &["Fixed", "Follows velocity"];
const WAVES: &[&str] = &["Triangle", "Rounded (RC)"];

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

/// `special[]` indices (4 stays reserved by the p-lock layout). 12 = Velocity
/// Brightness, read only by the Classic algorithm ([358]).
pub(super) const SDSV: InstrumentDef = InstrumentDef {
    index: 41,
    name: "Sdsv",
    label: "HX",
    full_name: "HEXA DRUM",
    midi_note: 71,
    algo_count: 2,
    standard_params: SDSV_STD,
    special_params: &[
        // ---- Oscillator ----
        p("sdsv_bend", "Bend", 1.0, -3.0, 3.0, 0, ParamFamily::Osc, Some(" oct")),
        p("sdsv_bend_time", "Bend Time", 1.0, 0.1, 1.5, 1, ParamFamily::Osc, Some(" x")),
        sp_options("sdsv_bend_mode", "Bend Mode", 1.0, 2, ParamFamily::Osc, BEND_MODES),
        p("sdsv_rim", "Rim Kick", 0.0, 0.0, 1.5, 10, ParamFamily::Osc, Some(" oct")),
        sp_options("sdsv_wave", "Waveform", 1.0, 11, ParamFamily::Osc, WAVES),
        p("sdsv_balance", "Noise / Tone", 0.38, 0.0, 1.0, 6, ParamFamily::Osc, None),
        // ---- Noise filter ----
        p("sdsv_sweep", "Filter Sweep", 0.75, 0.0, 1.0, 3, ParamFamily::Filter, None),
        p("sdsv_reso", "Resonance", 0.0, 0.0, 1.0, 5, ParamFamily::Filter, None),
        // ---- Click ----
        pg("sdsv_click", "Click / Drum", 0.3, 0.0, 1.0, 7, ParamFamily::Osc, None, "Click"),
        pg("sdsv_click_time", "Click Time", 100.0, 10.0, 750.0, 8, ParamFamily::Osc, Some(" ms"), "Click"),
        pg("sdsv_click_level", "Click Level", 1.0, 0.0, 2.0, 9, ParamFamily::Osc, None, "Click"),
        // Classic model only ([358]).
        p("sdsv_vel_bright", "Velocity Brightness", 0.0, 0.0, 4.0, 12, ParamFamily::Filter, Some(" oct")),
    ],
    // [freq, decay, vol, filter_freq, attack, release, decay_curve, release_curve,
    //  hold, filter_env_amount, filter_env_decay, analog, stereo]
    sound_settings_default: [230.0, 0.19, 0.8, 1500.0, 0.0003, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.0, 0.0],
    filter_type_label: "",
    freq_display_ratio: 1.0,
    is_sampler: false,
    freq_as_notes: false,
    analog_fixed: true,
};
