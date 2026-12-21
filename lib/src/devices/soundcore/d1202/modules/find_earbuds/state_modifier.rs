use std::sync::Arc;

use async_trait::async_trait;
use openscq30_lib_has::Has;
use tokio::sync::watch;

use crate::{
    api::device,
    devices::soundcore::{
        common::{packet::PacketIOController, state_modifier::StateModifier},
        d1202::{self, structures::FindEarbudsPending},
    },
};

pub struct FindEarbudsStateModifier {
    packet_io: Arc<PacketIOController>,
}

impl FindEarbudsStateModifier {
    pub fn new(packet_io: Arc<PacketIOController>) -> Self {
        Self { packet_io }
    }
}

#[async_trait]
impl<T> StateModifier<T> for FindEarbudsStateModifier
where
    T: Has<FindEarbudsPending> + Clone + Send + Sync,
{
    async fn move_to_state(
        &self,
        state_sender: &watch::Sender<T>,
        target_state: &T,
    ) -> device::Result<()> {
        let pending: &FindEarbudsPending = target_state.get();
        if let Some(request) = pending.0 {
            self.packet_io
                .send_with_response(&d1202::packets::outbound::find_earbuds(
                    request.left_beep,
                    request.right_beep,
                ))
                .await?;
            // We don't know whether the device stops beeping on its own or
            // reports find state, so clear the one-shot request immediately.
            state_sender.send_modify(|state| {
                let pending: &mut FindEarbudsPending = state.get_mut();
                *pending = FindEarbudsPending::default();
            });
        }
        Ok(())
    }
}
