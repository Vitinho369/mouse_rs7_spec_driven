use rs7_domain::{DeviceProfile, DomainError};

use crate::traits::{ProfileCodec, ProfileFormat};

/// Canonical JSON profile serializer and validator (`FR-011`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CanonicalJsonCodec;

impl ProfileCodec for CanonicalJsonCodec {
    type Profile = DeviceProfile;

    fn format(&self) -> ProfileFormat {
        ProfileFormat::JsonCanonical
    }

    fn serialize(&self, profile: &Self::Profile) -> Result<String, DomainError> {
        profile.validate()?;
        serde_json::to_string_pretty(profile).map_err(|err| DomainError::SerializationError {
            format: "JSON".to_string(),
            detail: err.to_string(),
        })
    }

    fn deserialize(&self, input: &str) -> Result<Self::Profile, DomainError> {
        let profile: DeviceProfile =
            serde_json::from_str(input).map_err(|err| DomainError::SerializationError {
                format: "JSON".to_string(),
                detail: err.to_string(),
            })?;
        profile.validate()?;
        Ok(profile)
    }
}
