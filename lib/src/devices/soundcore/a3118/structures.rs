use std::iter;

use nom::{
    IResult, Parser,
    combinator::map,
    error::{ContextError, ParseError, context},
    number::complete::le_u8,
};
use strum::{EnumIter, EnumString, FromRepr, IntoStaticStr};

use crate::{
    devices::soundcore::common::{self, structures::VolumeAdjustments},
    i18n::fl,
};

/// Bands range from -8.0db to +8.0db in 0.1db steps
pub type EqualizerConfiguration = common::structures::EqualizerConfiguration<1, 9, -80, 80, 1>;

/// Presets are 0 through 3. The device stores the custom volume adjustments separately, and keeps
/// them while a preset is selected.
pub const CUSTOM_EQUALIZER_PRESET_ID: u16 = 0xfe;

common::structures::flag!(BassUp);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Volume(pub u8);

impl Volume {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context("volume", map(le_u8, Self)).parse_complete(input)
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        iter::once(self.0)
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    Hash,
    EnumIter,
    EnumString,
    IntoStaticStr,
    FromRepr,
)]
#[repr(u8)]
#[allow(clippy::enum_variant_names)]
pub enum AutoPowerOffDuration {
    FiveMinutes = 0,
    TenMinutes = 1,
    #[default]
    ThirtyMinutes = 2,
    SixtyMinutes = 3,
}

impl AutoPowerOffDuration {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "auto power off duration",
            map(le_u8, |index| Self::from_repr(index).unwrap_or_default()),
        )
        .parse_complete(input)
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        iter::once(*self as u8)
    }
}

impl openscq30_i18n::Translate for AutoPowerOffDuration {
    fn translate(&self) -> String {
        match self {
            Self::FiveMinutes => fl!("x-minutes", minutes = 5),
            Self::TenMinutes => fl!("x-minutes", minutes = 10),
            Self::ThirtyMinutes => fl!("x-minutes", minutes = 30),
            Self::SixtyMinutes => fl!("x-minutes", minutes = 60),
        }
    }
}

pub fn take_equalizer_configuration<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], EqualizerConfiguration, E> {
    context(
        "equalizer configuration",
        map(
            (le_u8, VolumeAdjustments::take_optional),
            |(preset_id, volume_adjustments)| {
                EqualizerConfiguration::new(preset_id.into(), [volume_adjustments])
            },
        ),
    )
    .parse_complete(input)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PowerOffPending(pub bool);
