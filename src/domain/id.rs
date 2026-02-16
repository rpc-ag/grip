use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdValidationError {
    #[error("{id_type} must be non-zero")]
    Zero { id_type: &'static str },
    #[error("{id_type} `{value}` exceeds supported maximum `{max}`")]
    OutOfRange {
        id_type: &'static str,
        value: u64,
        max: u64,
    },
}

macro_rules! define_non_zero_u32_id {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(try_from = "u64", into = "u64")]
        pub struct $name(u32);

        impl $name {
            pub const MIN: u32 = 1;
            pub const MAX: u32 = u32::MAX;

            pub fn get(self) -> u32 {
                self.0
            }
        }

        impl TryFrom<u64> for $name {
            type Error = IdValidationError;

            fn try_from(value: u64) -> Result<Self, Self::Error> {
                if value == 0 {
                    return Err(IdValidationError::Zero {
                        id_type: stringify!($name),
                    });
                }

                if value > u32::MAX as u64 {
                    return Err(IdValidationError::OutOfRange {
                        id_type: stringify!($name),
                        value,
                        max: u32::MAX as u64,
                    });
                }

                Ok(Self(value as u32))
            }
        }

        impl TryFrom<u32> for $name {
            type Error = IdValidationError;

            fn try_from(value: u32) -> Result<Self, Self::Error> {
                Self::try_from(value as u64)
            }
        }

        impl From<$name> for u64 {
            fn from(value: $name) -> Self {
                value.0 as u64
            }
        }
    };
}

define_non_zero_u32_id!(ConnectionId);
define_non_zero_u32_id!(SessionId);
define_non_zero_u32_id!(TenantId);
define_non_zero_u32_id!(TokenId);
define_non_zero_u32_id!(TunnelId);
define_non_zero_u32_id!(WorkspaceId);
define_non_zero_u32_id!(ProjectId);
define_non_zero_u32_id!(RequestId);

#[cfg(test)]
mod tests {
    use super::{
        ConnectionId, IdValidationError, ProjectId, RequestId, SessionId, TenantId, TokenId,
        TunnelId, WorkspaceId,
    };

    #[test]
    fn zero_value_is_rejected_for_all_newtypes() {
        assert_eq!(
            ConnectionId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "ConnectionId"
            })
        );
        assert_eq!(
            SessionId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "SessionId"
            })
        );
        assert_eq!(
            TenantId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "TenantId"
            })
        );
        assert_eq!(
            TokenId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "TokenId"
            })
        );
        assert_eq!(
            TunnelId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "TunnelId"
            })
        );
        assert_eq!(
            WorkspaceId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "WorkspaceId"
            })
        );
        assert_eq!(
            ProjectId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "ProjectId"
            })
        );
        assert_eq!(
            RequestId::try_from(0_u64),
            Err(IdValidationError::Zero {
                id_type: "RequestId"
            })
        );
    }

    #[test]
    fn out_of_range_value_is_rejected_for_all_newtypes() {
        let too_large = u32::MAX as u64 + 1;

        assert_eq!(
            ConnectionId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "ConnectionId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            SessionId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "SessionId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            TenantId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "TenantId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            TokenId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "TokenId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            TunnelId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "TunnelId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            WorkspaceId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "WorkspaceId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            ProjectId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "ProjectId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
        assert_eq!(
            RequestId::try_from(too_large),
            Err(IdValidationError::OutOfRange {
                id_type: "RequestId",
                value: too_large,
                max: u32::MAX as u64
            })
        );
    }

    #[test]
    fn serde_roundtrip_uses_stable_numeric_encoding() {
        let id = ConnectionId::try_from(42_u64).expect("id should be valid");
        let json = serde_json::to_string(&id).expect("id should serialize");
        assert_eq!(json, "42");

        let decoded: ConnectionId = serde_json::from_str("42").expect("id should deserialize");
        assert_eq!(decoded, id);
        assert_eq!(decoded.get(), 42);
    }

    #[test]
    fn serde_rejects_zero_and_out_of_range_values() {
        let zero = serde_json::from_str::<SessionId>("0");
        assert!(zero.is_err(), "zero-valued session id must be rejected");

        let too_large = (u32::MAX as u64 + 1).to_string();
        let out_of_range = serde_json::from_str::<TunnelId>(&too_large);
        assert!(
            out_of_range.is_err(),
            "out-of-range tunnel id must be rejected"
        );

        let zero_workspace = serde_json::from_str::<WorkspaceId>("0");
        assert!(
            zero_workspace.is_err(),
            "zero-valued workspace id must be rejected"
        );
    }
}
