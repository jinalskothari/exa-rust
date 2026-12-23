use std::{fmt, time::Duration};

use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;

/// Result alias for this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Anything that can go wrong when calling Exa.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `EXA_API_KEY` is unset or empty.
    #[error("EXA_API_KEY is not set")]
    MissingApiKey,
    /// The API key cannot be sent as an HTTP header.
    #[error("the API key contains characters that are not valid in a header")]
    InvalidApiKey,
    /// The output or summary type has no schema Exa can follow.
    #[error("unsupported schema: {0}")]
    UnsupportedSchema(String),
    /// Exa answered with an error status.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The request did not complete: connection, TLS or timeout.
    #[error("request to Exa failed")]
    Transport(#[from] reqwest::Error),
    /// Exa answered successfully but the body did not have the expected shape.
    #[error(transparent)]
    Decode(#[from] DecodeError),
}

impl Error {
    /// Whether the same request can safely be sent again: it was rate limited,
    /// shed while Exa was over capacity, or never connected.
    ///
    /// This is the condition [`ExaBuilder::max_retries`](crate::ExaBuilder::max_retries) uses.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Api(e) => matches!(e.status.as_u16(), 429 | 503),
            Self::Transport(e) => e.is_connect(),
            _ => false,
        }
    }

    /// How long Exa asked callers to wait, if it said.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Api(e) => e.retry_after,
            _ => None,
        }
    }
}

/// An error response from Exa.
#[derive(Debug, Clone, thiserror::Error)]
#[error("Exa returned {status}: {message}")]
#[non_exhaustive]
pub struct ApiError {
    /// HTTP status. Branch on this first.
    pub status: StatusCode,
    /// Exa's machine-readable tag, such as `NO_MORE_CREDITS`. The set is open-ended.
    pub tag: Option<String>,
    /// Human-readable explanation.
    pub message: String,
    /// Quote this when contacting Exa support.
    pub request_id: Option<String>,
    /// The `Retry-After` header, when present in seconds.
    pub retry_after: Option<Duration>,
}

impl ApiError {
    pub(crate) fn new(status: StatusCode, retry_after: Option<Duration>, body: &str) -> Self {
        #[derive(Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Body {
            request_id: Option<String>,
            error: Option<Value>,
            tag: Option<String>,
        }
        let parsed: Body = serde_json::from_str(body).unwrap_or_default();
        let message = match parsed.error {
            Some(Value::String(s)) => s,
            Some(other) => other.to_string(),
            // Not Exa's format, e.g. an HTML page from a proxy.
            None => body.chars().take(500).collect(),
        };
        Self {
            status,
            tag: parsed.tag,
            message,
            request_id: parsed.request_id,
            retry_after,
        }
    }
}

/// A successful response that could not be decoded.
///
/// The request was billed, so the raw body is kept for recovery.
#[derive(thiserror::Error)]
#[error("could not decode Exa's response: {source}")]
#[non_exhaustive]
pub struct DecodeError {
    /// What did not match.
    pub source: serde_json::Error,
    /// The complete response body.
    pub body: String,
}

// Bodies can be megabytes of page text; keep them out of logs.
impl fmt::Debug for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodeError")
            .field("source", &self.source)
            .field("body_len", &self.body.len())
            .finish()
    }
}
