use crate::devices::soundcore::common::modules::equalizer::{self, EqualizerModuleSettings};

pub fn equalizer_settings() -> EqualizerModuleSettings<8, 10, -120, 134, 1> {
    let mut settings = equalizer::common_settings();
    if let Some(bass_booster) = settings
        .presets
        .iter_mut()
        .find(|preset| preset.name == "BassBooster")
    {
        // Verified on Soundcore Q21i NC hardware (and observed in Q20i state update packets):
        // the official app uses 0x7e7e for Bass Booster rather than the usual 0x0002, matching
        // A3005 (Q11i), A3035 (Space One), A3062 (Space One Pro), and D1402 (Space 2).
        bass_booster.id = 0x7e7e;
    }
    settings
}
