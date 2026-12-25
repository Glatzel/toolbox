use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
pub enum ReceiveMsg {
    #[serde(rename = "resize")]
    Resize {
        cols: u16,
        rows: u16,
        #[serde(rename = "pixelWidth")]
        pixel_width: u16,
        #[serde(rename = "pixelHeight")]
        pixel_height: u16,
    },
    #[serde(rename = "input")]
    Input { data: String },
    #[serde(rename = "ack")]
    Ack { bytes: usize },
    #[serde(rename = "ping")]
    Ping,
}

impl ReceiveMsg {
    pub fn parse(msg: &str) -> mischief::Result<Self> {
        mischief_serde::json::from_str("ws-message.json", msg.to_string())
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub enum SendMsg {
    #[serde(rename = "session")]
    Session {
        id: String,
        name: String,
        ephemeral: bool,
        status: &'static str,
        #[serde(rename = "exitCode")]
        exit_code: Option<u32>,
        cols: u16,
        rows: u16,
    },
    #[serde(rename = "exit")]
    Exit { code: Option<u32> },
    #[serde(rename = "error")]
    Error { message: String },
    #[serde(rename = "pong")]
    Pong,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_resize() {
        let msg = r#"{"kind":"resize","cols":120,"rows":40,"pixelWidth":100,"pixelHeight":50}"#;
        let parsed = ReceiveMsg::parse(msg).unwrap();
        assert!(matches!(
            parsed,
            ReceiveMsg::Resize {
                cols: 120,
                rows: 40,
                pixel_width: 100,
                pixel_height: 50,
            }
        ));
    }

    #[test]
    fn parse_resize_zero_dimensions() {
        let msg = r#"{"kind":"resize","cols":0,"rows":0,"pixelWidth":0,"pixelHeight":0}"#;
        let parsed = ReceiveMsg::parse(msg).unwrap();
        assert!(matches!(
            parsed,
            ReceiveMsg::Resize {
                cols: 0,
                rows: 0,
                pixel_width: 0,
                pixel_height: 0
            }
        ));
    }

    #[test]
    fn parse_resize_missing_cols() {
        let msg = r#"{"kind":"resize","rows":40}"#;
        assert!(ReceiveMsg::parse(msg).is_err());
    }

    #[test]
    fn parse_plain_text_as_input() {
        let msg = r#"{"kind":"input","data":"hello"}"#;
        let parsed = ReceiveMsg::parse(msg).unwrap();
        let ReceiveMsg::Input { data } = parsed else {
            panic!("expected Input")
        };
        assert_eq!(data, "hello");
    }

    #[test]
    fn parse_ack_and_ping() {
        assert!(matches!(
            ReceiveMsg::parse(r#"{"kind":"ack","bytes":1024}"#).unwrap(),
            ReceiveMsg::Ack { bytes: 1024 }
        ));
        assert!(matches!(
            ReceiveMsg::parse(r#"{"kind":"ping"}"#).unwrap(),
            ReceiveMsg::Ping
        ));
    }

    #[test]
    fn parse_unknown_kind_errors() {
        assert!(ReceiveMsg::parse(r#"{"kind":"unknown"}"#).is_err());
        assert!(ReceiveMsg::parse(r#"{"cols":80,"rows":24}"#).is_err());
        assert!(ReceiveMsg::parse(r#"{"kind":null,"cols":80,"rows":24}"#).is_err());
    }

    #[test]
    fn parse_malformed_json_attaches_code_span() {
        use mischief::IDiagnosis as _;

        let err = ReceiveMsg::parse(r#"{"kind":"resize", bad}"#).unwrap_err();
        assert!(!err.code_spans().is_empty());
        assert!(err.downcast_ref::<serde_json::Error>().is_some());
    }
}
