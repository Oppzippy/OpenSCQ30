use std::fmt::Display;

use nom::{
    IResult, Parser,
    combinator::{map, map_opt, verify},
    error::{ContextError, ParseError, context},
    multi::{count, length_count},
    number::complete::le_u8,
};
use strum::VariantArray;

use crate::{
    devices::soundcore::common::{
        self,
        macros::sound_mode_enum,
        modules::equalizer::EqualizerPreset,
        packet::parsing::{take_bool, take_str},
        structures::{EqualizerConfiguration, VolumeAdjustments},
    },
    i18n::fl,
};

common::structures::flag!(BassUp);
common::structures::flag!(Auracast);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Volume(pub u8);

impl Volume {
    pub const MAX: u8 = 31;
}

/// The official app only uses brightness 0 and 100
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ButtonLight(pub bool);

impl ButtonLight {
    pub fn brightness(self) -> u8 {
        if self.0 { 100 } else { 0 }
    }
}

/// Set when play/pause is pressed, and cleared once the command is sent
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlayPausePending(pub bool);

/// Either xx.xx (seen: 03.12) or x.x.x (seen: 9.4.3) depending on the firmware. 5 bytes in both cases.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct A3134FirmwareVersion(String);

impl Default for A3134FirmwareVersion {
    fn default() -> Self {
        Self("00.00".into())
    }
}

impl A3134FirmwareVersion {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "firmware version",
            map_opt(take_str(5usize), |text| {
                let is_valid = matches!(
                    text.as_bytes(),
                    [b'0'..=b'9', b'0'..=b'9', b'.', b'0'..=b'9', b'0'..=b'9']
                        | [b'0'..=b'9', b'.', b'0'..=b'9', b'.', b'0'..=b'9']
                );
                is_valid.then(|| Self(text.to_owned()))
            }),
        )
        .parse_complete(input)
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        self.0.bytes()
    }
}

impl Display for A3134FirmwareVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub type A3134EqualizerConfiguration = EqualizerConfiguration<1, 9, -60, 60, 1>;
pub type A3134EqualizerPreset = EqualizerPreset<9, -60, 60, 1>;

pub const CUSTOM_EQUALIZER_PRESET_ID: u8 = 0xfe;

const GAIN_OFFSET: i16 = 120;
/// The official app raises the first band of presets, but not of custom profiles, while BassUp is on.
const BASS_UP_PRESET_GAIN: i16 = 50;

/// Frequency step and an unknown byte for each band. These differ between speakers, and the official app
/// sends back what the speaker reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqualizerBandTuning([[u8; 2]; 9]);

impl Default for EqualizerBandTuning {
    fn default() -> Self {
        Self([7, 7, 7, 7, 7, 7, 7, 6, 1].map(|frequency_step| [frequency_step, 10]))
    }
}

impl EqualizerBandTuning {
    /// Same steps as the Motion X600, see a3130.toml in soundcore-device-faker. Checked against the
    /// official app for steps 7, 7, 7, 7, 7, 7, 7, 6, 1 and for all 0.
    const BAND_HZ: [&[u16]; 9] = [
        &[48, 51, 55, 59, 63, 68, 72, 80, 83, 89],
        &[95, 102, 109, 117, 125, 134, 144, 150, 165, 177],
        &[190, 203, 218, 233, 250, 268, 287, 300, 330, 353],
        &[379, 406, 435, 467, 500, 536, 574, 600, 659, 706],
        &[759, 813, 871, 933, 1000, 1070, 1100, 1200, 1300, 1400],
        &[1500, 1600, 1750, 1860, 2000, 2150, 2300, 2500, 2600, 2800],
        &[3000, 3200, 3500, 3700, 4000, 4300, 4600, 5000, 5300, 5600],
        &[6000, 6500, 7000, 7500, 8000, 8500, 9000, 9800, 10500, 11300],
        &[12100, 13000, 14000, 15000, 16000, 17100, 18300, 20000],
    ];

    pub fn band_hz(&self) -> [u16; 9] {
        std::array::from_fn(|band| {
            let steps = Self::BAND_HZ[band];
            let step = usize::from(self.0[band][0]);
            steps.get(step).copied().unwrap_or(steps[0])
        })
    }
}

/// Curves as the official app sends them while BassUp is off.
pub fn equalizer_presets() -> [A3134EqualizerPreset; 4] {
    [
        EqualizerPreset {
            id: 0,
            name: "SoundcoreSignature",
            localized_name: || fl!("soundcore-signature"),
            volume_adjustments: VolumeAdjustments::new([10, 0, 10, 0, 10, -10, 0, 15, 15]),
        },
        EqualizerPreset {
            id: 1,
            name: "Voice",
            localized_name: || fl!("voice"),
            volume_adjustments: VolumeAdjustments::new([-20, 0, 20, 10, 20, 20, 20, 0, 0]),
        },
        EqualizerPreset {
            id: 2,
            name: "TrebleBooster",
            localized_name: || fl!("treble-booster"),
            volume_adjustments: VolumeAdjustments::new([-10, -10, 10, 0, 20, 0, 10, 20, 40]),
        },
        EqualizerPreset {
            id: 3,
            name: "Balanced",
            localized_name: || fl!("balanced"),
            volume_adjustments: VolumeAdjustments::new([-10, -10, 0, -10, 0, -10, 0, 10, -10]),
        },
    ]
}

