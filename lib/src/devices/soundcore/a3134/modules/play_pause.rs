use std::sync::Arc;

use async_trait::async_trait;
use openscq30_lib_has::Has;
use strum::{EnumIter, EnumString, IntoEnumIterator};
use tokio::sync::watch;

use crate::{
    api::{
        device,
        settings::{CategoryId, Setting, SettingId, Value},
    },
    devices::soundcore::{
        a3134::{packets::outbound::play_pause, structures::PlayPausePending},
        common::{
            modules::ModuleCollection,
            packet::PacketIOController,
            settings_manager::{SettingHandler, SettingHandlerResult},
            state_modifier::StateModifier,
        },
    },
    macros::enum_subset,
};

enum_subset!(
    SettingId,
    #[derive(EnumIter, EnumString)]
    enum PlayPauseSetting {
        PlayPause,
    }
);

impl<T> ModuleCollection<T>
where
    T: Has<PlayPausePending> + Clone + Send + Sync + 'static,
{
    pub fn add_a3134_play_pause(&mut self, packet_io: Arc<PacketIOController>) {
        self.setting_manager
            .add_handler(CategoryId::Miscellaneous, PlayPauseSettingHandler);
        self.state_modifiers
            .push(Box::new(PlayPauseStateModifier { packet_io }));
    }
}

struct PlayPauseSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for PlayPauseSettingHandler
where
    T: Has<PlayPausePending> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        PlayPauseSetting::iter().map(Into::into).collect()
    }

    fn get(&self, _state: &T, setting_id: &SettingId) -> Option<Setting> {
        let _: PlayPauseSetting = (*setting_id).try_into().ok()?;
        Some(Setting::Action)
    }

    async fn set(
        &self,
        state: &mut T,
        _setting_id: &SettingId,
        _value: Value,
    ) -> SettingHandlerResult<()> {
        *state.get_mut() = PlayPausePending(true);
        Ok(())
    }
}

struct PlayPauseStateModifier {
    packet_io: Arc<PacketIOController>,
}

#[async_trait]
impl<T> StateModifier<T> for PlayPauseStateModifier
where
    T: Has<PlayPausePending> + Clone + Send + Sync,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        if *target_state.get() == PlayPausePending(true) {
            self.packet_io.send_with_response(&play_pause()).await?;
            state_sender.send_modify(|state| *state.get_mut() = PlayPausePending(false));
        }
        Ok(())
    }
}
