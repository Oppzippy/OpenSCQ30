use itertools::Itertools;

use crate::devices::soundcore::{
    common::{self, packet, structures::OptionalVolumeAdjustmentsExt},
    d1202,
};

pub fn set_spatial_audio(spatial_audio: &d1202::structures::SpatialAudio) -> packet::Outbound {
    packet::Outbound::new(
        packet::Command([16, 129]),
        vec![
            u8::from(spatial_audio.is_enabled),
            0,
            spatial_audio.mode as u8,
        ],
    )
}

pub fn set_equalizer_configuration<
    const CHANNELS: usize,
    const BANDS: usize,
    const MIN_VOLUME: i16,
    const MAX_VOLUME: i16,
    const FRACTION_DIGITS: u8,
>(
    equalizer_configuration: &common::structures::EqualizerConfiguration<
        CHANNELS,
        BANDS,
        MIN_VOLUME,
        MAX_VOLUME,
        FRACTION_DIGITS,
    >,
    hear_id: &common::structures::CustomHearId<CHANNELS, BANDS>,
) -> packet::Outbound {
    /*
    Example:
    254, 254, // preset id
    0, 0, // hear id favorite music genre
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, // eq left
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, // eq right
    0,   // unknown
    0,   // unknown
    1,   // is hear id enabled
    145, 147, 139, 141, 122, 111, 105, 100, 60, 60, // hear id eq left
    145, 147, 139, 141, 122, 111, 105, 100, 60, 60, // hear id eq right
    0, 0, 0, 0, // hear id timestamp
    1, // hear id type
    145, 147, 139, 130, 122, 133, 175, 114, 60, 0, // hear id custom eq left
    145, 147, 139, 130, 122, 133, 175, 114, 60, 0, // hear id custom eq right
    145, 0, 147, 0, 139, 0, 130, 0, 122, 0, 133, 0, 175, 0, 114, 0, 60, 0, 0, 0, // effective eq left with interleaved 0s
    145, 0, 147, 0, 139, 0, 130, 0, 122, 0, 133, 0, 175, 0, 114, 0, 60, 0, 0, 0, // effective eq right with interleaved 0s
    0, // unknown
    0, // unknown
    */

    // if hear id is favorite music genre, hear id initial should be modified in some unknown way
    // by favorite music genre. Since I don't know how that modification is performed, ignore it
    // for now. We don't support enabling hear id anyway, so it shouldn't matter.
    let active_volume_adjustments: Vec<u8> = if hear_id.is_enabled {
        if hear_id.hear_id_type == common::structures::HearIdType::Custom {
            // we could collect_array if we could do [u8; CHANNELS * BANDS], but unfortunately, that's not a thing
            hear_id.custom_volume_adjustment_bytes().collect()
        } else {
            hear_id.volume_adjustment_bytes().collect()
        }
    } else {
        equalizer_configuration
            .volume_adjustments()
            .iter()
            .flat_map(|v| v.bytes())
            .collect()
    };
    let active_volume_adjustments_len = active_volume_adjustments.len();
    let body = equalizer_configuration
        .preset_id()
        .to_le_bytes()
        .into_iter()
        .chain(hear_id.favorite_music_genre.bytes())
        .chain(
            equalizer_configuration
                .volume_adjustments()
                .iter()
                .flat_map(|v| v.bytes()),
        )
        .chain(std::iter::repeat_n(0, 2)) // unknown
        .chain(std::iter::once(u8::from(hear_id.is_enabled)))
        .chain(hear_id.volume_adjustment_bytes())
        .chain(hear_id.time.to_be_bytes())
        .chain(std::iter::once(hear_id.hear_id_type as u8))
        .chain(hear_id.custom_volume_adjustment_bytes())
        .chain(
            active_volume_adjustments
                .into_iter()
                .interleave(std::iter::repeat_n(0, active_volume_adjustments_len)),
        )
        .chain(std::iter::repeat_n(0, 2))
        .collect();
    packet::Outbound::new(packet::Command([3, 135]), body)
}

/// Ask the device to beep the requested earbud(s), or to stop beeping when
/// both flags are false.
///
/// The payload is `[left_beep, right_beep, 0]`. The third byte was always 0 in
/// captures from the official app, so we send 0 as well.
///
/// The left/right byte order is inferred from the order of taps in the official
/// app's capture and still needs to be confirmed on real hardware (P31i /
/// R60i NC, firmware 04.89): right-only, left-only, both, then all-off should beep
/// the expected bud, and the all-off frame should silence them.
pub fn find_earbuds(left_beep: bool, right_beep: bool) -> packet::Outbound {
    packet::Outbound::new(
        packet::Command([0x10, 0x89]),
        vec![u8::from(left_beep), u8::from(right_beep), 0],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::soundcore::common::packet::ChecksumKind;

    // Mirrors common::packet::checksum::calculate_checksum so these vectors
    // also verify the checksum independently of the frame builder.
    fn checksum(bytes: &[u8]) -> u8 {
        bytes.iter().fold(0_u8, |acc, byte| acc.wrapping_add(*byte))
    }

    fn assert_frame(left: bool, right: bool, expected: &[u8]) {
        let frame = find_earbuds(left, right).bytes(ChecksumKind::Suffix);
        assert_eq!(frame.as_slice(), expected);
        // The checksum is the sum of all preceding bytes, mod 256.
        assert_eq!(checksum(&frame[..frame.len() - 1]), frame[frame.len() - 1]);
    }

    #[test]
    fn find_earbuds_both_on_frame() {
        assert_frame(
            true,
            true,
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x10, 0x89, 0x0d, 0x00, 0x01, 0x01, 0x00, 0x9e,
            ],
        );
    }

    #[test]
    fn find_earbuds_right_only_frame() {
        assert_frame(
            false,
            true,
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x10, 0x89, 0x0d, 0x00, 0x00, 0x01, 0x00, 0x9d,
            ],
        );
    }

    #[test]
    fn find_earbuds_left_only_frame() {
        assert_frame(
            true,
            false,
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x10, 0x89, 0x0d, 0x00, 0x01, 0x00, 0x00, 0x9d,
            ],
        );
    }

    #[test]
    fn find_earbuds_all_off_frame() {
        assert_frame(
            false,
            false,
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x10, 0x89, 0x0d, 0x00, 0x00, 0x00, 0x00, 0x9c,
            ],
        );
    }

    #[test]
    fn find_earbuds_ack_frame() {
        let ack = find_earbuds(true, true).ack().bytes(ChecksumKind::Suffix);
        assert_eq!(
            ack.as_slice(),
            &[0x09, 0xff, 0x00, 0x00, 0x01, 0x10, 0x89, 0x0a, 0x00, 0xac]
        );
    }

    #[test]
    fn find_earbuds_checksum_test_vector() {
        let header_and_payload = [
            0x08, 0xee, 0x00, 0x00, 0x00, 0x10, 0x89, 0x0d, 0x00, 0x01, 0x01, 0x00,
        ];
        assert_eq!(checksum(&header_and_payload), 0x9e);
    }
}
