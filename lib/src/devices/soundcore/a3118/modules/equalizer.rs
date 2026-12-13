use std::sync::Arc;

use openscq30_lib_has::Has;
use tokio::sync::watch;

use crate::{
    DeviceModel,
    devices::soundcore::{
        a3118,
        common::{
            modules::{
                ModuleCollection,
                equalizer::{EqualizerModuleSettings, EqualizerPreset, InvisibleBandsMode},
            },
            packet::PacketIOController,
            structures::VolumeAdjustments,
        },
    },
    i18n::fl,
    storage::OpenSCQ30Database,
};

mod state_modifier;

impl<T> ModuleCollection<T>
where
    T: Has<a3118::structures::EqualizerConfiguration> + Clone + Send + Sync + 'static,
{
    pub async fn add_a3118_equalizer(
        &mut self,
        packet_io: Arc<PacketIOController>,
        database: Arc<OpenSCQ30Database>,
        device_model: DeviceModel,
        change_notify: watch::Sender<()>,
    ) {
        self.add_equalizer_with_custom_state_modifier(
            database,
            device_model,
            change_notify,
            Box::new(state_modifier::EqualizerStateModifier::new(packet_io)),
            module_settings(),
        )
        .await;
    }
}

pub fn module_settings() -> EqualizerModuleSettings<9, 9, -80, 80, 1> {
    EqualizerModuleSettings {
        custom_preset_id: Some(a3118::structures::CUSTOM_EQUALIZER_PRESET_ID),
        band_hz: [80, 150, 300, 600, 1200, 2500, 5000, 9000, 13000],
        invisible_bands_mode: InvisibleBandsMode::Fixed(Vec::new()),
        preset_min_volume: -80,
        preset_max_volume: 80,
        // The device applies presets itself, so their volume adjustments are unknown. The soundcore
        // app doesn't display them either.
        presets: vec![
            EqualizerPreset {
                name: "AnkerSignature",
                localized_name: || fl!("anker-signature"),
                id: 0,
                volume_adjustments: VolumeAdjustments::new([0, 0, 0, 0, 0, 0, 0, 0, 0]),
            },
            EqualizerPreset {
                name: "Voice",
                localized_name: || fl!("voice"),
                id: 1,
                volume_adjustments: VolumeAdjustments::new([0, 0, 0, 0, 0, 0, 0, 0, 0]),
            },
            EqualizerPreset {
                name: "TrebleBoost",
                localized_name: || fl!("treble-boost"),
                id: 2,
                volume_adjustments: VolumeAdjustments::new([0, 0, 0, 0, 0, 0, 0, 0, 0]),
            },
            EqualizerPreset {
                name: "Balanced",
                localized_name: || fl!("balanced"),
                id: 3,
                volume_adjustments: VolumeAdjustments::new([0, 0, 0, 0, 0, 0, 0, 0, 0]),
            },
        ],
    }
}
