#![no_main]

use libfuzzer_sys::fuzz_target;
use rax::text::filters::{
    AsciiCharSetFilter, CHAR_SET_ASCII_LETTERS, CHAR_SET_ASCII_LETTERS_DIGITS, CHAR_SET_DIGITS,
    CharSetFilter,
};
use rax::text::rules::{
    ByteCount, Char, CharCount, NInCharSet, OneOfCharSet, UntilChar, UntilMode, UntilNInCharSet,
    UntilNotInCharSet, UntilOneInCharSet, UntilStr,
};
use rax::text::{IFlowRule, StrParser};

const MODES: [UntilMode; 3] = [
    UntilMode::Discard,
    UntilMode::KeepInOutput,
    UntilMode::KeepInRest,
];
const COMMA_STAR: AsciiCharSetFilter<2> = AsciiCharSetFilter::new([',', '*']);
const UTF8_SET: CharSetFilter<4> = CharSetFilter::new(['你', '好', 'a', '1']);

fn check_flow<const IS_ASCII: bool, R: IFlowRule<IS_ASCII>>(rule: &R, input: &str) {
    if let Ok((_, advanced)) = rule.apply(input) {
        assert!(advanced <= input.len());
        assert!(input.is_char_boundary(advanced));
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };

    check_flow(&ByteCount::<0, true>, s);
    check_flow(&ByteCount::<1, true>, s);
    check_flow(&ByteCount::<2, true>, s);
    check_flow(&ByteCount::<4, true>, s);
    check_flow(&ByteCount::<0, false>, s);
    check_flow(&ByteCount::<1, false>, s);
    check_flow(&ByteCount::<2, false>, s);
    check_flow(&ByteCount::<4, false>, s);

    check_flow(&Char::<'a', true>, s);
    check_flow(&Char::<'\n', true>, s);
    check_flow(&Char::<'你', true>, s);
    check_flow(&Char::<'a', false>, s);
    check_flow(&Char::<'\n', false>, s);
    check_flow(&Char::<'你', false>, s);

    check_flow(&CharCount::<0, true>, s);
    check_flow(&CharCount::<1, true>, s);
    check_flow(&CharCount::<2, true>, s);
    check_flow(&CharCount::<4, true>, s);
    check_flow(&CharCount::<0, false>, s);
    check_flow(&CharCount::<1, false>, s);
    check_flow(&CharCount::<2, false>, s);
    check_flow(&CharCount::<4, false>, s);

    check_flow(&NInCharSet::<0, true, _, _>(&CHAR_SET_DIGITS), s);
    check_flow(&NInCharSet::<1, true, _, _>(&CHAR_SET_DIGITS), s);
    check_flow(
        &NInCharSet::<2, true, _, _>(&CHAR_SET_ASCII_LETTERS_DIGITS),
        s,
    );
    check_flow(
        &NInCharSet::<4, true, _, _>(&CHAR_SET_ASCII_LETTERS_DIGITS),
        s,
    );
    check_flow(&NInCharSet::<0, false, _, _>(&UTF8_SET), s);
    check_flow(&NInCharSet::<1, false, _, _>(&UTF8_SET), s);
    check_flow(&NInCharSet::<2, false, _, _>(&UTF8_SET), s);
    check_flow(&NInCharSet::<4, false, _, _>(&UTF8_SET), s);

    check_flow(&OneOfCharSet::<true, _, _>(&CHAR_SET_DIGITS), s);
    check_flow(&OneOfCharSet::<true, _, _>(&CHAR_SET_ASCII_LETTERS), s);
    check_flow(&OneOfCharSet::<false, _, _>(&UTF8_SET), s);

    for mode in MODES {
        check_flow(&UntilChar::<',', true> { mode }, s);
        check_flow(&UntilChar::<'\n', true> { mode }, s);
        check_flow(&UntilChar::<'你', true> { mode }, s);
        check_flow(&UntilChar::<',', false> { mode }, s);
        check_flow(&UntilChar::<'\n', false> { mode }, s);
        check_flow(&UntilChar::<'你', false> { mode }, s);

        check_flow(
            &UntilNInCharSet::<0, true, _, _> {
                filter: &CHAR_SET_DIGITS,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNInCharSet::<1, true, _, _> {
                filter: &CHAR_SET_DIGITS,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNInCharSet::<2, true, _, _> {
                filter: &CHAR_SET_DIGITS,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNInCharSet::<0, false, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNInCharSet::<1, false, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNInCharSet::<2, false, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );

        check_flow(
            &UntilNotInCharSet::<true, _, _> {
                filter: &CHAR_SET_DIGITS,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNotInCharSet::<true, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );
        check_flow(
            &UntilNotInCharSet::<false, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );

        check_flow(
            &UntilOneInCharSet::<true, _, _> {
                filter: &COMMA_STAR,
                mode,
            },
            s,
        );
        check_flow(
            &UntilOneInCharSet::<true, _, _> {
                filter: &CHAR_SET_DIGITS,
                mode,
            },
            s,
        );
        check_flow(
            &UntilOneInCharSet::<false, _, _> {
                filter: &UTF8_SET,
                mode,
            },
            s,
        );

        for pattern in ["", ",", ",*", "你好"] {
            check_flow(&UntilStr::<true> { pattern, mode }, s);
            check_flow(&UntilStr::<false> { pattern, mode }, s);
        }
    }

    let mut parser = StrParser::new(s);
    assert_eq!(parser.full_str(), s);
    let comma = UntilChar::<',', true> {
        mode: UntilMode::Discard,
    };
    let digits = UntilNotInCharSet::<true, _, _> {
        filter: &CHAR_SET_DIGITS,
        mode: UntilMode::KeepInRest,
    };
    match parser.skip(&comma) {
        Ok(p) => {
            assert!(p.rest_str().len() <= s.len());
            if let Err(err) = p.take(&digits) {
                let _ = (
                    err.verb(),
                    err.rule(),
                    err.input(),
                    err.rule_error().reason(),
                );
            }
        }
        Err(err) => {
            let _ = (
                err.verb(),
                err.rule(),
                err.input(),
                err.rule_error().reason(),
            );
        }
    }
    parser.reset();
    assert_eq!(parser.rest_str(), s);
    parser.set_str(s);
    assert_eq!(parser.rest_str(), s);
});
