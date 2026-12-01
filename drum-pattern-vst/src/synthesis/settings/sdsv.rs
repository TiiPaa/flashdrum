//! [356] SDS-V typed controls. Persistence stays the shared `special[32]`
//! layout: index 4 is reserved by the p-lock fields.
use crate::synthesis::VoiceSettings;

#[derive(Clone, Copy, Debug)]
pub struct SdsvSettings {
    pub common: VoiceSettings,
    pub bend: f32,
    pub bend_time: f32,
    pub bend_mode: f32,
    pub sweep: f32,
    pub reso: f32,
    pub balance: f32,
    pub click: f32,
    pub click_time: f32,
    pub click_level: f32,
    pub rim: f32,
    pub wave: f32,
    pub vel_bright: f32,
}

impl From<VoiceSettings> for SdsvSettings {
    fn from(v: VoiceSettings) -> Self {
        Self {
            common: v,
            bend: v.special[0],
            bend_time: v.special[1],
            bend_mode: v.special[2],
            sweep: v.special[3],
            reso: v.special[5],
            balance: v.special[6],
            click: v.special[7],
            click_time: v.special[8],
            click_level: v.special[9],
            rim: v.special[10],
            wave: v.special[11],
            vel_bright: v.special[12],
        }
    }
}

impl From<SdsvSettings> for VoiceSettings {
    fn from(s: SdsvSettings) -> Self {
        let mut v = s.common;
        v.special[0] = s.bend;
        v.special[1] = s.bend_time;
        v.special[2] = s.bend_mode;
        v.special[3] = s.sweep;
        v.special[5] = s.reso;
        v.special[6] = s.balance;
        v.special[7] = s.click;
        v.special[8] = s.click_time;
        v.special[9] = s.click_level;
        v.special[10] = s.rim;
        v.special[11] = s.wave;
        v.special[12] = s.vel_bright;
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    crate::settings_roundtrip_test!(sdsv_settings_roundtrip, sdsv, SdsvSettings);
}
