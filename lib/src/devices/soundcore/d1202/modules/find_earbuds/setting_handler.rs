use async_trait::async_trait;
use openscq30_lib_has::Has;
use strum::IntoEnumIterator;

use crate::{
    api::settings::{Setting, SettingId, Value},
    devices::soundcore::{
        common::settings_manager::{SettingHandler, SettingHandlerResult},
        d1202::structures::{FindEarbudsPending, FindEarbudsRequest},
    },
};

use super::FindEarbudsSetting;

#[derive(Default)]
pub struct FindEarbudsSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for FindEarbudsSettingHandler
where
    T: Has<FindEarbudsPending> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        FindEarbudsSetting::iter().map(Into::into).collect()
    }

    // One-shot actions: the device does not report find state back to us, so
    // these are write-only and never pretend to hold a readable value.
    fn get(&self, _state: &T, setting_id: &SettingId) -> Option<Setting> {
        let setting: FindEarbudsSetting = (*setting_id).try_into().ok()?;
        Some(match setting {
            FindEarbudsSetting::FindLeftEarbud
            | FindEarbudsSetting::FindRightEarbud
            | FindEarbudsSetting::FindBothEarbuds
            | FindEarbudsSetting::StopFindingEarbuds => Setting::Action,
        })
    }

    async fn set(
        &self,
        state: &mut T,
        setting_id: &SettingId,
        _value: Value,
    ) -> SettingHandlerResult<()> {
        let setting: FindEarbudsSetting = (*setting_id)
            .try_into()
            .expect("already filtered to valid values only by SettingsManager");
        let request = match setting {
            FindEarbudsSetting::FindLeftEarbud => FindEarbudsRequest {
                left_beep: true,
                right_beep: false,
            },
            FindEarbudsSetting::FindRightEarbud => FindEarbudsRequest {
                left_beep: false,
                right_beep: true,
            },
            FindEarbudsSetting::FindBothEarbuds => FindEarbudsRequest {
                left_beep: true,
                right_beep: true,
            },
            FindEarbudsSetting::StopFindingEarbuds => FindEarbudsRequest {
                left_beep: false,
                right_beep: false,
            },
        };
        let pending: &mut FindEarbudsPending = state.get_mut();
        *pending = FindEarbudsPending(Some(request));
        Ok(())
    }
}
