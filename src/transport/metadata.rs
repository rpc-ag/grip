use rkyv::{Archive, Deserialize, Serialize};
use thiserror::Error;

pub const DATA_PLANE_HEADER_SCHEMA_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Serialize, Deserialize)]
#[archive(check_bytes)]
pub struct DataPlaneHeader {
    pub schema_version: u16,
    pub stream_id: u64,
    pub payload_len: u32,
}

impl DataPlaneHeader {
    pub fn new(stream_id: u64, payload_len: usize) -> Result<Self, DataPlaneHeaderError> {
        Self::with_schema_version(DATA_PLANE_HEADER_SCHEMA_VERSION, stream_id, payload_len)
    }

    pub fn with_schema_version(
        schema_version: u16,
        stream_id: u64,
        payload_len: usize,
    ) -> Result<Self, DataPlaneHeaderError> {
        let payload_len = u32::try_from(payload_len)
            .map_err(|_| DataPlaneHeaderError::PayloadLengthOverflow { payload_len })?;
        Ok(Self {
            schema_version,
            stream_id,
            payload_len,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DataPlaneHeaderError {
    #[error("data-plane header payload length exceeds u32 range: {payload_len}")]
    PayloadLengthOverflow { payload_len: usize },
    #[error("failed to encode data-plane header archive")]
    ArchiveEncodeFailure,
    #[error("data-plane header archive is invalid or corrupted")]
    InvalidArchive,
    #[error("unsupported data-plane header schema version: expected={expected}, actual={actual}")]
    UnsupportedSchemaVersion { expected: u16, actual: u16 },
}

pub fn encode_data_plane_header(header: &DataPlaneHeader) -> Result<Vec<u8>, DataPlaneHeaderError> {
    let encoded =
        rkyv::to_bytes::<_, 64>(header).map_err(|_| DataPlaneHeaderError::ArchiveEncodeFailure)?;
    Ok(encoded.as_ref().to_vec())
}

pub fn decode_data_plane_header(bytes: &[u8]) -> Result<DataPlaneHeader, DataPlaneHeaderError> {
    let archived = rkyv::check_archived_root::<DataPlaneHeader>(bytes)
        .map_err(|_| DataPlaneHeaderError::InvalidArchive)?;
    if archived.schema_version != DATA_PLANE_HEADER_SCHEMA_VERSION {
        return Err(DataPlaneHeaderError::UnsupportedSchemaVersion {
            expected: DATA_PLANE_HEADER_SCHEMA_VERSION,
            actual: archived.schema_version,
        });
    }

    Ok(DataPlaneHeader {
        schema_version: archived.schema_version,
        stream_id: archived.stream_id,
        payload_len: archived.payload_len,
    })
}
