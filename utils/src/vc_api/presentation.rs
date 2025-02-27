use super::attributes::DynamicCredentialAttributes;
use serde::{Deserialize, Serialize};

/// Presentation-related structures and implementations
#[derive(Serialize, Debug)]
pub struct CreatePresentationRequest {
    pub credential: String,
    #[serde(rename = "claimsToDisclose")]
    pub claims_to_disclose: DynamicCredentialAttributes,
}

/// Represents a presentation
#[derive(Deserialize, Debug)]
pub struct Presentation {
    pub presentation: String,
}

#[derive(Deserialize, Debug)]
pub struct CreatePresentationResponse {
    presentation: Presentation,
}

impl CreatePresentationResponse {
    pub fn into_inner(self) -> Presentation {
        self.presentation
    }
}
