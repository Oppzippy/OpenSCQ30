use async_trait::async_trait;
use openscq30_lib_has::{Has, MaybeHas};
use std::sync::Arc;
use tokio::sync::watch;

use crate::{
    api::device,
    devices::soundcore::common::{
        modules::{
            button_configuration::{ButtonConfigurationSettings, ButtonSettings},
            reset_button_configuration::ResetButtonConfigurationPending,
        },
        packet::{self, PacketIOController, outbound::ToPacket},
        state_modifier::StateModifier,
        structures::button_configuration::{Button, ButtonStatusCollection},
    },
};

pub struct ButtonConfigurationStateModifier<const NUM_BUTTONS: usize, const NUM_PRESS_KINDS: usize>
{
    packet_io: Arc<PacketIOController>,
    supports_set_all_packet: bool,
    button_data: [ButtonData; NUM_BUTTONS],
    set_button_action_command_override: Option<packet::Command>,
}

#[derive(Copy, Clone)]
struct ButtonData {
    button: Button,
    button_settings: ButtonSettings,
}

impl<const NUM_BUTTONS: usize, const NUM_PRESS_KINDS: usize>
    ButtonConfigurationStateModifier<NUM_BUTTONS, NUM_PRESS_KINDS>
{
    pub fn new(
        packet_io: Arc<PacketIOController>,
        settings: &ButtonConfigurationSettings<NUM_BUTTONS, NUM_PRESS_KINDS>,
    ) -> Self {
        Self {
            packet_io,
            supports_set_all_packet: settings.supports_set_all_packet,
            button_data: settings.order.map(|button| ButtonData {
                button,
                button_settings: settings.button_settings(button).unwrap(),
            }),
            set_button_action_command_override: settings.set_button_action_command_override,
        }
    }

    async fn set_all<StateT>(
        &self,
        state_sender: &watch::Sender<StateT>,
        target_statuses: &ButtonStatusCollection<NUM_BUTTONS>,
    ) -> device::Result<()>
    where
        StateT: MaybeHas<ButtonStatusCollection<NUM_BUTTONS>>,
    {
        self.packet_io
            .send_with_response(
                &packet::outbound::SetAllButtonConfigurations {
                    buttons: target_statuses,
                    parse_settings: &self
                        .button_data
                        .map(|data| data.button_settings.parse_settings),
                }
                .to_packet(),
            )
            .await?;
        state_sender.send_modify(|state| {
            let maybe_statuses: Option<&mut ButtonStatusCollection<NUM_BUTTONS>> =
                state.maybe_get_mut();
            if let Some(statuses) = maybe_statuses {
                *statuses = *target_statuses;
            }
        });
        Ok(())
    }

    async fn set_one<StateT>(
        &self,
        state_sender: &watch::Sender<StateT>,
        current_statuses: &ButtonStatusCollection<NUM_BUTTONS>,
        target_statuses: &ButtonStatusCollection<NUM_BUTTONS>,
        index: usize,
    ) -> device::Result<()>
    where
        StateT: MaybeHas<ButtonStatusCollection<NUM_BUTTONS>>,
    {
        let current = current_statuses.0[index];
        let target = target_statuses.0[index];
        if current == target {
            return Ok(());
        }

        let ButtonData {
            button,
            button_settings,
        } = self.button_data[index];

        if current.action != target.action {
            self.packet_io
                .send_with_response(
                    &packet::outbound::SetButtonConfiguration {
                        command_override: self.set_button_action_command_override,
                        button_id: button_settings.button_id,
                        side: button.side(),
                        action_id: target
                            .action
                            .byte(button_settings.parse_settings.action_kind),
                    }
                    .to_packet(),
                )
                .await?;
        }
        if current.enabled != target.enabled
            && let Some(enabled) = target.enabled
        {
            self.packet_io
                .send_with_response(
                    &packet::outbound::SetButtonConfigurationEnabled {
                        button_id: button_settings.button_id,
                        side: button.side(),
                        enabled: enabled.byte(button_settings.parse_settings.enabled_flag_kind),
                    }
                    .to_packet(),
                )
                .await?;
        }

        state_sender.send_modify(|state| {
            let maybe_statuses: Option<&mut ButtonStatusCollection<NUM_BUTTONS>> =
                state.maybe_get_mut();
            if let Some(statuses) = maybe_statuses {
                statuses.0[index] = target;
            }
        });
        Ok(())
    }
}

#[async_trait]
impl<const NUM_BUTTONS: usize, const NUM_PRESS_KINDS: usize, T> StateModifier<T>
    for ButtonConfigurationStateModifier<NUM_BUTTONS, NUM_PRESS_KINDS>
where
    T: MaybeHas<ButtonStatusCollection<NUM_BUTTONS>>
        + Has<ResetButtonConfigurationPending>
        + Clone
        + Send
        + Sync,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        // If we are resetting buttons to default, don't immediately put them back as they were afterwards
        let is_reset_pending: ResetButtonConfigurationPending = *target_state.get();
        if is_reset_pending.0 {
            return Ok(());
        }

        // The device may not support this button configuration
        let Some(target_statuses) =
            MaybeHas::<ButtonStatusCollection<NUM_BUTTONS>>::maybe_get(target_state)
        else {
            return Ok(());
        };
        let Some(current_statuses) = state_sender.borrow().maybe_get().copied() else {
            return Ok(());
        };

        let num_buttons_not_in_target_state =
            count_buttons_not_in_target_state(&current_statuses, target_statuses);
        if num_buttons_not_in_target_state == 0 {
            return Ok(());
        }

        // even if set all packet is supported, only use it if we need to make multiple changes
        if self.supports_set_all_packet && num_buttons_not_in_target_state > 1 {
            self.set_all(state_sender, target_statuses).await?;
        } else {
            for index in 0..NUM_BUTTONS {
                self.set_one(state_sender, &current_statuses, target_statuses, index)
                    .await?;
            }
        }

        Ok(())
    }
}

fn count_buttons_not_in_target_state<const NUM_BUTTONS: usize>(
    current_statuses: &ButtonStatusCollection<NUM_BUTTONS>,
    target_statuses: &ButtonStatusCollection<NUM_BUTTONS>,
) -> usize {
    current_statuses
        .0
        .iter()
        .zip(&target_statuses.0)
        .filter(|(current, target)| current != target)
        .count()
}
