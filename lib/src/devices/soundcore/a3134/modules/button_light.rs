use std::sync::Arc;

use async_trait::async_trait;
use openscq30_lib_has::MaybeHas;
use strum::{EnumIter, EnumString, IntoEnumIterator};
use tokio::sync::watch;

use crate::{
    api::{
        device,
        settings::{CategoryId, Setting, SettingId, Value},
    },
    devices::soundcore::{
        a3134::{packets::outbound::set_button_light, structures::ButtonLight},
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
    enum ButtonLightSetting {
        ButtonLight,
    }
);

impl<T> ModuleCollection<T>
where
    T: MaybeHas<ButtonLight> + Clone + Send + Sync + 'static,
{
    pub fn add_a3134_button_light(&mut self, packet_io: Arc<PacketIOController>) {
        self.setting_manager
            .add_handler(CategoryId::Lights, ButtonLightSettingHandler);
        self.state_modifiers
            .push(Box::new(ButtonLightStateModifier { packet_io }));
    }
}

struct ButtonLightSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for ButtonLightSettingHandler
where
    T: MaybeHas<ButtonLight> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        ButtonLightSetting::iter().map(Into::into).collect()
    }

    fn get(&self, state: &T, setting_id: &SettingId) -> Option<Setting> {
        let _: ButtonLightSetting = (*setting_id).try_into().ok()?;
        Some(Setting::Toggle {
            value: state.maybe_get()?.0,
        })
    }

    async fn set(
        &self,
        state: &mut T,
        _setting_id: &SettingId,
        value: Value,
    ) -> SettingHandlerResult<()> {
        let button_light = state
            .maybe_get_mut()
            .ok_or(SettingHandlerError::MissingData)?;
        *button_light = ButtonLight(value.try_as_bool()?);
        Ok(())
    }
}

struct ButtonLightStateModifier {
    packet_io: Arc<PacketIOController>,
}

#[async_trait]
impl<T> StateModifier<T> for ButtonLightStateModifier
where
    T: MaybeHas<ButtonLight> + Clone + Send + Sync,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        let Some(target) = target_state.maybe_get().copied() else {
            return Ok(());
        };
        if state_sender.borrow().maybe_get() == Some(&target) {
            return Ok(());
        }

        self.packet_io
            .send_with_response(&set_button_light(target))
            .await?;
        state_sender.send_modify(|state| state.set_maybe(Some(target)));
        Ok(())
    }
}
