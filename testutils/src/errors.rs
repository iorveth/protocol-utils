use thiserror::Error;

// Custom error type for better error handling
#[derive(Error, Debug)]
pub enum Error {
    /// -------------- Query errors ----------------------------
    #[error("Failed to parse query: {0}")]
    QueryParse(String),
    #[error("Failed to execute query: {0}")]
    QueryExecute(String),

    /// -------------- CLI Client errors ----------------------------
    #[error("CLI client: {0}")]
    Cli(#[from] CliError),
    #[error("Tx polling error: {0}")]
    TxPollingError(String),

    /// -------------- Docker errors ----------------------------
    #[error("std::io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bollard error: {0}")]
    Bollard(#[from] bollard::errors::Error),
    #[error("Container exited with non-zero status code {0}\nCommand: {1}\nLogs:\n{2}")]
    ContainerExitNonZeroCode(i64, String, String),
    #[error("Container exit error: {0}")]
    ContainerExitError(String),
    #[error("Failed to create network: {0}")]
    DockerNetwork(String),
    #[error("Fail to inspect container: {0}")]
    DockerInspect(String),
}

#[derive(Error, Debug)]
pub enum CliError {
    #[error("Failed to parse command: {0}")]
    Parse(String),
    #[error(" Failed to parse tx response: {0}")]
    ParseTxResponse(#[from] serde_json::Error),
    #[error("Failed to extract data from tx response: {0}")]
    ExtractData(String),
    #[error("Failed to parse notary id: {0}")]
    ParseNotaryId(String),
    #[error("Failed to parse code id: {0}")]
    ParseCodeId(String),
    #[error("Failed to execute command: {0}")]
    Execute(String),
}

/// Represents possible errors that can occur during network environment setup
#[derive(Error, Debug)]
pub enum NetworkEnvironmentError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Contract build error: {0}")]
    ContractBuild(String),
    #[error("Network setup error: {0}")]
    NetworkSetup(String),
    #[error("Invalid configuration: {0}")]
    Config(String),
}