/// The state update packet carries the custom profile even while a preset is active.
pub fn effective_equalizer_configuration(
    equalizer_configuration: A3134EqualizerConfiguration,
) -> A3134EqualizerConfiguration {
    equalizer_presets()
        .into_iter()
        .find(|preset| preset.id == equalizer_configuration.preset_id())
        .map_or(equalizer_configuration, |preset| {
            EqualizerConfiguration::new_all_bands_present(preset.id, [preset.volume_adjustments])
        })
}

pub fn with_bass_up_gain(
    equalizer_configuration: &A3134EqualizerConfiguration,
    bass_up: BassUp,
) -> A3134EqualizerConfiguration {
    let preset_id = equalizer_configuration.preset_id();
    match equalizer_configuration.volume_adjustments_channel_1() {
        Some(volume_adjustments)
            if bass_up.0 && preset_id != u16::from(CUSTOM_EQUALIZER_PRESET_ID) =>
        {
            let mut gains = *volume_adjustments.adjustments();
            gains[0] += BASS_UP_PRESET_GAIN;
            EqualizerConfiguration::new_all_bands_present(
                preset_id,
                [VolumeAdjustments::new(gains)],
            )
        }
        _ => *equalizer_configuration,
    }
}

pub fn take_equalizer_configuration<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], (A3134EqualizerConfiguration, EqualizerBandTuning), E> {
    context(
        "equalizer configuration",
        map(
            (le_u8, count((le_u8, le_u8, le_u8), 9)),
            |(preset_id, bands)| {
                let gains = std::array::from_fn(|band| i16::from(bands[band].0) - GAIN_OFFSET);
                let tuning = std::array::from_fn(|band| [bands[band].1, bands[band].2]);
                (
                    EqualizerConfiguration::new_all_bands_present(
                        preset_id.into(),
                        [VolumeAdjustments::new(gains)],
                    ),
                    EqualizerBandTuning(tuning),
                )
            },
        ),
    )
    .parse_complete(input)
}

pub fn equalizer_band_bytes(
    equalizer_configuration: &A3134EqualizerConfiguration,
    tuning: EqualizerBandTuning,
) -> impl Iterator<Item = u8> {
    let gains = *equalizer_configuration
        .volume_adjustments_channel_1()
        .copied()
        .unwrap_or_default()
        .adjustments();
    gains
        .into_iter()
        .zip(tuning.0)
        .flat_map(|(gain, [frequency_step, unknown])| {
            [
                u8::try_from(gain + GAIN_OFFSET).expect("gain is clamped to -60..=60"),
                frequency_step,
                unknown,
            ]
        })
}

sound_mode_enum!(
    pub enum LightsEffect {
        Rainbow = 0,
        Flash = 1,
        Flame = 2,
        Lightning = 3,
        Energy = 4,
        Scan = 5,
        Cyclone = 6,
        Bounce = 7,
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LightsBrightness(u8);

impl Default for LightsBrightness {
    fn default() -> Self {
        Self(Self::MAX)
    }
}

impl LightsBrightness {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 100;

    pub fn new(brightness: u8) -> Self {
        Self(brightness.clamp(Self::MIN, Self::MAX))
    }

    pub fn inner(self) -> u8 {
        self.0
    }

    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        map(le_u8, Self::new).parse_complete(input)
    }
}

type Rgb = [u8; 3];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lights {
    pub effect: LightsEffect,
    pub brightness: LightsBrightness,
    pub is_enabled: bool,
    effect_colors: [Vec<Rgb>; LightsEffect::VARIANTS.len()],
}

impl Lights {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "lights",
            map(
                (
                    LightsEffect::take,
                    LightsBrightness::take,
                    take_bool,
                    take_effect_colors,
                ),
                |(effect, brightness, is_enabled, effect_colors)| Self {
                    effect,
                    brightness,
                    is_enabled,
                    effect_colors,
                },
            ),
        )
        .parse_complete(input)
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        [
            self.effect.byte(),
            self.brightness.inner(),
            self.is_enabled.into(),
        ]
        .into_iter()
        .chain(
            LightsEffect::VARIANTS
                .iter()
                .flat_map(|effect| self.effect_body(*effect)),
        )
    }

    /// Colors of the selected effect
    pub fn colors(&self) -> &[Rgb] {
        &self.effect_colors[usize::from(self.effect.byte())]
    }

    pub fn colors_mut(&mut self) -> &mut [Rgb] {
        &mut self.effect_colors[usize::from(self.effect.byte())]
    }

    pub fn copy_effect_colors_from(&mut self, other: &Self) {
        self.effect_colors.clone_from(&other.effect_colors);
    }

    /// The speaker keeps colors per effect, and selecting an effect sends them along.
    pub fn effect_body(&self, effect: LightsEffect) -> Vec<u8> {
        let colors = &self.effect_colors[usize::from(effect.byte())];
        [
            effect.byte(),
            u8::try_from(colors.len()).expect("color count is parsed from a u8"),
        ]
        .into_iter()
        .chain(colors.iter().flatten().copied())
        .collect()
    }
}

fn take_effect_colors<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    mut input: &'a [u8],
) -> IResult<&'a [u8], [Vec<Rgb>; LightsEffect::VARIANTS.len()], E> {
    let mut effect_colors: [Vec<Rgb>; LightsEffect::VARIANTS.len()] = Default::default();
    for (effect, colors) in LightsEffect::VARIANTS.iter().zip(&mut effect_colors) {
        let (remaining, (_id, parsed)) = context(
            "lights effect colors",
            (
                verify(le_u8, |id| *id == effect.byte()),
                length_count(le_u8, map((le_u8, le_u8, le_u8), |(r, g, b)| [r, g, b])),
            ),
        )
        .parse_complete(input)?;
        *colors = parsed;
        input = remaining;
    }
    Ok((input, effect_colors))
}
