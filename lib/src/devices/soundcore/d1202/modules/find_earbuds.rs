mod setting_handler;
mod state_modifier;

use std::sync::Arc;

use openscq30_lib_has::Has;
use strum::{EnumIter, EnumString};

use crate::{
    api::settings::{CategoryId, SettingId},
    devices::soundcore::{
        common::{modules::ModuleCollection, packet::PacketIOController},
        d1202,
    },
    macros::enum_subset,
};

enum_subset!(
    SettingId,
    #[derive(EnumIter, EnumString)]
    enum FindEarbudsSetting {
        FindLeftEarbud,
        FindRightEarbud,
        FindBothEarbuds,
        StopFindingEarbuds,
    }
);

impl<T> ModuleCollection<T>
where
    T: Has<d1202::structures::FindEarbudsPending> + Clone + Send + Sync + 'static,
{
    pub fn add_d1202_find_earbuds(&mut self, packet_io: Arc<PacketIOController>) {
        self.setting_manager.add_handler(
            CategoryId::Miscellaneous,
            setting_handler::FindEarbudsSettingHandler,
        );
        self.state_modifiers
            .push(Box::new(state_modifier::FindEarbudsStateModifier::new(
                packet_io,
            )));
    }
}
