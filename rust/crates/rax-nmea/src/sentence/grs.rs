use core::str::FromStr;

use derive_getters::Getters;
use jiff::civil::Time;
use rax::text::StrParser;

use crate::RaxNmeaError;
use crate::common::{FixedVec, SystemId};
use crate::rules::{
    NmeaTime, UNTIL_COMMA_DISCARD, UNTIL_COMMA_OR_STAR_KEEP_RIGHT, UNTIL_STAR_DISCARD,
};
use crate::utils::{ParseOptionPrimitive, skip_optional_comma};

/// Source of the GNSS range residuals reported in the GRS sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GrsResidualMode {
    /// Residuals were used to compute the position in the associated GGA
    /// sentence (value `0`).
    #[strum(serialize = "Used in GGA", serialize = "0")]
    UsedInGga,

    /// Residuals were calculated after the GGA position was fixed (value `1`).
    #[strum(serialize = "Calculated after GGA", serialize = "1")]
    CalculatedAfterGga,
}

/// GNSS range residuals
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Getters)]
pub struct Grs {
    /// UTC time of the position fix
    time: Option<Time>,

    /// GRS residual mode
    mode: Option<GrsResidualMode>,

    /// Satellite residuals
    residual: FixedVec<f64, 12>,

    /// System ID
    system_id: Option<SystemId>,

    /// Signal ID
    signal_id: Option<u16>,
}
impl FromStr for Grs {
    type Err = RaxNmeaError;
    fn from_str(input: &str) -> Result<Self, RaxNmeaError> {
        let mut parser = StrParser::new(input);
        let time = parser.skip(&UNTIL_COMMA_DISCARD)?.take(&NmeaTime)?;

        let mode = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()?;

        let mut residual = FixedVec::new();
        for _ in 0..11 {
            if let Some(r) = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()? {
                residual.push(r);
            }
        }
        if let Some(r) = parser
            .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
            .parse_option()?
        {
            residual.push(r);
        }

        let system_id = if skip_optional_comma(&mut parser) {
            parser
                .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
                .parse_option()?
        } else {
            None
        };
        let signal_id = if skip_optional_comma(&mut parser) {
            parser.take(&UNTIL_STAR_DISCARD)?.parse_option()?
        } else {
            None
        };
        Ok(Self {
            time,
            mode,
            residual,
            system_id,
            signal_id,
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_sentence;

    test_sentence!(
        test_grs1,
        1,
        Grs,
        "$GPGRS,220320.0,0,-0.8,-0.2,-0.1,-0.2,0.8,0.6,,,,,,,*55"
    );
    test_sentence!(test_grs2, 2, Grs, "$GNGRS,181604.00,1,,,,,,,,,,,,*5A");
}
