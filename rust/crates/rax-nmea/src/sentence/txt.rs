extern crate alloc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::str::FromStr;

use derive_getters::Getters;
use rax::text::StrParser;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::RaxNmeaError;
use crate::rules::{UNTIL_COMMA_DISCARD, UNTIL_NEW_LINE_DISCARD, UNTIL_STAR_DISCARD};
use crate::utils::{FastParse, count_lines_fast};

/// Type of message carried in a TXT sentence.
///
/// The numeric values follow the NMEA 0183 definition of the message type
/// field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TxtType {
    /// Error message (value `00`).
    #[strum(serialize = "Error", serialize = "00")]
    Error = 0,
    /// Warning message (value `01`).
    #[strum(serialize = "Warn", serialize = "01")]
    Warn = 1,
    /// Informational message (value `02`).
    #[strum(serialize = "Info", serialize = "02")]
    Info = 2,
    /// User-defined message (value `07`).
    #[strum(serialize = "User", serialize = "07")]
    User = 7,
}

/// Text transmission.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Getters)]
pub struct Txt {
    /// Text information
    message: Vec<(TxtType, String)>,
}

impl FromStr for Txt {
    type Err = RaxNmeaError;
    fn from_str(input: &str) -> Result<Self, RaxNmeaError> {
        let mut parser = StrParser::new(input);

        let line_count = count_lines_fast(parser.full_str());
        let mut infos = Vec::with_capacity(line_count);
        for i in 0..line_count {
            let txt_str = parser
                .skip(&UNTIL_COMMA_DISCARD)?
                .skip(&UNTIL_COMMA_DISCARD)?
                .skip(&UNTIL_COMMA_DISCARD)?
                .take(&UNTIL_COMMA_DISCARD)?;
            let txt_type = TxtType::fast_parse(txt_str)?;

            let info = parser.take(&UNTIL_STAR_DISCARD)?.to_string();

            infos.push((txt_type, info));
            if i + 1 < line_count {
                let _ = parser.skip(&UNTIL_NEW_LINE_DISCARD);
            }
        }

        Ok(Self { message: infos })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_sentence;

    test_sentence!(
        test_txt,
        1,
        Txt,
        "$GPTXT,03,01,02,MA=CASIC*25\r\n$GPTXT,03,02,02,IC=ATGB03+ATGR201*70\r\n$GPTXT,03,03,02,SW=URANUS2,V2.2.1.0*1D"
    );
}
