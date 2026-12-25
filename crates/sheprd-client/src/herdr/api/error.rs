use serde_json::Value;

/// Failures in a single Herdr API request.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Herdr API I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not encode Herdr API request: {0}")]
    Encode(serde_json::Error),
    #[error("Herdr API response is not valid JSON: {0}")]
    InvalidJson(serde_json::Error),
    #[error("Herdr API response exceeded 4 MiB")]
    ResponseTooLarge,
    #[error("Herdr API response ended before its newline")]
    Truncated,
    #[error("Herdr API response has a different request id")]
    MismatchedId,
    #[error("Herdr API response has an invalid result/error envelope")]
    InvalidResponse,
    #[error("Herdr API returned an error: {0}")]
    Remote(Value),
}

pub type Result<T> = std::result::Result<T, Error>;
