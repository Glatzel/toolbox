#![no_main]

use std::str::FromStr;

use libfuzzer_sys::fuzz_target;
use rax::text::{IFlowRule, IGlobalRule};
use rax_nmea::common::{FixedVec, SmallString, SmallVec};

fn check_flow<R: IFlowRule<true>>(rule: &R, input: &str) {
    if let Ok((_, advanced)) = rule.apply(input) {
        assert!(advanced <= input.len());
        assert!(input.is_char_boundary(advanced));
    }
}

fuzz_target!(|data: &[u8]| {
    let mut fv = FixedVec::<u8, 12>::new();
    for &b in data.iter().take(20) {
        let _ = fv.push(b);
    }
    let expected_fv_len = data.len().min(12);
    assert_eq!(fv.len(), expected_fv_len);
    assert_eq!(fv.as_slice(), &data[..expected_fv_len]);

    let mut sv = SmallVec::<u8, 8>::new();
    for &b in data.iter().take(24) {
        sv.push(b);
    }
    assert_eq!(sv.as_slice(), &data[..data.len().min(24)]);

    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };

    let ss = SmallString::from_str_slice(s);
    assert_eq!(ss.as_str(), s);

    check_flow(&rax_nmea::rules::NmeaCoord, s);
    check_flow(&rax_nmea::rules::NmeaDate, s);
    check_flow(&rax_nmea::rules::NmeaDegree, s);
    check_flow(&rax_nmea::rules::NmeaTime, s);

    let _ = rax_nmea::rules::NmeaGsvLineCount.apply(s);
    let _ = rax_nmea::rules::NmeaIdentifier.apply(s);
    let _ = rax_nmea::rules::NmeaTalker.apply(s);
    let _ = rax_nmea::rules::NmeaTxtLineCount.apply(s);
    let _ = rax_nmea::rules::NmeaValidate.apply(s);
    let _ = rax_nmea::rules::NmeaValidateMultiLine.apply(s);

    let _ = rax_nmea::sentence::Dhv::from_str(s);
    if let Ok(v) = rax_nmea::sentence::Dtm::from_str(s) {
        let _ = v.sub_datum().as_deref();
    }
    if let Ok(v) = rax_nmea::sentence::Gbq::from_str(s) {
        let _ = v.msg_id().as_deref();
    }
    let _ = rax_nmea::sentence::Gbs::from_str(s);
    let _ = rax_nmea::sentence::Gga::from_str(s);
    let _ = rax_nmea::sentence::Gll::from_str(s);
    if let Ok(v) = rax_nmea::sentence::Glq::from_str(s) {
        let _ = v.msg_id().as_deref();
    }
    if let Ok(v) = rax_nmea::sentence::Gnq::from_str(s) {
        let _ = v.msg_id().as_deref();
    }
    if let Ok(v) = rax_nmea::sentence::Gns::from_str(s) {
        let _ = v.pos_mode().as_slice();
    }
    if let Ok(v) = rax_nmea::sentence::Gpq::from_str(s) {
        let _ = v.msg_id().as_deref();
    }
    if let Ok(v) = rax_nmea::sentence::Grs::from_str(s) {
        assert!(v.residual().len() <= 12);
    }
    if let Ok(v) = rax_nmea::sentence::Gsa::from_str(s) {
        assert!(v.svid().len() <= 12);
    }
    let _ = rax_nmea::sentence::Gst::from_str(s);
    let _ = rax_nmea::sentence::Gsv::from_str(s);
    let _ = rax_nmea::sentence::Rmc::from_str(s);
    let _ = rax_nmea::sentence::Ths::from_str(s);
    let _ = rax_nmea::sentence::Txt::from_str(s);
    let _ = rax_nmea::sentence::Vlw::from_str(s);
    let _ = rax_nmea::sentence::Vtg::from_str(s);
    let _ = rax_nmea::sentence::Zda::from_str(s);
});
