use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::errors::Error;
use super::attributes::{AttributeType, DynamicCredentialAttributes};

/// Credential-related structures and implementations
#[derive(Serialize, Debug)]
pub struct IssueCredentialRequest {
    #[serde(rename = "templateId")]
    template_id: String,
    attributes: DynamicCredentialAttributes,
}

#[derive(Deserialize, Debug)]
pub struct IssueCredentialResponse {
    credential: Credential,
}

impl IssueCredentialResponse {
    pub fn into_inner(self) -> Credential {
       self.credential
    }
}
/// Represents a credential
#[derive(Deserialize, Debug)]
pub struct Credential {
    credential: String,
}

impl Credential {
    pub fn as_str(&self) -> &str {
        &self.credential
    }
}

/// Represents a value in a credential
#[derive(Serialize, Debug, Clone)]
#[serde(untagged)]
pub enum CredentialValue {
    /// String value type
    #[serde(rename = "stringValue")]
    String { string_value: String },
    /// Number value type
    #[serde(rename = "numberValue")]
    Number { number_value: String },
}

impl CredentialValue {
    pub fn string(value: impl Into<String>) -> Self {
        Self::String {
            string_value: value.into(),
        }
    }

    pub fn number(value: u64) -> Self {
        Self::Number {
            number_value: value.to_string(),
        }
    }

    /// Gets the type of the value
    pub fn get_type(&self) -> AttributeType {
        match self {
            Self::String { .. } => AttributeType::String,
            Self::Number { .. } => AttributeType::Number,
        }
    }
}