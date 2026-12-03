use core::str::FromStr;

use derive_getters::Getters;
use rax::text::StrParser;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::RaxNmeaError;
use crate::common::{FixedVec, SystemId};
use crate::rules::{UNTIL_COMMA_DISCARD, UNTIL_COMMA_OR_STAR_KEEP_RIGHT, UNTIL_STAR_DISCARD};
use crate::utils::{ParseOptionPrimitive, skip_optional_comma};

/// Satellite selection mode reported in the GSA sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum GsaOperationMode {
    /// Satellites were selected manually (`M`).
    #[strum(serialize = "Manual", serialize = "M")]
    Manual,
    /// Satellites are selected automatically (`A`).
    #[strum(serialize = "Automatic", serialize = "A")]
    Automatic,
}

/// Navigation mode reported in the GSA sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum GsaNavigationMode {
    /// No fix is available (`1`).
    #[strum(serialize = "No Fix", serialize = "1")]
    NoFix,
    /// Two-dimensional fix (`2`).
    #[strum(serialize = "Fix 2D", serialize = "2")]
    Fix2D,
    /// Three-dimensional fix (`3`).
    #[strum(serialize = "Fix 3D", serialize = "3")]
    Fix3D,
}

/// GNSS DOP and active satellites.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Getters)]
pub struct Gsa {
    /// Operation mode
    op_mode: Option<GsaOperationMode>,

    /// Navigation Mode
    nav_mode: Option<GsaNavigationMode>,

    /// Satellite IDs
    svid: FixedVec<u8, 12>,

    /// Position dilution of precision
    pdop: Option<f64>,

    /// Horizontal dilution of precision
    hdop: Option<f64>,

    /// Vertical dilution of precision
    vdop: Option<f64>,

    /// System ID
    system_id: Option<SystemId>,
}

impl FromStr for Gsa {
    type Err = RaxNmeaError;
    fn from_str(input: &str) -> Result<Self, RaxNmeaError> {
        let mut parser = StrParser::new(input);
        let op_mode = parser
            .skip(&UNTIL_COMMA_DISCARD)?
            .take(&UNTIL_COMMA_DISCARD)?
            .parse_option()?;

        let nav_mode = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()?;

        let mut svid = FixedVec::new();
        for _ in 0..12 {
            if let Some(id) = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()? {
                svid.push(id);
            }
        }

        let pdop = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()?;

        let hdop = parser.take(&UNTIL_COMMA_DISCARD)?.parse_option()?;

        let vdop = parser
            .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
            .parse_option()?;

        let system_id = if skip_optional_comma(&mut parser) {
            parser.take(&UNTIL_STAR_DISCARD)?.parse_option()?
        } else {
            None
        };

        Ok(Self {
            op_mode,
            nav_mode,
            svid,
            pdop,
            hdop,
            vdop,
            system_id,
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_sentence;

    test_sentence!(
        test_gsa1,
        1,
        Gsa,
        "$GNGSA,A,3,05,07,13,14,15,17,19,23,24,,,,1.0,0.7,0.7,1*38"
    );
    test_sentence!(
        test_gsa2,
        2,
        Gsa,
        "$GPGSA,A,3,05,07,08,10,15,17,18,19,30,,,,1.2,0.9,0.8*3B"
    );
}
