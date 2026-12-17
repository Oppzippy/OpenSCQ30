use std::sync::Arc;

use openscq30_lib_has::Has;
use tokio::sync::watch;

use crate::{
    DeviceModel,
    devices::soundcore::{
        a3134::structures::{
            self, A3134EqualizerConfiguration, BassUp, CUSTOM_EQUALIZER_PRESET_ID,
            EqualizerBandTuning,
        },
        common::{
            modules::{
                ModuleCollection,
                equalizer::{EqualizerModuleSettings, InvisibleBandsMode},
            },
            packet::PacketIOController,
        },
    },
    storage::OpenSCQ30Database,
};

mod state_modifier;

impl<T> ModuleCollection<T>
where
    T: Has<A3134EqualizerConfiguration>
        + Has<EqualizerBandTuning>
        + Has<BassUp>
        + Clone
        + Send
        + Sync
        + 'static,
{
    pub async fn add_a3134_equalizer(
        &mut self,
        packet_io: Arc<PacketIOController>,
        database: Arc<OpenSCQ30Database>,
        device_model: DeviceModel,
        change_notify: watch::Sender<()>,
        band_hz: [u16; 9],
    ) {
        self.add_equalizer_with_custom_state_modifier(
            database,
            device_model,
            change_notify,
            Box::new(state_modifier::EqualizerStateModifier::new(packet_io)),
            module_settings(band_hz),
        )
        .await;
    }
}

fn module_settings(band_hz: [u16; 9]) -> EqualizerModuleSettings<9, 9, -60, 60, 1> {
    EqualizerModuleSettings {
        custom_preset_id: Some(CUSTOM_EQUALIZER_PRESET_ID.into()),
        band_hz,
        invisible_bands_mode: InvisibleBandsMode::Fixed(Vec::new()),
        preset_min_volume: -60,
        preset_max_volume: 60,
        presets: structures::equalizer_presets().to_vec(),
    }
}
