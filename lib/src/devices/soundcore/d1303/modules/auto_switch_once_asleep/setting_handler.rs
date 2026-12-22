use async_trait::async_trait;
use openscq30_lib_has::Has;
use strum::IntoEnumIterator;

use crate::{
    api::settings::{Setting, SettingId, Value},
    devices::soundcore::{
        common::settings_manager::{SettingHandler, SettingHandlerResult},
        d1303::structures::AutoSwitchOnceAsleep,
    },
};

use super::AutoSwitchOnceAsleepSetting;

#[derive(Default)]
pub struct AutoSwitchOnceAsleepSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for AutoSwitchOnceAsleepSettingHandler
where
    T: Has<AutoSwitchOnceAsleep> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        AutoSwitchOnceAsleepSetting::iter()
            .map(Into::into)
            .collect()
    }

    fn get(&self, state: &T, setting_id: &SettingId) -> Option<Setting> {
        let _: AutoSwitchOnceAsleepSetting = (*setting_id).try_into().ok()?;
        let value: &AutoSwitchOnceAsleep = state.get();
        Some(Setting::select_from_enum_all_variants(*value))
    }

    async fn set(
        &self,
        state: &mut T,
        _setting_id: &SettingId,
        value: Value,
    ) -> SettingHandlerResult<()> {
        let selected: AutoSwitchOnceAsleep = value.try_as_enum_variant()?;
        *state.get_mut() = selected;
        Ok(())
    }
}
