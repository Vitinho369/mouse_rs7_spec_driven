use quick_xml::events::Event;
use quick_xml::Reader;
use rs7_domain::{DeviceProfile, DomainError};

use crate::traits::{ProfileCodec, ProfileFormat};

/// Legacy XML codec contract reserved for original `YJXUI.dll` profile compatibility (`T060`).
///
/// Validates XML structural well-formedness via `quick-xml`, while rejecting serialization
/// and semantic import as unverified until real `YJXUI.dll` XML samples are documented in `docs/re/`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LegacyXmlCodec;

impl LegacyXmlCodec {
    /// Verifies basic XML well-formedness using `quick-xml` without mutating state.
    pub fn check_well_formed(input: &str) -> Result<(), DomainError> {
        let mut reader = Reader::from_str(input);
        reader.config_mut().trim_text(true);
        let mut has_root = false;
        loop {
            match reader.read_event() {
                Ok(Event::Start(_)) | Ok(Event::Empty(_)) => has_root = true,
                Ok(Event::Eof) => break,
                Err(err) => {
                    return Err(DomainError::SerializationError {
                        format: "XML".to_string(),
                        detail: format!(
                            "malformed XML near byte {}: {err}",
                            reader.error_position()
                        ),
                    });
                }
                Ok(_) => {}
            }
        }
        if !has_root {
            return Err(DomainError::SerializationError {
                format: "XML".to_string(),
                detail: "XML document contains no root element".to_string(),
            });
        }
        Ok(())
    }
}

impl ProfileCodec for LegacyXmlCodec {
    type Profile = DeviceProfile;

    fn format(&self) -> ProfileFormat {
        ProfileFormat::XmlLegacy
    }

    fn serialize(&self, profile: &Self::Profile) -> Result<String, DomainError> {
        profile.validate()?;
        Err(DomainError::SerializationError {
            format: "XML".to_string(),
            detail: "legacy YJXUI.dll XML schema is unverified pending Phase 2 RE artifacts"
                .to_string(),
        })
    }

    fn deserialize(&self, input: &str) -> Result<Self::Profile, DomainError> {
        Self::check_well_formed(input)?;
        Err(DomainError::SerializationError {
            format: "XML".to_string(),
            detail: "legacy YJXUI.dll XML schema is unverified pending Phase 2 RE artifacts"
                .to_string(),
        })
    }
}
