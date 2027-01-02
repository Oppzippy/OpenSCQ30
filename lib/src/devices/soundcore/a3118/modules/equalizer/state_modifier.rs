use async_trait::async_trait;
use openscq30_lib_has::Has;
use std::sync::Arc;
use tokio::sync::watch;

use crate::{
    api::device,
    devices::soundcore::{
        a3118,
        common::{packet::PacketIOController, state_modifier::StateModifier},
    },
};

pub struct EqualizerStateModifier {
    packet_io: Arc<PacketIOController>,
}

impl EqualizerStateModifier {
    pub fn new(packet_io: Arc<PacketIOController>) -> Self {
        Self { packet_io }
    }
}

#[async_trait]
impl<T> StateModifier<T> for EqualizerStateModifier
where
    T: Has<a3118::structures::EqualizerConfiguration> + Clone + Send + Sync + 'static,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        let state = *state_sender.borrow().get();
        let target =
            if target_state.get().preset_id() == a3118::structures::CUSTOM_EQUALIZER_PRESET_ID {
                *target_state.get()
            } else {
                // The device keeps the custom volume adjustments while a preset is selected, and the
                // presets' own volume adjustments are unknown, so keep the custom ones rather than the
                // preset's placeholder values. This way, switching back to custom restores them.
                a3118::structures::EqualizerConfiguration::new(
                    target_state.get().preset_id(),
                    *state.volume_adjustments(),
                )
            };

        if target == state {
            return Ok(());
        }

        // preset and volume adjustments are set together in one packet
        self.packet_io
            .send_with_response(&a3118::packets::outbound::set_equalizer(&target))
            .await?;

        state_sender.send_modify(|state| *state.get_mut() = target);
        Ok(())
    }
}
