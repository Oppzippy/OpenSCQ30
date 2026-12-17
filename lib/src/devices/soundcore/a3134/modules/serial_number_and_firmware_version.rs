use async_trait::async_trait;
use openscq30_lib_has::Has;
use strum::{EnumIter, EnumString, IntoEnumIterator};

use crate::{
    api::settings::{CategoryId, Setting, SettingId, Value},
    devices::soundcore::{
        a3134::structures::A3134FirmwareVersion,
        common::{
            modules::ModuleCollection,
            settings_manager::{SettingHandler, SettingHandlerError, SettingHandlerResult},
            structures::SerialNumber,
        },
    },
    macros::enum_subset,
};

enum_subset!(
    SettingId,
    #[derive(EnumIter, EnumString)]
    enum SerialNumberAndFirmwareVersionSetting {
        SerialNumber,
        FirmwareVersion,
    }
);

impl<T> ModuleCollection<T>
where
    T: Has<SerialNumber> + Has<A3134FirmwareVersion> + Clone + Send + Sync,
{
    pub fn add_a3134_serial_number_and_firmware_version(&mut self) {
        self.setting_manager.add_handler(
            CategoryId::DeviceInformation,
            SerialNumberAndFirmwareVersionSettingHandler,
        );
    }
}

struct SerialNumberAndFirmwareVersionSettingHandler;

#[async_trait]
impl<T> SettingHandler<T> for SerialNumberAndFirmwareVersionSettingHandler
where
    T: Has<SerialNumber> + Has<A3134FirmwareVersion> + Send,
{
    fn settings(&self) -> Vec<SettingId> {
        SerialNumberAndFirmwareVersionSetting::iter()
            .map(Into::into)
            .collect()
    }

    fn get(&self, state: &T, setting_id: &SettingId) -> Option<Setting> {
        let setting: SerialNumberAndFirmwareVersionSetting = (*setting_id).try_into().ok()?;
        let value = match setting {
            SerialNumberAndFirmwareVersionSetting::SerialNumber => {
                Has::<SerialNumber>::get(state).to_string()
            }
            SerialNumberAndFirmwareVersionSetting::FirmwareVersion => {
                Has::<A3134FirmwareVersion>::get(state).to_string()
            }
        };
        Some(Setting::Information {
            translated_value: value.clone(),
            value,
        })
    }

    async fn set(
        &self,
        _state: &mut T,
        _setting_id: &SettingId,
        _value: Value,
    ) -> SettingHandlerResult<()> {
        Err(SettingHandlerError::ReadOnly)
    }
}
