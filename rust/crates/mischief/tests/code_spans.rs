#![cfg(feature = "std")]
use mischief::render::{HyperlinkFormat, ITheme, MischiefIndent, RenderBundle};
use mischief::{IDiagnosis, MischiefError, Report, Snippet, bail, ensure, mischief};

struct NoTheme;
impl ITheme for NoTheme {
    fn default_style(&self) -> Option<&owo_colors::Style> { None }
    fn description_style(&self) -> Option<&owo_colors::Style> { None }
    fn severity_style(&self, _severity: Option<mischief::Severity>) -> Option<&owo_colors::Style> {
        None
    }
    fn help_style(&self) -> &(Option<owo_colors::Style>, Option<owo_colors::Style>) {
        &(None, None)
    }
    fn hyperlink_style(&self) -> &(Option<owo_colors::Style>, HyperlinkFormat) {
        &(None, HyperlinkFormat::Plain)
    }
}

#[derive(Debug, IDiagnosis)]
#[diagnosis(display, error, description = "config error")]
struct ConfigError {
    #[diagnosis(span)]
    span: Snippet,
}

#[derive(Debug, IDiagnosis)]
#[diagnosis(display, error, description = "enum config error")]
enum EnumConfigError {
    #[diagnosis(description = "bad value")]
    BadValue {
        #[diagnosis(span)]
        span: Option<Snippet>,
    },
}

#[test]
fn report_renders_code_span_and_preserves_chain() {
    let src = "[server]\nport = \"abc\"\n";
    let start = src.find("\"abc\"").unwrap();
    let snippet = Snippet::named("config.toml", src).with_primary(start..start + 5, "expected u16");

    let err = MischiefError::builder("failed to parse config")
        .code("E_CONFIG")
        .help("use an integer port")
        .code_span(snippet)
        .build();
    let report = Report::new(err);
    let rendered = format!("{report}");

    assert!(rendered.contains("failed to parse config"));
    assert!(rendered.contains("config.toml:2:8"));
    assert!(rendered.contains("port = \"abc\""));
    assert!(rendered.contains("^^^^^"));
    assert!(rendered.contains("expected u16"));
    assert!(rendered.contains("use an integer port"));

    let plain = format!(
        "{}",
        RenderBundle {
            diagnosis: report.error(),
            theme: NoTheme,
            indent: MischiefIndent::default(),
            width: 80,
        }
    );
    assert!(plain.contains("^^^^^ expected u16"));
    assert!(plain.contains("help: use an integer port"));
}

#[test]
fn macros_and_derive_support_code_spans() {
    let src = "x = 99999";
    let snippet = Snippet::named("app.toml", src).with_primary(4..9, "out of range");

    let report = mischief!("invalid value", span = snippet.clone());
    assert_eq!(report.code_spans().len(), 1);
    let rendered = format!("{report}");
    assert!(rendered.contains("^^^^^"));
    assert!(rendered.contains("out of range"));

    let derived = ConfigError {
        span: snippet.clone(),
    };
    assert_eq!(derived.code_spans().len(), 1);
    let derived_report = derived.into_report();
    assert_eq!(derived_report.code_spans().len(), 1);

    let enum_err = EnumConfigError::BadValue {
        span: Some(snippet.clone()),
    };
    assert_eq!(enum_err.code_spans().len(), 1);
    let enum_report = enum_err.into_report();
    assert_eq!(enum_report.code_spans().len(), 1);

    let bailed = (|| -> mischief::Result<()> { bail!("boom", span = snippet.clone()) })();
    assert_eq!(bailed.unwrap_err().code_spans().len(), 1);

    let ensured = (|| -> mischief::Result<()> {
        ensure!(false, "boom", span = snippet);
        Ok(())
    })();
    assert_eq!(ensured.unwrap_err().code_spans().len(), 1);
}
