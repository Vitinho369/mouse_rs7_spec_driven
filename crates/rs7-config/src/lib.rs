//! Profile serialization (XML/JSON) and local configuration repository for Mouse RS7 Controller.

pub mod json_codec;
pub mod repository;
pub mod traits;
pub mod xml_codec;

pub use json_codec::CanonicalJsonCodec;
pub use repository::LocalProfileRepository;
pub use traits::{MacroManagerPort, ProfileCodec, ProfileFormat, ProfileRepository};
pub use xml_codec::LegacyXmlCodec;
