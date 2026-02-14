use crate::metrics::runtime_metrics;
use crate::transport::metadata::{decode_data_plane_header, DataPlaneHeaderError};
use std::error::Error;
use std::fmt::{self, Display};
use tracing::{info_span, Span};

pub const DEFAULT_MAX_DECODED_PAYLOAD_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeLimits {
    pub max_payload_bytes: usize,
}

impl DecodeLimits {
    pub fn new(max_payload_bytes: usize) -> Self {
        Self { max_payload_bytes }
    }

    pub fn default_limit() -> Self {
        Self::new(DEFAULT_MAX_DECODED_PAYLOAD_BYTES)
    }
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self::default_limit()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedFrame<'a> {
    pub metadata: &'a [u8],
    pub payload: &'a [u8],
}

impl<'a> EncodedFrame<'a> {
    pub fn new(metadata: &'a [u8], payload: &'a [u8]) -> Self {
        Self { metadata, payload }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub schema_version: u16,
    pub stream_id: u64,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeErrorClass {
    Malformed,
    UnsupportedVersion,
    LimitExceeded,
    Internal,
}

impl DecodeErrorClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnsupportedVersion => "unsupported_version",
            Self::LimitExceeded => "limit_exceeded",
            Self::Internal => "internal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    class: DecodeErrorClass,
    message: String,
}

impl DecodeError {
    pub fn class(&self) -> DecodeErrorClass {
        self.class
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    fn new(class: DecodeErrorClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
        }
    }
}

impl Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.as_str(), self.message)
    }
}

impl Error for DecodeError {}

pub fn decode_frame(
    frame: EncodedFrame<'_>,
    limits: DecodeLimits,
) -> Result<DecodedFrame, DecodeError> {
    let parent_id = current_parent_id();
    let _span = info_span!(
        "decode_boundary",
        boundary = "decode",
        component = "introspection_decode",
        operation = "decode_frame",
        metadata_len = frame.metadata.len(),
        payload_len = frame.payload.len(),
        max_payload_bytes = limits.max_payload_bytes,
        parent_id = %parent_id
    )
    .entered();

    if limits.max_payload_bytes == 0 {
        return Err(decode_error(
            DecodeErrorClass::Internal,
            "decode limit max_payload_bytes must be >= 1",
        ));
    }

    if frame.payload.len() > limits.max_payload_bytes {
        return Err(decode_error(
            DecodeErrorClass::LimitExceeded,
            format!(
                "payload bytes exceed decode limit: actual={}, limit={}",
                frame.payload.len(),
                limits.max_payload_bytes
            ),
        ));
    }

    let header =
        decode_data_plane_header(frame.metadata).map_err(classify_data_plane_header_error)?;
    let expected_payload_len = usize::try_from(header.payload_len).map_err(|_| {
        decode_error(
            DecodeErrorClass::Internal,
            "payload length could not be represented on this platform",
        )
    })?;

    if expected_payload_len > limits.max_payload_bytes {
        return Err(decode_error(
            DecodeErrorClass::LimitExceeded,
            format!(
                "header payload length exceeds decode limit: expected={}, limit={}",
                expected_payload_len, limits.max_payload_bytes
            ),
        ));
    }

    if frame.payload.len() != expected_payload_len {
        return Err(decode_error(
            DecodeErrorClass::Malformed,
            format!(
                "payload length mismatch: expected={}, actual={}",
                expected_payload_len,
                frame.payload.len()
            ),
        ));
    }

    runtime_metrics().inc_decode_success_total();
    Ok(DecodedFrame {
        schema_version: header.schema_version,
        stream_id: header.stream_id,
        payload: frame.payload.to_vec(),
    })
}

fn classify_data_plane_header_error(source: DataPlaneHeaderError) -> DecodeError {
    match source {
        DataPlaneHeaderError::InvalidArchive => {
            decode_error(DecodeErrorClass::Malformed, source.to_string())
        }
        DataPlaneHeaderError::UnsupportedSchemaVersion { .. } => {
            decode_error(DecodeErrorClass::UnsupportedVersion, source.to_string())
        }
        DataPlaneHeaderError::PayloadLengthOverflow { .. }
        | DataPlaneHeaderError::ArchiveEncodeFailure => {
            decode_error(DecodeErrorClass::Internal, source.to_string())
        }
    }
}

fn decode_error(class: DecodeErrorClass, message: impl Into<String>) -> DecodeError {
    match class {
        DecodeErrorClass::Malformed => runtime_metrics().inc_decode_error_malformed_total(),
        DecodeErrorClass::UnsupportedVersion => {
            runtime_metrics().inc_decode_error_unsupported_version_total()
        }
        DecodeErrorClass::LimitExceeded => {
            runtime_metrics().inc_decode_error_limit_exceeded_total()
        }
        DecodeErrorClass::Internal => runtime_metrics().inc_decode_error_internal_total(),
    }
    DecodeError::new(class, message)
}

fn current_parent_id() -> String {
    Span::current()
        .id()
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| "root".to_string())
}
