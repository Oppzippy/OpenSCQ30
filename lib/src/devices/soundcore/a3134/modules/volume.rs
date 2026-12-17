use std::sync::Arc;

use async_trait::async_trait;
use openscq30_lib_has::MaybeHas;
use strum::{EnumIter, EnumString, IntoEnumIterator};
use tokio::sync::watch;

use crate::{
    api::{
        device,
        settings::{self, CategoryId, Setting, SettingId, Value},
    },
    devices::soundcore::{
        a3134::{packets::outbound::set_volume, structures::Volume},
        common::{
            modules::ModuleCollection,
            packet::PacketIOController,
            settings_manager::{SettingHandler, SettingHandlerError, SettingHandlerResult},
            state_modifier::StateModifier,
        },
    },
    macros::enum_subset,
};

enum_subset!(
    SettingId,
    #[derive(EnumIter, EnumString)]
    enum VolumeSetting {
        Volume,
    }
);

impl<T> ModuleCollection<T>
where
    T: MaybeHas<Volume> + Clone + Send + Sync + 'static,
{
    pub fn add_a3134_volume(&mut self, packet_io: Arc<PacketIOController>) {
        self.setting_manager
            .add_handler(CategoryId::Miscellaneous, VolumeSettingHandler);
        self.state_modifiers
            .push(Box::new(VolumeStateModifier { packet_io }));
    }
}

struct VolumeSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for VolumeSettingHandler
where
    T: MaybeHas<Volume> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        VolumeSetting::iter().map(Into::into).collect()
    }

    fn get(&self, state: &T, setting_id: &SettingId) -> Option<Setting> {
        let volume = state.maybe_get()?;
        let _: VolumeSetting = (*setting_id).try_into().ok()?;
        Some(Setting::I32Range {
            setting: settings::Range {
                range: 0..=Volume::MAX.into(),
                step: 1,
            },
            value: volume.0.into(),
        })
    }

    async fn set(
        &self,
        state: &mut T,
        setting_id: &SettingId,
        value: Value,
    ) -> SettingHandlerResult<()> {
        let volume = state
            .maybe_get_mut()
            .ok_or(SettingHandlerError::MissingData)?;
        let _: VolumeSetting = (*setting_id)
            .try_into()
            .expect("already filtered to valid values only by SettingsManager");
        *volume = Volume(value.try_as_i32()?.clamp(0, Volume::MAX.into()) as u8);
        Ok(())
    }
}

struct VolumeStateModifier {
    packet_io: Arc<PacketIOController>,
}

#[async_trait]
impl<T> StateModifier<T> for VolumeStateModifier
where
    T: MaybeHas<Volume> + Clone + Send + Sync,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        let target = target_state.maybe_get();
        {
            let state = state_sender.borrow();
            if state.maybe_get() == target {
                return Ok(());
            }
        }

        if let Some(target) = target {
            self.packet_io
                .send_with_response(&set_volume(*target))
                .await?;
        }
        state_sender.send_modify(|state| state.set_maybe(target.copied()));
        Ok(())
    }
}
