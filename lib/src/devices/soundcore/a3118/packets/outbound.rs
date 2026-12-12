use std::iter;

use crate::devices::soundcore::{
    a3118,
    common::{packet, structures::OptionalVolumeAdjustmentsExt},
};

/// The a3118 doesn't respond to the usual [0x01, 0x01] state request
pub const REQUEST_STATE_COMMAND: packet::Command = packet::Command([0x01, 0x06]);
pub const SET_EQUALIZER_COMMAND: packet::Command = packet::Command([0x01, 0x82]);
pub const SET_VOICE_PROMPT_COMMAND: packet::Command = packet::Command([0x01, 0x83]);
pub const SET_AUTO_POWER_OFF_COMMAND: packet::Command = packet::Command([0x01, 0x84]);
pub const SET_VOLUME_COMMAND: packet::Command = packet::Command([0x01, 0x88]);
pub const POWER_OFF_COMMAND: packet::Command = packet::Command([0x01, 0x89]);
pub const SET_BASS_UP_COMMAND: packet::Command = packet::Command([0x01, 0x8a]);

pub fn request_state() -> packet::Outbound {
    packet::Outbound::new(REQUEST_STATE_COMMAND, Vec::new())
}

pub fn set_equalizer(
    equalizer_configuration: &a3118::structures::EqualizerConfiguration,
) -> packet::Outbound {
    // The soundcore app sends all 0s for the volume adjustments when selecting a preset, since the
    // device applies the preset itself
    let volume_adjustments =
        if equalizer_configuration.preset_id() == a3118::structures::CUSTOM_EQUALIZER_PRESET_ID {
            equalizer_configuration
                .volume_adjustments_channel_1()
                .bytes()
        } else {
            [0; 9]
        };
    packet::Outbound::new(
        SET_EQUALIZER_COMMAND,
        iter::once(equalizer_configuration.preset_id() as u8)
            .chain(volume_adjustments)
            .collect(),
    )
}

pub fn set_auto_power_off(duration: &a3118::structures::AutoPowerOffDuration) -> packet::Outbound {
    packet::Outbound::new(SET_AUTO_POWER_OFF_COMMAND, duration.bytes().collect())
}

pub fn set_volume(volume: &a3118::structures::Volume) -> packet::Outbound {
    packet::Outbound::new(SET_VOLUME_COMMAND, volume.bytes().collect())
}

pub fn power_off() -> packet::Outbound {
    packet::Outbound::new(POWER_OFF_COMMAND, Vec::new())
}
