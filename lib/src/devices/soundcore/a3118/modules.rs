use openscq30_lib_has::{Has, MaybeHas};

use crate::{
    api::settings::{CategoryId, SettingId},
    devices::soundcore::{
        a3118,
        common::{
            device::SoundcoreDeviceBuilder, modules::flag::FlagConfiguration,
            structures::VoicePrompt,
        },
    },
};

mod auto_power_off;
mod equalizer;
mod power_off;
mod volume;

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: Has<a3118::structures::AutoPowerOffDuration> + Send + Sync + Clone + 'static,
{
    pub fn a3118_auto_power_off(&mut self) {
        let packet_io_controller = self.packet_io_controller().clone();
        self.module_collection()
            .add_a3118_auto_power_off(packet_io_controller);
    }
}

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: Has<a3118::structures::Volume> + Send + Sync + Clone + 'static,
{
    pub fn a3118_volume(&mut self, max_volume: u8) {
        let packet_io_controller = self.packet_io_controller().clone();
        self.module_collection()
            .add_a3118_volume(packet_io_controller, max_volume);
    }
}

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: Has<a3118::structures::EqualizerConfiguration> + Clone + Send + Sync + 'static,
{
    pub async fn a3118_equalizer(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        let database = self.database();
        let device_model = self.device_model();
        let change_notify = self.change_notify();
        self.module_collection()
            .add_a3118_equalizer(packet_io, database, device_model, change_notify)
            .await;
    }
}

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: Has<a3118::structures::PowerOffPending> + Clone + Send + Sync + 'static,
{
    pub fn a3118_power_off(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        self.module_collection().add_a3118_power_off(packet_io);
    }
}

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: MaybeHas<VoicePrompt> + Clone + Send + Sync + 'static,
{
    /// The a3118 uses a different command for setting voice prompt than other devices
    pub fn a3118_voice_prompt(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        self.module_collection().add_flag::<VoicePrompt>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::Miscellaneous,
                setting_id: SettingId::VoicePrompt,
                set_command: a3118::packets::outbound::SET_VOICE_PROMPT_COMMAND,
                update_command: None,
                is_inverted: false,
            },
        );
    }
}

impl<StateType> SoundcoreDeviceBuilder<StateType>
where
    StateType: MaybeHas<a3118::structures::BassUp> + Clone + Send + Sync + 'static,
{
    pub fn a3118_bass_up(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        self.module_collection()
            .add_flag::<a3118::structures::BassUp>(
                packet_io,
                FlagConfiguration {
                    category_id: CategoryId::Miscellaneous,
                    setting_id: SettingId::BassUp,
                    set_command: a3118::packets::outbound::SET_BASS_UP_COMMAND,
                    update_command: Some(a3118::packets::inbound::BASS_UP_UPDATE_COMMAND),
                    is_inverted: false,
                },
            );
    }
}
