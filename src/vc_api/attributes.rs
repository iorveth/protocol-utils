use super::credential::CredentialValue;
use crate::errors::Error;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents the type of an attribute
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AttributeType {
    /// String type for text values
    String,
    /// Number type for numeric values
    Number,
}

impl AttributeType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::String => "STRING",
            Self::Number => "NUMBER",
        }
    }
}

/// Dynamic storage for credential attributes
#[derive(Serialize, Default, Debug)]
pub struct DynamicCredentialAttributes {
    #[serde(flatten)]
    attributes: HashMap<String, CredentialValue>,
}

impl DynamicCredentialAttributes {
    /// Creates a new empty instance
    pub fn new() -> Self {
        Self {
            attributes: HashMap::new(),
        }
    }

    /// Adds an attribute to the collection
    pub fn add_attribute(&mut self, name: impl Into<String>, value: CredentialValue) {
        self.attributes.insert(name.into(), value);
    }

    /// Gets an attribute by name
    pub fn get_attribute(&self, name: &str) -> Option<&CredentialValue> {
        self.attributes.get(name)
    }

    /// Validates all attributes against their metadata
    pub fn validate(&self, metadata: &[AttributeMetadata]) -> Result<(), Error> {
        for meta in metadata {
            if meta.is_required {
                let value = self
                    .get_attribute(&meta.name)
                    .ok_or_else(|| Error::MissingAttribute(meta.name.clone()))?;

                if value.get_type() != meta.attr_type {
                    return Err(Error::InvalidAttributeType(meta.name.clone()));
                }
            }
        }
        Ok(())
    }
}

/// Metadata for credential attributes
#[derive(Debug, Clone)]
pub struct AttributeMetadata {
    /// Name of the attribute
    name: String,
    // Description of the attribute
    // Do we need this?
    #[allow(dead_code)]
    description: String,
    /// Type of the attribute (String or Number)
    attr_type: AttributeType,
    /// Whether the attribute should be disclosed in presentations
    is_disclosed: bool,
    /// Whether the attribute is required
    is_required: bool,
}

impl AttributeMetadata {
    /// Creates a new attribute metadata instance
    pub fn new(
        name: impl Into<String>,
        attr_type: AttributeType,
        description: impl Into<String>,
        is_disclosed: bool,
        is_required: bool,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            attr_type,
            is_disclosed,
            is_required,
        }
    }

    /// Whether attribute is disclosed
    pub fn is_disclosed(&self) -> bool {
        self.is_disclosed
    }
}
