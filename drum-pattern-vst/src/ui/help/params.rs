//! [283] Help texts of the sound parameters (the Lane Editor rows). A label
//! does not always mean the same thing from one instrument to the next (Snap,
//! Tone, Resonance...), so standard rows are keyed by (voice, field) and
//! special rows by their registry name.

use crate::instrument_registry::{StandardField as F, INSTRUMENTS};
use crate::synthesis::DrumVoice as V;

fn is(voice: usize, voices: &[V]) -> bool {
    voices.iter().any(|v| *v as usize == voice)
}

const SAMPLERS: [V; 4] = [V::Bd606, V::Sd606, V::Ch606, V::Oh606];
const TOMS: [V; 3] = [V::Tom1, V::Tom2, V::Tom3];

const NOTE_SWITCH: &str = "\nHz | Note on the right: show it in hertz, or as a musical note set by semitones (the note of the body, after the sweep).";

/// Help of a standard row (Frequency, Decay, Filter...) on `voice`.
pub fn standard(voice: usize, field: F) -> String {
    let rift_like = is(voice, &[V::Rift, V::OneShot]);
    let sampler = is(voice, &SAMPLERS);
    let text: &str = match field {
        F::Freq => {
            if sampler || rift_like {
                "Pitch, in semitones (0 = the original pitch). Pitch Fine adds cents."
            } else if voice == V::Kick as usize {
                return format!("Frequency: where the kick's pitch sweep starts; the body settles lower, about a third of it.{NOTE_SWITCH}");
            } else if voice == V::BassDrum808 as usize {
                return format!("Frequency: pitch of the kick's body.{NOTE_SWITCH}");
            } else if voice == V::Bd6Ac as usize {
                return format!("Frequency: pitch of the kick's body.{NOTE_SWITCH}");
            } else if is(voice, &[V::HiHat, V::OpenHiHat]) {
                "Tone: centre of the boost that colours the noise. Higher = brighter, thinner hats."
            } else if is(voice, &[V::Hh6Ac, V::Oh6Ac]) {
                "Tone: tuning of the metallic sound. Higher = brighter."
            } else if voice == V::Cl6Ac as usize {
                "Tone: colour of the clap's noise. Higher = brighter."
            } else if voice == V::Tm6Ac as usize {
                "Frequency: pitch of the tom, in hertz. The range follows the Model: Low tom 70-200 Hz (124 Hz = the recording), High tom 140-420 Hz (208 Hz = the recording). Changing the Model moves it to that tom's recorded pitch."
            } else if is(voice, &TOMS) {
                "Frequency: pitch of the tom. It drops a little at the start of each hit (the Deep algorithm plays lower)."
            } else if voice == V::Sdsv as usize {
                "Tone: target pitch of the triangle oscillator. Bend sets how far above or below it the hit starts; with a long bend, the target may not be reached before the hit ends."
            } else if voice == V::Snare as usize {
                "Frequency: pitch of the snare's body, the tone under the noise."
            } else if voice == V::Snare606 as usize {
                "Frequency: pitch of the resonant body."
            } else if voice == V::Ride as usize {
                "Frequency: base pitch of the ride's metallic tones."
            } else if voice == V::Perc1 as usize {
                "Frequency: starting pitch of the oscillator, before the Sweep."
            } else if voice == V::Sdrex as usize {
                "Frequency: pitch of the body; the metallic layer follows it."
            } else {
                "Frequency: pitch of the sound."
            }
        }
        F::Attack => {
            if sampler || voice == V::Rift as usize {
                "Attack: fade-in at the start of each hit (up to 80 ms). 0 = instant, the punchiest."
            } else if voice == V::OneShot as usize {
                "Attack: fade-in at the start of each hit, as a share of the played part of the file."
            } else {
                "Attack: fade-in time at the start of each hit. 0 = instant, the punchiest."
            }
        }
        F::Hold => {
            if voice == V::OneShot as usize {
                "Hold: how long the sound stays at full level before the decay, as a share of the played part of the file."
            } else {
                "Hold: how long the sound stays at full level before the decay starts."
            }
        }
        F::Decay => {
            if is(voice, &[V::IonBloom,V::Ferroskin,V::PrismHat,V::OrbitClay,V::NeonTom,
                V::ArcZap,V::TidalAlloy,V::MobiusSkin,V::AbyssFm]) {
                "Decay of this engine's native body/resonance, not an AHD envelope. The hit also has a final fade. Tidal Alloy stops at 2.2 s; Orbit Clay has its own Release, and Abyss FM has an independent Length."
            } else if voice == V::Sdsv as usize {
                "Decay: time constant of the RC envelope, not the total hit length. A hard hit dies away in roughly 2.2 times this value; softer hits are shorter."
            } else if sampler || voice == V::OneShot as usize {
                "Decay: length of the fade-out, as a share of the sample."
            } else {
                "Decay: how long the sound takes to die away."
            }
        }
        F::DecayCurve => {
            "Decay Curve: bends the fade-out. Middle = a straight line; the Amp graph shows the shape."
        }
        F::ReleaseCurve => {
            "Attack Curve: bends the fade-in. Middle = a straight line; the Amp graph shows the shape."
        }
        F::Volume => "Volume of this lane (after the saturation). The grid's Vol slider is the same setting.",
        F::FilterFreq => {
            let label = INSTRUMENTS.get(voice).map_or("", |d| d.filter_type_label);
            if voice == V::Sdsv as usize {
                "Noise Cutoff: resting cutoff of the four-pole low-pass that filters only the noise. Filter Sweep opens it at the hit; it does not filter the triangle body."
            } else if label == "HP" {
                "Filter cutoff (high-pass): higher = thinner, less low end."
            } else if label.is_empty() && is(voice, &[V::Buzz, V::Rift, V::OneShot]) {
                "Filter cutoff. The kind of filter (low-pass, high-pass, band-pass) is chosen in Filter Type."
            } else {
                "Filter cutoff (low-pass): lower = darker, rounder; higher = brighter."
            }
        }
        F::FilterEnvAmount => {
            "Filter Env: how far the filter opens at each hit before closing again over Filter Decay. 0 = the filter does not move."
        }
        F::FilterEnvDecay => "Filter Decay: how fast the filter closes again after each hit.",
        F::Analog => {
            if is(voice, &[V::HiHat, V::OpenHiHat, V::Clap, V::Cymbal, V::Ride]) {
                "Analog: each hit varies slightly in tone, level and timing, like a vintage machine. More to the right, more variation."
            } else {
                "Analog: from the middle up, each hit varies a little in pitch, level and length, like a vintage machine. Below the middle, every hit is identical."
            }
        }
        F::Stereo => {
            if voice == V::Buzz as usize {
                "Stereo: slightly detunes the right channel, for a wider sound. Off = mono."
            } else if voice == V::Perc1 as usize {
                "Stereo: detunes the right channel (by Width), for a wider sound. Off = mono."
            } else {
                "Stereo: a different noise on the left and the right, for a wider sound. Off = mono."
            }
        }
        F::Release => "",
    };
    text.to_string()
}

