use thiserror::Error;

// Custom error type for better error handling
#[derive(Error, Debug)]
pub enum Error {
    /// -------------- VC/VP Api Errors -------------------------
    #[error("Template id was was provided via config, template_id ----> {0}")]
    TemplateIdAlreadySet(String),

    /// -------------- Credential related errors ----------------

    /// Error when an attribute has an invalid type
    #[error("Invalid attribute type: {0}")]
    InvalidAttributeType(String),
    /// Error when a required attribute is not found
    #[error("Required attribute not found: {0}")]
    MissingAttribute(String),

    /// -------------- Contract builder errors -----------------
    #[error("Failed to detect architecture: {0}")]
    ArchitectureDetectionFailure(String),

    #[error("Docker build failed: {0}")]
    DockerBuildFailure(String),

    #[error("Failed to read notary document: {0}")]
    DocumentRead(#[from] std::io::Error),
    #[error("Failed to parse notary document: {0}")]
    DocumentParse(#[from] serde_json::Error),
    #[error("API request failed: {0}")]
    Api(String),
    #[error("Missing required field: {0}")]
    MissingField(String),
}
