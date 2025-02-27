use thiserror::Error;

// Custom error type for better error handling
#[derive(Error, Debug)]
pub enum Error {
    /// -------------- VC/VP Api Errors -------------------------
    #[error("Template id was was provided via config, template_id ----> {0}")]
    TemplateIdAlreadySet(String),
    #[error("API request failed: {0}")]
    Api(String),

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
}
