use serde_json::Error as SerdeJsonError;
use thiserror::Error;

// Custom error type for better error handling
#[derive(Error, Debug)]
pub enum Error {
    /// VC/VP Api Errors
    #[error("Template id was was provided via config, template_id ----> {0}")]
    TemplateIdAlreadySet(String),

    /// Credential related errors

    /// Error when an attribute has an invalid type
    #[error("Invalid attribute type: {0}")]
    InvalidAttributeType(String),
    /// Error when a required attribute is not found
    #[error("Required attribute not found: {0}")]
    MissingAttribute(String),

    #[error("Failed to read notary document: {0}")]
    DocumentReadError(#[from] std::io::Error),
    #[error("Failed to parse notary document: {0}")]
    DocumentParseError(#[from] serde_json::Error),
    #[error("API request failed: {0}")]
    ApiError(String),
    #[error("Missing required field: {0}")]
    MissingFieldError(String),
}
