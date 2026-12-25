use axum::http::StatusCode;
use axum::response::IntoResponse;
use mischief::IDiagnosis;

#[derive(Debug, IDiagnosis)]
#[diagnosis(display, error)]
pub enum ShookServerError {
    #[diagnosis(transparent(foreign))]
    Microsandbox(#[diagnosis(from)] microsandbox::MicrosandboxError),
    #[diagnosis(description = "{message}")]
    SerdeJson {
        message: String,
        #[diagnosis(span)]
        spans: Vec<mischief::Snippet>,
    },
    #[diagnosis(transparent(foreign))]
    Validator(#[diagnosis(from)] validator::ValidationErrors),

    #[diagnosis(description = "Missing header: {0}")]
    MissingHeader(String),
    #[diagnosis(description = "Request signatures didn't match!")]
    RequestSignaturesMismatch,
    #[diagnosis(description = "{0}")]
    Parse(String),
}

impl ShookServerError {
    pub fn from_json_report(report: mischief::Report) -> Self {
        Self::SerdeJson {
            message: report.error().description().to_string(),
            spans: report.code_spans().to_vec(),
        }
    }
}

impl IntoResponse for ShookServerError {
    fn into_response(self) -> axum::response::Response {
        match self {
            Self::Microsandbox(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()).into_response()
            }
            Self::SerdeJson { .. }
            | Self::Validator(_)
            | Self::MissingHeader(_)
            | Self::RequestSignaturesMismatch
            | Self::Parse(_) => (StatusCode::BAD_REQUEST, self.to_string()).into_response(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatted_display_is_unchanged() {
        assert_eq!(
            ShookServerError::MissingHeader("X-Hub-Signature-256".into()).to_string(),
            "Missing header: X-Hub-Signature-256"
        );
        assert_eq!(
            ShookServerError::RequestSignaturesMismatch.to_string(),
            "Request signatures didn't match!"
        );
        assert_eq!(
            ShookServerError::Parse("invalid payload".into()).to_string(),
            "invalid payload"
        );
    }

    #[test]
    fn from_json_report_preserves_spans_and_bad_request() {
        let report = mischief_serde::json::from_str::<serde_json::Value>(
            "webhook.json",
            "{\"action\": }",
        )
        .unwrap_err();
        let err = ShookServerError::from_json_report(report);
        assert!(!err.to_string().is_empty());
        assert!(!err.code_spans().is_empty());
        assert_eq!(err.into_response().status(), StatusCode::BAD_REQUEST);
    }
}
