use cosmwasm_std::StdError;
use thiserror::Error;

/// Related errors for querying the modules
#[derive(Error, Debug, PartialEq)]
pub enum ExampleNVError {
    #[error("{0}")]
    Std(#[from] StdError),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Verification failed")]
    VerificationFailed,
}
