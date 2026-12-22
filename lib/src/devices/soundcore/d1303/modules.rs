use crate::devices::soundcore::{common::device::SoundcoreDeviceBuilder, d1303::state::D1303State};

mod auto_stop_timer;
mod auto_switch_once_asleep;
mod flags;

macro_rules! flag {
    ($name: ident) => {
        paste::paste! {
            pub fn [< d1303_ $name >](&mut self) {
                let packet_io = self.packet_io_controller().clone();
                self.module_collection()
                    .[< add_d1303_ $name >](packet_io);
            }
        }
    };
}

impl SoundcoreDeviceBuilder<D1303State> {
    flag!(auto_power_off_prompt);
    flag!(listening_mode_prompt);
    flag!(incoming_calls_during_bluetooth_mode);
    flag!(tap_controls_disabled);
    flag!(noise_canceling_prompt);

    pub fn d1303_auto_stop_timer(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        self.module_collection()
            .add_d1303_auto_stop_timer(packet_io);
    }

    pub fn d1303_auto_switch_once_asleep(&mut self) {
        let packet_io = self.packet_io_controller().clone();
        self.module_collection()
            .add_d1303_auto_switch_once_asleep(packet_io);
    }
}
