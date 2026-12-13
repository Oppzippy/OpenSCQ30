mod state_update;
mod volume;

pub use state_update::*;
pub use volume::*;

use crate::devices::soundcore::common::packet;

/// Sent by the device when its Bass button is pressed
pub const BASS_UP_UPDATE_COMMAND: packet::Command = packet::Command([0x01, 0x0a]);
