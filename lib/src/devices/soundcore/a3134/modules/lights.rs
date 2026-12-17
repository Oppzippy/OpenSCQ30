use std::sync::Arc;

use openscq30_lib_has::Has;
use strum::{EnumIter, EnumString, IntoStaticStr};

use crate::{
    api::settings::{CategoryId, SettingId},
    devices::soundcore::{
        a3134::structures::Lights,
        common::{modules::ModuleCollection, packet::PacketIOController},
    },
    macros::enum_subset,
};

mod setting_handler;
mod state_modifier;

enum_subset!(
    SettingId,
    #[derive(EnumString, EnumIter, IntoStaticStr)]
    enum LightsSetting {
        LightsEnabled,
        LightsBrightness,
        LightsMode,
        LightColor1,
        LightColor2,
        LightColor3,
        LightColor4,
        LightColor5,
        LightColor6,
    }
);

impl LightsSetting {
    fn color_index(&self) -> Option<usize> {
        match self {
            Self::LightsEnabled | Self::LightsBrightness | Self::LightsMode => None,
            Self::LightColor1 => Some(0),
            Self::LightColor2 => Some(1),
            Self::LightColor3 => Some(2),
            Self::LightColor4 => Some(3),
            Self::LightColor5 => Some(4),
            Self::LightColor6 => Some(5),
        }
    }
}

impl<T> ModuleCollection<T>
where
    T: Has<Lights> + Clone + Send + Sync,
{
    pub fn add_a3134_lights(&mut self, packet_io: Arc<PacketIOController>) {
        self.setting_manager
            .add_handler(CategoryId::Lights, setting_handler::LightsSettingHandler);
        self.state_modifiers
            .push(Box::new(state_modifier::LightsStateModifier::new(
                packet_io,
            )));
    }
}
