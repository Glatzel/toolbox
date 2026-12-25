use std::fs;

use gloss::{Snippet, SourceText};
use mischief::{IDiagnosis, IntoSpannedWith, bail};
use mischief_serde::json::{self, JsonMischiefExt, JsonPlugin};
use mischief_serde::toml::{self, SpannedExt, TomlMischiefExt, TomlPlugin};
use mischief_serde::toml_edit::{self, TomlEditMischiefExt, TomlEditPlugin};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct ServerConfig {
    host: String,
    port: u16,
}

#[derive(Debug, Deserialize)]
struct PortRange {
    min: ::toml::Spanned<u16>,
    max: ::toml::Spanned<u16>,
}

#[test]
fn toml_plugin_attaches_clean_snippet_and_preserves_downcast() {
    let raw = "host = \"localhost\"\nport = \"abc\"\n";
    let err = toml::from_str::<ServerConfig>("config.toml", raw).unwrap_err();

    assert!(err.downcast_ref::<::toml::de::Error>().is_some());
    assert_eq!(err.code_spans().len(), 1);

    let rendered = format!("{err}");
    assert!(rendered.contains("config.toml:2:8"));
    assert!(rendered.contains("port = \"abc\""));
    // Ensure we did not embed toml's own ASCII snippet inside the description.
    assert_eq!(rendered.matches("port = \"abc\"").count(), 1);

    let via_generic: mischief::Result<ServerConfig> =
        ::toml::from_str(raw).into_spanned_with::<TomlPlugin>("config.toml", raw);
    assert!(via_generic.is_err());

    let via_ext: mischief::Result<ServerConfig> =
        ::toml::from_str(raw).into_toml_mischief("config.toml", raw);
    assert!(via_ext.is_err());
}

#[test]
fn toml_spanned_supports_multi_annotation_semantic_validation() {
    let raw = "min = 9000\nmax = 8000\n";
    let source = SourceText::from(raw);
    let cfg: PortRange = toml::from_str_anonymous(source.clone()).unwrap();

    let err = (|| -> mischief::Result<()> {
        if cfg.min.get_ref() > cfg.max.get_ref() {
            bail!(
                "invalid port range",
                span = Snippet::named("ports.toml", source.clone())
                    .with_annotation(cfg.min.primary_annotation("minimum exceeds maximum"))
                    .with_annotation(cfg.max.secondary_annotation("maximum defined here")),
                help = "set `min <= max`",
            );
        }
        Ok(())
    })()
    .unwrap_err();

    let rendered = format!("{err}");
    assert!(rendered.contains("ports.toml:1:7"));
    assert!(rendered.contains("minimum exceeds maximum"));
    assert!(rendered.contains("maximum defined here"));
    assert!(rendered.contains("help: set `min <= max`"));
}

#[test]
fn toml_edit_plugin_attaches_snippet() {
    let raw = "invalid = [1, 2\n";
    let err = toml_edit::parse_document("edit.toml", raw).unwrap_err();
    assert!(err.downcast_ref::<::toml_edit::TomlError>().is_some());
    assert_eq!(err.code_spans().len(), 1);

    let rendered = format!("{err}");
    assert!(rendered.contains("edit.toml:1:16"));

    let via_generic = raw
        .parse::<::toml_edit::DocumentMut>()
        .into_spanned_with::<TomlEditPlugin>("edit.toml", raw);
    assert!(via_generic.is_err());

    let via_ext = raw
        .parse::<::toml_edit::DocumentMut>()
        .into_toml_edit_mischief("edit.toml", raw);
    assert!(via_ext.is_err());
}

#[test]
fn json_plugin_handles_data_syntax_and_eof_errors() {
    // Data error on string value
    let raw_data = "{\n  \"host\": \"localhost\",\n  \"port\": \"abc\"\n}\n";
    let err = json::from_str::<ServerConfig>("config.json", raw_data).unwrap_err();
    assert!(err.downcast_ref::<::serde_json::Error>().is_some());
    assert_eq!(err.code_spans().len(), 1);
    let rendered = format!("{err}");
    assert!(rendered.contains("config.json:3:11"));
    assert!(rendered.contains("^^^^^"));
    assert!(!err.error().description().contains("at line 3 column"));

    // EOF error
    let raw_eof = "{\"host\": \"localhost\", \"port\": ";
    let eof_err = json::from_str_anonymous::<ServerConfig>(raw_eof).unwrap_err();
    assert_eq!(eof_err.code_spans().len(), 1);
    assert!(format!("{eof_err}").contains("^"));

    // Generic ISpanPlugin + ext
    let via_generic: mischief::Result<ServerConfig> =
        ::serde_json::from_str(raw_data).into_spanned_with::<JsonPlugin>("config.json", raw_data);
    assert!(via_generic.is_err());

    let via_ext: mischief::Result<ServerConfig> =
        ::serde_json::from_str(raw_data).into_json_mischief("config.json", raw_data);
    assert!(via_ext.is_err());
}

#[test]
fn from_path_helpers_read_and_attach_origin() {
    let dir = tempfile::tempdir().unwrap();
    let toml_path = dir.path().join("bad.toml");
    fs::write(&toml_path, "host = \"ok\"\nport = \"nope\"\n").unwrap();
    let toml_err = toml::from_path::<ServerConfig>(&toml_path).unwrap_err();
    assert!(format!("{toml_err}").contains("bad.toml:2:8"));

    let json_path = dir.path().join("bad.json");
    fs::write(&json_path, "{\"host\": \"ok\", \"port\": \"nope\"}").unwrap();
    let json_err = json::from_path::<ServerConfig>(&json_path).unwrap_err();
    assert!(format!("{json_err}").contains("bad.json:1:24"));

    let missing_err = toml::from_path::<ServerConfig>(dir.path().join("missing.toml")).unwrap_err();
    assert!(format!("{missing_err}").contains("failed to read TOML file"));
}
