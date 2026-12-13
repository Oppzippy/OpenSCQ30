use async_trait::async_trait;
use openscq30_lib_has::MaybeHas;
use tokio::sync::watch;

use crate::{
    api::device,
    devices::soundcore::{
        a3118::{self, packets::inbound::A3118VolumePacket},
        common::{
            packet::{self, Command, inbound::TryToPacket},
            packet_manager::PacketHandler,
        },
    },
};

/// Handles the 01 09 the device sends when its volume buttons are pressed
#[derive(Default)]
pub struct VolumePacketHandler;

impl VolumePacketHandler {
    pub const COMMAND: Command = A3118VolumePacket::COMMAND;
}

#[async_trait]
impl<T> PacketHandler<T> for VolumePacketHandler
where
    T: MaybeHas<a3118::structures::Volume> + Send + Sync,
{
    async fn handle_packet(
        &self,
        state: &watch::Sender<T>,
        packet: &packet::Inbound,
    ) -> device::Result<()> {
        let packet: A3118VolumePacket = packet.try_to_packet()?;
        state.send_if_modified(|state| {
            let modified = state.maybe_get() != Some(&packet.0);
            state.set_maybe(Some(packet.0));
            modified
        });
        Ok(())
    }
}
