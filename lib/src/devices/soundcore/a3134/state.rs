use openscq30_lib_macros::Has;

use crate::devices::soundcore::{
    a3134::{
        packets::inbound::{A3134StateUpdatePacket, ButtonLightPacket},
        structures::{
            self, A3134EqualizerConfiguration, A3134FirmwareVersion, Auracast, BassUp, ButtonLight,
            EqualizerBandTuning, Lights, PlayPausePending, Volume,
        },
    },
    common::{
        state::Update,
        structures::{AutoPowerOff, SerialNumber, SingleBattery, VoicePrompt},
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct A3134State {
    volume: Volume,
    battery: SingleBattery,
    voice_prompt: VoicePrompt,
    auto_power_off: AutoPowerOff,
    firmware_version: A3134FirmwareVersion,
    serial_number: SerialNumber,
    bass_up: BassUp,
    equalizer_configuration: A3134EqualizerConfiguration,
    equalizer_band_tuning: EqualizerBandTuning,
    lights: Lights,
    auracast: Auracast,
    #[has(maybe)]
    button_light: Option<ButtonLight>,
    play_pause_pending: PlayPausePending,
}

impl A3134State {
    pub fn new(packet: A3134StateUpdatePacket, button_light: Option<ButtonLightPacket>) -> Self {
        let A3134StateUpdatePacket {
            volume,
            battery,
            voice_prompt,
            auto_power_off,
            firmware_version,
            serial_number,
            bass_up,
            equalizer_configuration,
            equalizer_band_tuning,
            lights,
            auracast,
        } = packet;
        Self {
            volume,
            battery,
            voice_prompt,
            auto_power_off,
            firmware_version,
            serial_number,
            bass_up,
            equalizer_configuration: structures::effective_equalizer_configuration(
                equalizer_configuration,
            ),
            equalizer_band_tuning,
            lights,
            auracast,
            button_light: button_light.map(|packet| packet.0),
            play_pause_pending: PlayPausePending::default(),
        }
    }
}

impl Update<A3134StateUpdatePacket> for A3134State {
    fn update(&mut self, partial: A3134StateUpdatePacket) {
        let button_light = self.button_light.map(ButtonLightPacket);
        *self = Self::new(partial, button_light);
    }
}