/// Help of a special row, by its registry name (`kick_click`, ...).
pub fn special(name: &str) -> &'static str {
    let ends = |s: &str| name.ends_with(s);
    // [95] MIDI Out: all controls can be set globally or locked per step.
    if name.starts_with("midi_out_cc") {
        if ends("_on") {
            return "MIDI CC: on = this controller is sent at every active step, just before the note. A step p-lock can switch it on or off independently.";
        }
        if ends("_number") {
            return "CC Number: which MIDI controller to send (0-127). Can be locked per step.";
        }
        if ends("_value") {
            return "CC Value: the controller value to send (0-127). Can be locked per step.";
        }
    }
    if name == "midi_out_note" {
        return "Note: the MIDI note sent at each active step (0-127; 60 = C3). Can be locked per step.";
    }
    if name == "midi_out_channel" {
        return "Channel: Global follows Flash Drum's global MIDI channel. Choose 1-16 to override it for this instrument, globally or with a step p-lock.";
    }
    if name == "midi_out_length" {
        return "Length: duration of the played note in milliseconds (1-1000 ms). Can be locked per step. A new hit closes the lane's previous note first.";
    }
    if name == "midi_out_velocity" {
        return "Velocity: base strength of the note (1-127), globally or locked per step. Humanize modulates around this value; at 0, the displayed velocity is sent unchanged.";
    }
    if name == "midi_out_program_on" {
        return "Program Change: on = the selected program is sent at every active step, before the CCs and the note. A step p-lock can switch it on or off independently.";
    }
    if name == "midi_out_program" {
        return "Program: the MIDI program number to send (0-127). Can be locked per step.";
    }
    // Shared by many instruments: by suffix.
    if ends("_saturation_type") || ends("_sat_type") {
        return "Saturation Type: the kind of distortion. None = off. SoftClip and Tape round the peaks, Valve and Transistor add colour, HardClip cuts hard.";
    }
    if ends("_saturation_amount") || ends("_sat_amount") {
        return "Saturation Amount: how hard the sound is driven into the distortion.";
    }
    if ends("_saturation_mix") || ends("_sat_mix") {
        return "Saturation Mix: blend of the clean and the distorted sound (0 = clean only).";
    }
    if ends("_saturation_output_gain") || ends("_sat_gain") {
        return "Saturation Output Gain: level after the distortion, to make up for the volume it adds or takes.";
    }
    if name == "rift_saturation_pre_filter" {
        return "Pre-Filter: on = Decimate, Crush and Saturation come before the filter (the filter then smooths them); off = after it.";
    }
    if ends("_saturation_pre_filter") {
        return "Pre-Filter: on = the distortion comes before the filter (the filter then smooths it); off = after it.";
    }
    if ends("_noise_type") {
        return "Noise Type: colour of the noise. White = bright and even, Pink = softer, Brown = dark, Blue = very bright.";
    }
    if ends("_fine_tune") || ends("_pitch_fine") {
        return "Pitch Fine: fine tuning in cents (100 cents = 1 semitone).";
    }
    if ends("_filter_type") {
        return "Filter Type: Low-pass keeps the lows, High-pass keeps the highs, Band-pass keeps a band around the cutoff.";
    }
    if ends("_filter_attack") || ends("_filter_atk") {
        return "Filter Attack: time the filter takes to open at each hit.";
    }
    if ends("_filter_hold") || ends("_filter_hld") {
        return "Filter Hold: time the filter stays open before closing.";
    }
    if ends("_filter_atk_curve") {
        return "Filter Atk Curve: bends the filter's opening. Middle = a straight line.";
    }
    if ends("_filter_curve") || ends("_filter_dec_curve") {
        return "Filter Dec Curve: bends the filter's closing. Middle = a straight line.";
    }
    if ends("_analog_mode") {
        return "Analog Mode: each hit plays a different recording of the original TR-606 (never the same twice in a row), like a real machine. This variation is normal: no setting is moving.\n\
Off: every hit plays the Sample chosen below.";
    }
    if ends("_sample") {
        return "Sample: which of the 8 recordings is played (or which stereo pair when Stereo is on). While Analog Mode is on it reads \"Random each hit\": every hit picks another recording, by design.";
    }
    if ends("_one_shot") {
        return "One Shot: plays the whole recording and ignores the Amp envelope (its rows are greyed).";
    }
    if ends("_start_offset") {
        return "Start: where playback starts in the recording.";
    }
    if ends("_end") {
        return "End: where playback stops in the recording.";
    }
    if ends("_reverse") {
        return "Reverse: plays the sound backwards.";
    }
    if ends("_texture") {
        return "Texture: the sound the slices are cut from: 4 built in, or Custom = the WAV file loaded in the File row.";
    }
    match name {
        "kick_click" => "Click Level: level of the click at the start of the kick (the beater).",
        "kick_click_type" => "Click Type: Soft = a short noisy click, Hard = a sharp, loud tick, Medium in between.",
        "snare_snap" => "Snap: balance between the noise (wires) and the body (tone). Right = more body. No effect with the Noise algorithm.",
        "hihat_resonance" | "openhihat_resonance" => "Resonance: sharpness of the Tone boost. Higher = more ringing, more metallic.",
        "hihat_shimmer" | "openhihat_shimmer" => "Shimmer: adds a bright, airy noise layer on top.",
        "tom_stick" => "Stick Attack: a short click at the start of the hit, like a stick on the skin.",
        "clap_echo" => "Echo: spacing of the clap's repeated bursts. 0 = one single clap.",
        "cymbal_shimmer_freq" => "Shimmer Freq: speed of the cymbal's shimmering movement.",
        "cymbal_shimmer_amount" => "Shimmer Amount: depth of that shimmering movement.",
        "snare606_resonance" => "Resonance: how much the body rings.",
        "snare606_tone" => "Tone: balance between the body and the wires.",
        "snare606_snap" => "Snap: crispness of the wires.",
        "bassdrum808_accent" => "Accent: level of the click at the start of the kick.",
        "bassdrum808_snap" => "Snap: a quick pitch jump at the start of the hit, for more attack.",
        "bassdrum808_pitch_drop" => "Pitch Drop: how far the pitch falls during the hit.",
        "bassdrum808_click_tone" | "ac_bd_click_tone" => "Click Tone: brightness of the click.",
        "perc1_sweep" => "Sweep: pitch glide on each hit. Right = falling (laser), left = rising, middle = none.",
        "perc1_speed" => "Speed: duration of the pitch sweep, in ms.",
        "perc1_bite" => "Bite: FM growl added to the tone.",
        "perc1_width" => "Width: stereo width (a short echo and a detuned right channel).",
        "buzz_gate_rate" => "Gate Rate: speed of the on/off chopping of the sound, in Hz. Fast = a buzz, slow = a machine gun.",
        "buzz_gate_depth" => "Gate Depth: how much the gate cuts the sound between pulses. 0 = no gating.",
        "buzz_gate_shape" => "Gate Shape: shape of each pulse. Smooth algorithm: narrows the pulse; Razor: shortens the spike.",
        "buzz_noise_amount" => "Noise: blend between the tone (left) and noise (right).",
        "buzz_pitch_sweep" => "Pitch Sweep: each hit starts higher and drops to the pitch within 50 ms.",
        "buzz_wave" => "Wave: waveform of the oscillator.",
        "sdrex_filter_mod" => "Modulation: what the LFO moves. Flanger = a sweeping comb effect; Filter LFO = sweeps the filter up.",
        "sdrex_flanger_rate" => "Rate: speed of the modulation, in Hz.",
        "sdrex_modulation_fade" => "Fade-in: time for the modulation to come in after each hit.",
        "sdrex_flanger_depth" => "Depth: amount of modulation. The sign sets the direction of the sweep: positive opens the filter above its Filter value (Flanger: the delay grows), negative closes it below (Flanger: the delay shrinks). 0 = none.",
        "sdrex_flanger_feedback" => "Feedback: resonance of the flanger (Flanger mode only).",
        "sdrex_flanger_wet" => "Wet: level of the modulated sound.",
        "sdrex_balance" => "Noise <-> Synth: the balance between the noise layer and the synthesis layers (the tuned body and the metallic ring). In the middle both play at full level (the original sound); towards Noise the synth fades out, towards Synth the noise does.",
        "sdrex_free_phase" => "Free Phase: on = the modulation keeps running between hits; off = it restarts on each hit.",
        "ac_bd_sweep" => "Sweep: range of the pitch drop.",
        "ac_bd_bend" => "Bend: speed of the pitch drop.",
        "ac_bd_click" | "ac_hh_click" | "ac_oh_click" => "Click: level of the click at the start of the hit.",
        "ac_bd_punch" => "Punch: thump of the body at the hit.",
        "ac_bd_tone" => "Tone: brightness of the body; above the middle it opens up.",
        "ac_bd_drive" => "Drive: built-in overdrive.",
        "ac_sd_snap" => "Snap: amount of snare wires.",
        "ac_sd_wire_color" => "Wire Color: colour of the wires' noise.",
        "ac_sd_shell_bend" => "Shell Bend: pitch bend of the shell at the hit.",
        "ac_sd_impact" => "Impact: pitch dip at the start of the hit.",
        "ac_sd_ring" => "Ring: low ringing of the shell.",
        "ac_hh_metal" | "ac_oh_metal" => "Metal: blend of the metallic tones.",
        "ac_hh_bell" | "ac_oh_bell" => "Bell: accent on the bell-like tones.",
        "ac_hh_wobble" | "ac_oh_wobble" => "Wobble: movement of the metallic tones.",
        "ac_hh_spread" | "ac_oh_spread" => "Spread: detune between the metallic tones.",
        "ac_hh_brightness" | "ac_oh_brightness" => "Brightness: tilt of the spectrum. Right = brighter, left = darker.",
        "ac_cl_noise" => "Noise: amount of noise in the clap.",
        "ac_cl_spread" => "Spread: timing of the clap's bursts.",
        "ac_cl_tail" => "Tail: level of the clap's tail.",
        "ac_cl_air" => "Air: level of the airy layer.",
        "delay_time" => "Time: the gap between the repeats, in milliseconds. Moving it (a Glide p-lock, or the knob) bends the pitch of the repeats, like a tape delay.",
        "delay_feedback" => "Feedback: how much of the repeats goes back into the delay. Higher = more repeats; close to the top they ring for a long time.",
        "delay_damping" => "Damping: how fast each repeat loses its highs. Higher = darker, softer repeats.",
        "delay_lowcut" => "Low Cut: removes the lows from the repeats, so they get thinner as they go and do not muddy the mix.",
        "delay_pingpong" => "Ping-pong: 0 = left and right repeat on their own, 1 = the repeats bounce from one side to the other.",
        "delay_glide" => "Glide: how this lane's p-locks behave. Off = the value jumps at each lock and holds until the next. On = the value moves smoothly: from the slider at the start of the pattern to the first lock, then from lock to lock. After the last lock it holds until the pattern loops, then the slider is back.",
        "reverb_norestart" | "delay_norestart" | "rumble_norestart" => "Loop Restart: on, every time the pattern loops the effect goes back to its own sliders (and, in Glide, starts gliding from them). Off, nothing restarts: the locks form a circle and the last one carries on into the first of the next loop.",
        "reverb_highcut" | "delay_highcut" => "High Cut: removes the highs, from this frequency up. 20 kHz = open. On the delay every repeat goes through it again, so each one is duller than the last.",
        "delay_width" => "Width: a small gap between the left and right repeats. 0 = both sides together, 1 = the right side trails the left by about 45 ms, for a wider, looser delay.",
        "delay_sync" => "Sync: Free = the delay time is the Time knob, in milliseconds. A note value (1/4, 1/8, dotted, triplet...) locks the time to the host tempo and greys the Time knob.",
        "reverb_size" => "Size: the room. Larger = a longer build-up of echoes and a wider, slower tail.",
        "reverb_decay" => "Decay: how long the tail takes to fade out (60 dB), in seconds.",
        "reverb_warp" => "Warp: links Decay to the size of the reverb. On = a longer Decay also makes the room bigger (up to 4 times), a shorter one smaller (down to a quarter), so moving Decay (by hand, or gliding between p-locks) bends the pitch of the ringing tail: down as Decay grows, up as it shrinks. Off = Decay only sets how long the tail lasts. A lane setting: it is never locked per step.",
        "reverb_damping" => "Damping: how fast the tail loses its highs. Higher = darker, softer tail.",
        "reverb_predelay" => "Pre-delay: a gap between the dry sound and the start of the reverb, in milliseconds.",
        "reverb_lowcut" => "Low Cut: removes the lows from what enters the reverb, so kicks do not muddy the tail.",
        "reverb_type" => "Type: the character of the reverb. Hall = a big space, the original sound. Room = a small room: short, with its first reflections up front. Plate = dense and bright from the first instant, with no room in it. A lane setting: it is never locked per step.",
        "reverb_gate_on" => "Gate: switches the gate on. With it on, the reverb tail is cut a set time after each hit (the gated-snare sound). A lane setting: it is never locked per step.",
        "reverb_gate" => "Gate Time: how long the tail is kept after each hit before the gate closes. The start of the tail is left untouched. Only heard when the Gate switch is on.",
        "reverb_gate_release" => "Gate Release: how fast the gate closes once the time is up. Short = a hard, abrupt cut. Long = the tail fades away.",
        "rumble_reverb_size" => "Reverb Size: the room the rumble rings in. Large = the slow, deep tail of a huge space (the original sound). Small = a tighter, faster-moving tail.",
        "rumble_reverb_predelay" => "Reverb Pre-delay: a gap between the hit and the start of the rumble, in milliseconds. A longer gap makes the rumble bloom after the kick instead of sitting under it.",
        "rumble_reverb_blur" => "Reverb Blur: how smeared the rumble is. 1 = fully blurred: the kick melts into a smooth, continuous drone (the original sound). Lower = clearer: the kick is smeared less, so its first repeats stay distinct and the rumble is more defined, tighter and more rhythmic. Like a dry/wet that goes from a washy cloud to a defined, punchy tail.",
        "rumble_reverb_motion" => "Reverb Motion: how much the reverb slowly wobbles, in milliseconds (0.7 is the original sound). More = the low tail drifts and beats against itself, a living, moving rumble. Less = a steady, static drone.",
        "rumble_decay" => "Decay: how long the rumble tail lasts (60 dB), in seconds. Long = a low drone that fills the whole gap between kicks.",
        "rumble_lowpass" => "Low Pass: the rumble keeps only what is under this frequency. Lower = a deeper, purer sub; higher = a rounder, more audible rumble.",
        "rumble_duck_source" => "Duck Trigger: what makes the rumble duck. Beat / 1/8 / 1/16: the transport, on every beat (or eighth, or sixteenth), whatever is sent to the lane: it always pumps in time. Audio: the duck listens to the low end of what is sent to the lane and ducks each time it RISES sharply (a kick landing, even on top of the ringing tail of the previous one), so it follows a kick that is NOT on the beat. A hat or snare sent to the lane is too quiet in the lows to count. With no kick sent to the lane it will not duck. A lane setting: it is never locked per step.",
        "rumble_duck" => "Duck: how deep each hit digs into the rumble (see the graph: the left edge is the hit, the line is the volume of the rumble). 0 = not at all. The slider goes deep: 50 % takes the rumble down 18 dB, 80 % to almost nothing, 100 % is silence.",
        "rumble_release" => "Duck Length: how long the dip lasts, in milliseconds. At each hit the rumble drops out, then climbs back to full volume over this time. Short (100 ms): a quick hole, then the rumble is back at full for the rest of the beat. Long (400 ms): the rumble is still climbing when the next hit comes, so it never reaches full and seems to breathe. One beat at 130 bpm lasts 460 ms. The graph shows it: its width is the Duck Length.",
        "rumble_drive" => "Drive: distorts the rumble to add harmonics, so it stays audible on small speakers and cuts through. 0 = a clean sub; high = a hard, saturated growl that holds its level as the tail fades.",
        "rumble_highpass" => "High Pass: removes what is under this frequency, so the rumble leaves room for the kick and costs no headroom in the sub. Raise it to thin the rumble, lower it to keep all the weight.",
        "rumble_width" => "Width: the stereo spread of the rumble. 0 = mono, in the centre (where the lows of a mix belong); 1 = the full width of the reverb.",
        "rumble_echo" => "Echo: a mono echo in front of the reverb, so each kick feeds the rumble again a moment later and the rumble gallops. 0 = no echo.",
        "rumble_echo_time" => "Echo Time: the delay between a kick and its echo, in milliseconds. Greyed when Echo Sync is set to a note value.",
        "rumble_echo_sync" => "Echo Sync: Free = the Echo Time in milliseconds. A note value (1/8., 1/16...) locks the echo to the host tempo, which is what makes the gallop stay in time. A lane setting: it is never locked per step.",
        "rumble_echo_feedback" => "Echo Feedback: how much of the echo is sent round again. Low = one extra kick; high = a train of repeats.",
        "rumble_duck_curve" => "Duck Curve: the shape of the swell back after a hit (see the graph). Low = most of the rumble returns right away, the rest slowly. Middle = the rumble stays low for a good part of the Duck Length, then grows back. High = it stays down almost to the end, then comes back fast.",
        "reverb_glide" | "rumble_glide" => "Glide: how this lane's p-locks behave. Off = the value jumps at each lock and holds until the next. On = the value moves smoothly: from the slider at the start of the pattern to the first lock, then from lock to lock, arriving exactly on each. After the last lock it holds until the pattern loops, then the slider is back.",
        "reverb_width" => "Width: stereo spread of the return. 0 = mono, 1 = fully wide.",
        "ac_tm_model" => "Model: which recorded 606 tom plays. Low tom = long and booming, the pitch falls at the start of each hit, a purer body. High tom = short and tight, a clicky attack, more ringing overtones. Same pitch, two different drums.",
        "ac_tm_strike" => "Strike: attack of the stick. Centre = the recorded sound; left = softer, right = harder.",
        "ac_tm_snap" => "Snap: noise snap at the hit. Centre = the recorded sound; left = less, right = more.",
        "ac_tm_glide" => "Glide: pitch glide of the tom. Centre = the recorded sound; left = steadier pitch, right = longer glide.",
        "ac_tm_modes" => "Overtones: level of the drum's ringing upper tones. Centre = the recorded sound (they are very quiet); right = they ring out loud, metallic; left = none.",
        "ac_tm_tail_noise" => "Tail Noise: a hiss that rings on after the hit. Centre = the recorded sound (almost silent); right = a clear noisy tail; left = none.",
        "rift_offset" => "Offset: where in the texture the slice starts.",
        "oneshot_offset" => "Offset: where playback starts in the file (counted from the end in Reverse).",
        "rift_wander" => "Wander: random move of the start point on each hit, around Offset.",
        "rift_advance" => "Advance Step: how far the start point moves forward on each hit while Advance is on.",
        "rift_pitch_env" | "oneshot_pitch_env" => "Pitch Env Depth: pitch jump at the start of the hit, in semitones, falling back to the pitch.",
        "rift_pitch_env_time" => "Pitch Env Time: how fast the pitch falls back.",
        "oneshot_pitch_env_atk" => "Pitch Env Attack: time for the pitch to reach the Depth.",
        "oneshot_pitch_env_atk_curve" => "Pitch Env Atk Curve: bends that rise. Middle = a straight line.",
        "oneshot_pitch_env_hld" => "Pitch Env Hold: time the pitch stays at the Depth.",
        "oneshot_pitch_env_decay" => "Pitch Env Decay: time for the pitch to come back.",
        "oneshot_pitch_env_dec_curve" => "Pitch Env Dec Curve: bends that return. Middle = a straight line.",
        "rift_loop" => "Loop: repeats the slice (the grain) for as long as the sound lasts.",
        "rift_grain" => "Grain: length of the repeated slice (Loop only).",
        "rift_grain_shape" => "Grain Shape: smoothness of the grain's edges (Loop only).",
        "rift_stereo_spread" => "Stereo Spread: the right channel reads a little ahead, for width.",
        "rift_lfo_shape" => "LFO Shape: waveform of the LFO (S&H = random steps).",
        "tom_lfo_shape" => "LFO Shape: waveform of the pitch LFO.",
        "tom_pitch_lfo_rate" => "Pitch LFO Rate: speed of the vibrato. It restarts on each hit.",
        "tom_pitch_lfo_depth" => "Pitch LFO Depth: depth of the vibrato, in semitones. 0 = off.",
        "tom_pitch_lfo_fade" => "Fade-in: the vibrato comes in progressively over this time after each hit. 0 = at full depth from the start.",
        "rift_lfo_free_phase" => "LFO Free Phase: on = the LFO keeps running between hits; off = it restarts on each hit.",
        "rift_pitch_lfo_rate" => "Pitch LFO Rate: speed of the vibrato.",
        "rift_pitch_lfo_depth" => "Pitch LFO Depth: depth of the vibrato, in semitones.",
        "rift_filter_lfo_rate" => "Filter LFO Rate: speed of the filter sweep.",
        "rift_filter_lfo_depth" => "Filter LFO Depth: depth of the filter sweep, in octaves each way (up to 5). At full depth from the lowest Filter, the sweep covers the whole range, from closed (20 Hz) to fully open (20 kHz). Near the ends of the range the sweep is shifted so its whole amplitude is heard.",
        "tom_resonance" | "sdrex_resonance" | "buzz_resonance" => "Resonance: emphasis at the filter cutoff; high values ring.",
        "rift_resonance" | "oneshot_resonance" => "Resonance: emphasis at the filter cutoff; high values ring.",
        "rift_crush" => "Crush: fewer bits, for a gritty lo-fi sound.",
        "rift_decimate" => "Decimate: lower sample rate, for an aliased lo-fi sound.",
        "ion_drop" | "neon_drop" => "Drop: initial pitch rise above the fundamental, in hertz. It falls back toward the tuned body.",
        "ion_bloom" => "Bloom: late subharmonic layer, and the speed of the initial pitch drop.",
        "ion_impact" => "Impact: level of the short, high-passed noise transient.",
        "ion_pressure" => "Pressure: native drive/soft saturation of the kick, before lane Volume.",
        "ferro_tension" => "Tension: tunes the two coupled membranes and their wire resonances.",
        "ferro_coupling" => "Coupling: interaction and balance of the membranes, with native saturation.",
        "ferro_impact" => "Impact: softer onset at 0, stronger crack/accent at 100. Shapes the first 12 ms around the native crack; 52 preserves the native attack, and the body/tail level stays unchanged.",
        "ferro_noise" => "Noise: amount of filtered noise under the membranes.",
        "ferro_wire" => "Wires: level of the resonant wire tones.",
        "prism_spread" => "Dispersion: spacing of the six inharmonic oscillators; not stereo width.",
        "prism_density" => "Density: balance of oscillator bank, ring modulation and noise.",
        "prism_color" => "Color: dark-to-bright tilt of the whole sound, plus the native noise coloration. 0 is darker, 100 brighter; 66 preserves the native balance. Also works with Density at 100.",
        "prism_bite" => "Bite: native amplitude quantisation and drive.",
        "orbit_material" => "Material: continuously interpolate the modal ratios from Wood through Clay to Metal. The readout names the current region; Material also changes native losses and excitation.",
        "orbit_bounce" => "Bounces: actual number of internal strikes, from 1 to 6. The slider snaps to those counts; older saved values keep their original count.",
        "orbit_gravity" => "Gravity: Light gives slow, widely spaced bounces with a softer secondary attack; Heavy gives fast, tight bounces. Earth (47) preserves the original timing.",
        "orbit_drift" => "Pitch / Filter Mod: depth of the modal pitch motion and moving filter.",
        "orbit_mod_rate" => "Mod Rate: speed of the coupled pitch and filter modulation, in hertz.",
        "orbit_release" => "Release: final smooth fade of the native hit, in milliseconds; independent from Resonance. It is not a MIDI note-off release.",
        "orbit_drive" => "Deformation: squeeze the upper resonances downward for a rounder, more compact timbre, or stretch them upward for a more inharmonic one. 10 preserves the native spectrum; this is no longer a distortion control.",
        "neon_shape" => "Shape: sine-to-triangle blend and pitch-drop duration.",
        "neon_snap" => "Snap: amount of the short filtered-noise attack, not an attack time.",
        "neon_drive" => "Push: native parallel saturation of the tom, before Volume.",
        "arc_amount" | "abyss_drop" => "Pitch rise at the beginning of the hit, in semitones, falling toward the base pitch.",
        "arc_speed" => "Zap Speed: how quickly the pitch sweep reaches its destination. Higher = faster.",
        "arc_shape" => "Shape: sine-to-triangle blend.",
        "arc_fm" => "FM: phase-modulation depth on the sine component.",
        "tidal_morph" => "Ride / Crash: interpolate the body, noise and decay character from ride to crash.",
        "tidal_bell" => "Bell: level of the two pitched bell partials.",
        "tidal_tone_drop" => "Tonal Drop: initial pitch rise of the bell partials, in semitones; not the whole noise bank.",
        "tidal_drop_speed" => "Drop Speed: how quickly the pitched bell partials settle. 0 is a very slow fall, 100 a short zap; 42 keeps the native sweep. Needs Bell above 0 and Tonal Drop above 0; it does not pitch the noise bank.",
        "tidal_spread" => "Dispersion: spacing of the twelve metallic partials; distinct from the Stereo switch.",
        "tidal_tide" => "Tide: opposing slow drift of the metallic partials, plus gentle native coloration.",
        "tidal_lfo_rate" => "Stereo LFO Rate: chorus speed in hertz. Only audible with Stereo on, as in the original engine.",
        "tidal_lfo_depth" => "Stereo LFO Depth: chorus delay modulation and wet amount. Only audible with Stereo on.",
        "mobius_material" => "Material: damping and nonlinear coloration inside the three-line resonator.",
        "mobius_twist" => "Twist: energy rotation between the three delay lines.",
        "mobius_rotation" => "Rotation: speed of the rotating output and internal delay motion.",
        "mobius_chaos" => "Chaos: depth of the small delay-length modulations.",
        "mobius_strike" => "Strike: strength and duration of the noise excitation.",
        "mobius_width" => "Stereo Width: separates the rotating readout angles. Only audible with Stereo on; mono is unchanged.",
        "abyss_length" => "Length: total duration of the hit, with its closing fade. Independent of Body decay and FM Tail.",
        "abyss_ratio" => "FM Ratio: modulator frequency divided by the carrier frequency.",
        "abyss_index" => "FM Index: initial phase-modulation depth; FM Tail controls its decay.",
        "abyss_fm_tail" => "FM Tail: how long the FM harmonics remain, independently from the pure sub.",
        "abyss_fundamental" => "Fundamental: increases the preserved pure sub and reduces the FM component.",
        "abyss_fold" => "Fold: native sine wavefolding of the combined sub/FM signal.",
        "abyss_drive" => "Weight: native parallel saturation, before lane Volume.",
        "crown_sweep" => "Sweep: how far the tone starts above Tuning, in semitones, before falling back.",
        "crown_sweep_time" => "Sweep Time: time constant of the fall from the swept pitch to Tuning.",
        "crown_drift" => "Drift: slow pitch drift over the tail, in semitones per 100 ms.",
        "crown_tone_curve" => "Tone Shape: decay curve of the tone. 1 is exponential, above 1 it holds then drops.",
        "crown_partial_ratio" => "Partial Ratio: frequency of the second tone partial, relative to the first.",
        "crown_partial" => "Partial: level of the second tone partial; it decays faster than the first.",
        "crown_drive" => "Drive: native saturation of the tone before it is mixed with the noise.",
        "crown_tone" => "Tone Level: amount of pitched tone in the hit.",
        "crown_noise" => "Noise Level: amount of filtered noise under the tone.",
        "crown_noise_highpass" => "Noise HP: high-pass applied twice to the noise, thinning its lows.",
        "crown_noise_lowpass" => "Noise LP: low-pass applied twice to the noise, taming its hiss.",
        "crown_noise_peak" => "Noise Peak: centre frequency of the noise bell.",
        "crown_noise_peak_gain" => "Peak Gain: level of the noise bell, in dB.",
        "crown_noise_attack" => "Noise Attack: how fast the noise layer fades in. It also starts the click and the snap, so it softens the whole noisy part of the attack; the tonal body has its own Attack in the Tone section.",
        "crown_noise_decay" => "Noise Decay: length of the main noise body. Noise Tail, below, adds a second, slower layer on top; Noise Decay alone sets the body.",
        "crown_noise_curve" => "Noise Shape: decay curve of the noise. 1 is exponential, above 1 it holds then drops.",
        "crown_mod_rate" => "Mod Rate: speed of the LFO that Noise Mod applies to the noise layer.",
        "crown_noise_mod" => "Noise Mod: modulates the noise level with its own LFO, adding movement or grit. Mod Rate sets its speed.",
        "crown_tail" => "Tail Level: level of the second, slower noise layer added on top of the main noise body (not a release). Tail Time sets how long that layer takes to fade; Noise Decay stays the main body.",
        "crown_tail_decay" => "Tail Time: how long the slow tail layer takes to fade, in milliseconds. Tail Level is its amount.",
        "crown_phase" => "Start Phase: phase of the tone at the attack, in turns. 0.25 starts at full amplitude.",
        "crown_snap" => "Snap: half-sine impulse at the very start, the stick attack.",
        "crown_snap_width" => "Snap Width: length of that impulse.",
        "crown_click" => "Click: level of the narrow-band noise click.",
        "crown_click_freq" => "Click Freq: centre frequency of the click.",
        "crown_click_decay" => "Click Decay: length of the click.",
        "crown_delay" => "Body Delay: delays the tone and noise behind the click, for a looser attack.",
        "crown_gate" => "Gate: time after which the whole hit starts closing, like a gated snare.",
        "crown_gate_release" => "Gate Release: how fast it closes once the gate time is reached.",
        "crown_density" => "Density: soft saturation of the whole hit, for a denser, more compressed sound.",
        "sdsv_bend" => "Bend: pitch offset at the start of the hit, in octaves. Positive starts high and falls toward Tone; negative starts low and rises. The sweep is linear in hertz, as in the SDS-V model.",
        "sdsv_bend_time" => "Bend Time: length of the pitch bend relative to Decay. 1 is the original circuit behavior; lower values make a shorter, snappier bend.",
        "sdsv_bend_mode" => "Bend Mode: Fixed keeps the same bend depth at every velocity. Follows velocity makes soft hits start closer to Tone and hard hits bend farther.",
        "sdsv_rim" => "Rim Kick: extra upward pitch impulse on hits above 60% velocity, like an analogue rimshot response. 0 disables it.",
        "sdsv_wave" => "Waveform: Triangle is the raw oscillator; Rounded (RC) passes it through a 700 Hz RC filter for a softer body.",
        "sdsv_balance" => "Noise / Tone: balance between the triangle body and filtered noise. 0 is tone only, 1 is noise only.",
        "sdsv_sweep" => "Filter Sweep: how far the hit opens the noise filter, following velocity. At maximum, a hard hit sweeps up four octaves before closing.",
        "sdsv_reso" => "Resonance: feedback of the noise filter. High values make the noise ring strongly without self-oscillation.",
        "sdsv_click" => "Click / Drum: reduces the sustained drum body while leaving the click level unchanged. Higher values emphasize the attack over the body.",
        "sdsv_click_time" => "Click Time: time for the filtered-noise click to die away, in milliseconds.",
        "sdsv_vel_bright" => "Velocity Brightness: Classic algorithm only. Fixed opening of the noise filter at full velocity, in octaves; softer hits open it proportionally less. Ignored by the Schematic algorithm.",
        "sdsv_click_level" => "Click Level: level of the attack click. 1 is the original circuit, 0 disables the click; values above 1 exaggerate it.",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every special parameter of every instrument has a help text.
    #[test]
    fn every_special_param_has_help() {
        for def in INSTRUMENTS.iter() {
            for sp in def.special_params {
                assert!(!special(sp.name).is_empty(), "no help for {}", sp.name);
            }
        }
    }

    /// Every standard row shown has a help text (Release is never shown).
    #[test]
    fn every_standard_param_has_help() {
        for def in INSTRUMENTS.iter() {
            for sp in def.standard_params {
                if sp.field != F::Release {
                    assert!(
                        !standard(def.index, sp.field).is_empty(),
                        "{} {:?}",
                        def.name,
                        sp.field
                    );
                }
            }
        }
    }
}
