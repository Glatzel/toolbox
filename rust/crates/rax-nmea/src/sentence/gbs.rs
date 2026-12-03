use core::str::FromStr;

use derive_getters::Getters;
use jiff::civil::Time;
use rax::text::StrParser;
use rax::text::rules::ByteCount;

use crate::RaxNmeaError;
use crate::common::SystemId;
use crate::rules::{
    NmeaTime, UNTIL_COMMA_DISCARD, UNTIL_COMMA_KEEP_RIGHT, UNTIL_COMMA_OR_STAR_KEEP_RIGHT,
    UNTIL_STAR_DISCARD,
};
use crate::utils::{ParseOptionPrimitive, skip_optional_comma};

#[inline]
fn skip_unit_m_and_comma(parser: &mut StrParser<'_>) {
    let rest = parser.rest_str();
    if rest.starts_with(",M,") {
        let _ = parser.skip(&ByteCount::<3, true>);
    } else if rest.starts_with(",M") {
        let _ = parser.skip(&ByteCount::<2, true>);
        skip_optional_comma(parser);
    } else if rest.starts_with(',') {
        let _ = parser.skip(&ByteCount::<1, true>);
    }
}

/// GNSS satellite fault detection
///
/// # References
///
/// * <https://gpsd.gitlab.io/gpsd/NMEA.html#_gbs_gps_satellite_fault_detection>
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Getters)]
pub struct Gbs {
    /// UTC time to which this RAIM sentence belongs. See section UTC
    /// representation in the integration manual for details.
    time: Option<Time>,

    /// Expected 1-sigma error in latitude (meters)
    err_lat: Option<f64>,

    /// Expected 1-sigma error in longitude (meters)
    err_lon: Option<f64>,

    /// Expected 1-sigma error in altitude (meters)
    err_alt: Option<f64>,

    /// Satellite ID of most likely failed satellite.
    svid: Option<u16>,

    /// Probability of missed detection.
    prob: Option<f64>,

    /// Estimated bias of most likely failed satellite (a priori residual)
    bias: Option<f64>,

    /// Standard deviation of bias estimate
    std_dev: Option<f64>,

    /// System ID
    system_id: Option<SystemId>,

    /// Signal ID
    signal_id: Option<u16>,
}

impl FromStr for Gbs {
    type Err = RaxNmeaError;
    fn from_str(input: &str) -> Result<Self, RaxNmeaError> {
        let mut parser = StrParser::new(input);
        let time = parser.skip(&UNTIL_COMMA_DISCARD)?.take(&NmeaTime)?;
        let err_lat = parser.take(&UNTIL_COMMA_KEEP_RIGHT)?.parse_option()?;
        skip_unit_m_and_comma(&mut parser);

        let err_lon = parser.take(&UNTIL_COMMA_KEEP_RIGHT)?.parse_option()?;
        skip_unit_m_and_comma(&mut parser);

        let err_alt = parser.take(&UNTIL_COMMA_KEEP_RIGHT)?.parse_option()?;
        skip_unit_m_and_comma(&mut parser);

        let (svid, prob, bias, std_dev, system_id, signal_id) =
            if parser.rest_str().starts_with('*') {
                (None, None, None, None, None, None)
            } else {
                let svid = parser
                    .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
                    .parse_option()?;
                let prob = if skip_optional_comma(&mut parser) {
                    parser
                        .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
                        .parse_option()?
                } else {
                    None
                };
                let bias = if skip_optional_comma(&mut parser) {
                    parser
                        .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
                        .parse_option()?
                } else {
                    None
                };
                let std_dev = if skip_optional_comma(&mut parser) {
                    parser
                        .take(&UNTIL_COMMA_OR_STAR_KEEP_RIGHT)?
                        .parse_option()?
                } else {
                    None
                };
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
                (svid, prob, bias, std_dev, system_id, signal_id)
            };

        Ok(Self {
            time,
            err_lat,
            err_lon,
            err_alt,
            svid,
            prob,
            bias,
            std_dev,
            system_id,
            signal_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sentence;

    test_sentence!(
        test_gbs1,
        1,
        Gbs,
        "$GPGBS,125027,23.43,M,13.91,M,34.01,M*07"
    );
    test_sentence!(
        test_gbs2,
        2,
        Gbs,
        "$GPGBS,235458.00,1.4,1.3,3.1,03,,-21.4,3.8,1,0*5B"
    );
}
