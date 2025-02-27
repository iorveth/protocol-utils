use std::path::PathBuf;

use super::keyring::KeyManager;
use super::query::QueryBuilder;
use super::tx::{TxBuilder, TxPollingConfig};

use crate::errors::{CliError, Error};
use bollard::container::{Config as ContainerConfig, CreateContainerOptions};
use bollard::Docker;

use futures::StreamExt;
use tokio::time;
use tracing::{debug, warn};

pub const CHAIN_ID_FLAG: &str = "--chain-id";
pub const NODE_URL_FLAG: &str = "--node";
pub const GRPC_URL_FLAG: &str = "--grpc-url";

pub const OUTPUT_FLAG: &str = "--output";
pub const OUTPUT_FORMAT: &str = "json";

use super::types::TxResponse;

/// Container management helper functions
struct ContainerManager<'a> {
    docker: &'a Docker,
    container_id: Option<String>,
}

impl<'a> ContainerManager<'a> {
    fn new(docker: &'a Docker) -> Self {
        Self {
            docker,
            container_id: None,
        }
    }

    async fn create_and_start(
        &mut self,
        image: &str,
        extra_bind: Option<Vec<String>>,
    ) -> Result<String, Error> {
        let container = self
            .docker
            .create_container(
                None::<CreateContainerOptions<String>>,
                ContainerConfig::<String> {
                    image: Some(image.to_string()),
                    entrypoint: Some(vec![
                        "tail".to_string(),
                        "-f".to_string(),
                        "/dev/null".to_string(),
                    ]),
                    attach_stdout: Some(true),
                    attach_stderr: Some(true),
                    tty: Some(true),
                    open_stdin: Some(true),
                    host_config: Some(bollard::service::HostConfig {
                        binds: extra_bind,
                        auto_remove: Some(false),
                        privileged: Some(true),
                        network_mode: Some("dchain_network".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        self.docker
            .start_container::<String>(&container.id, None)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        self.container_id = Some(container.id.clone());
        Ok(container.id)
    }

    async fn cleanup(&mut self) -> Result<(), Error> {
        if let Some(id) = self.container_id.take() {
            self.docker
                .stop_container(&id, None)
                .await
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            self.docker
                .remove_container(&id, None)
                .await
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        }
        Ok(())
    }
}

impl Drop for ContainerManager<'_> {
    fn drop(&mut self) {
        if let Some(id) = &self.container_id {
            warn!("Container {} was not properly cleaned up", id);
        }
    }
}

/// Chain configuration for setting up blockchain interaction parameters
/// For example locally ran / testnet / mainnet
#[derive(Debug, Clone)]
pub struct ChainConfig {
    /// RPC endpoint URL for the blockchain node
    pub rpc_url: String,
    pub output_format: OutputFormat,
    pub chain_id: String,
}

#[derive(Debug, Clone)]
pub enum OutputFormat {
    Json,
    Text,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Json => write!(f, "json"),
            OutputFormat::Text => write!(f, "text"),
        }
    }
}

impl ChainConfig {
    /// Creates a new ChainConfig with the specified RPC URL and output format
    pub fn new(
        rpc_url: impl Into<String>,
        output_format: OutputFormat,
        chain_id: impl Into<String>,
    ) -> Self {
        Self {
            rpc_url: rpc_url.into(),
            output_format,
            chain_id: chain_id.into(),
        }
    }

    pub fn to_cmd_flags(&self) -> Vec<String> {
        let flags = vec![
            NODE_URL_FLAG.to_string(),
            self.rpc_url.clone(),
            OUTPUT_FLAG.to_string(),
            self.output_format.to_string(),
        ];

        flags
    }
}

#[derive(Debug, Clone)]
pub enum ClientExecType<'a> {
    Tx(TxBuilder, &'a KeyManager),
    Query(QueryBuilder),
}

#[derive(Debug, Clone)]
pub struct ChainClient {
    pub(crate) docker_conn: Docker,
    pub(crate) config: ChainConfig,
    pub(crate) node_image: String,
}

impl ChainClient {
    /// Creates a new ChainClient with the specified chain configuration
    pub fn new(config: ChainConfig, node_image: Option<&str>) -> Self {
        let docker_conn = Docker::connect_with_unix_defaults().unwrap();

        Self {
            docker_conn,
            config,
            node_image: node_image
                .unwrap_or("ghcr.io/d-foundation/protocol:production-latest")
                .to_string(),
        }
    }

    /// Returns the chain configuration for the client
    pub fn config(&self) -> &ChainConfig {
        &self.config
    }

    pub fn chain_id(&self) -> String {
        self.config.chain_id.clone()
    }

    /// Execute a command in a container and return its output
    async fn execute_command(
        &self,
        container_id: &str,
        command: Vec<String>,
    ) -> Result<String, Error> {
        let exec = self
            .docker_conn
            .create_exec(
                container_id,
                bollard::exec::CreateExecOptions {
                    cmd: Some(command.clone()),
                    attach_stdout: Some(true),
                    attach_stderr: Some(true),
                    tty: Some(false),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        let mut output_str = String::new();

        if let bollard::exec::StartExecResults::Attached { mut output, .. } = self
            .docker_conn
            .start_exec(&exec.id, None)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?
        {
            while let Some(chunk) = output.next().await {
                match chunk {
                    Ok(chunk) => {
                        let chunk_str = match chunk {
                            bollard::container::LogOutput::StdOut { message } => {
                                String::from_utf8_lossy(&message).to_string()
                            }
                            bollard::container::LogOutput::StdErr { message } => {
                                String::from_utf8_lossy(&message).to_string()
                            }
                            _ => continue,
                        };
                        output_str.push_str(&chunk_str);
                    }
                    Err(e) => debug!("Error reading output: {}", e),
                }
            }
        }

        // Check command exit code
        let inspect = self
            .docker_conn
            .inspect_exec(&exec.id)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        if let Some(exit_code) = inspect.exit_code {
            if exit_code != 0 {
                if output_str.contains("not found") {
                } else {
                    return Err(Error::Cli(CliError::Execute(format!(
                        "Command {:?} failed with exit code {}\nOutput:\n{}",
                        command, exit_code, output_str
                    ))));
                }
            }
        }

        Ok(output_str)
    }

    /// Poll for transaction completion
    async fn poll_tx(
        &self,
        container_id: &str,
        tx_hash: &str,
        config: TxPollingConfig,
    ) -> Result<TxResponse, Error> {
        let mut interval = time::interval(config.interval);
        let timeout = time::sleep(config.timeout);
        tokio::pin!(timeout);

        loop {
            tokio::select! {
                _ = &mut timeout => {
                    return Err(Error::Cli(CliError::Execute(format!(
                        "Transaction polling timed out after {:?}",
                        config.timeout
                    ))));
                }
                _ = interval.tick() => {
                    let query = QueryBuilder::new("tx", None)
                        .arg(tx_hash);
                    let mut query_cmd = query.to_cmd();
                    query_cmd.extend(self.config.to_cmd_flags());

                    let output = self.execute_command(container_id, query_cmd).await?;

                    // First handle parse errors
                    if let Err(e) = serde_json::from_str::<TxResponse>(&output) {
                        if output.contains("not found") {
                            // Add exponential backoff
                            interval = time::interval(interval.period() * 2);
                            continue;
                        } else {
                            return Err(Error::Cli(CliError::Parse(format!(
                                "Failed to parse transaction response: {}",
                                e
                            ))));
                        }
                    }

                    // Handle successful parse
                    let response = serde_json::from_str::<TxResponse>(&output).map_err(|e| Error::QueryParse(e.to_string()))?;

                    // Check if transaction was successful
                    if response.code != 0 {
                        return Err(Error::Cli(CliError::Execute(format!(
                            "Transaction failed: {}",
                            response.raw_log
                        ))));
                    }

                    // Transaction successful and included in a block
                    return Ok(response);
                }
            }
        }
    }

    /// Execute a Tx/Query on the node
    pub async fn execute<'a>(
        &self,
        exec: ClientExecType<'a>,
        extra_bind: Option<(PathBuf, &'a str)>,
    ) -> Result<String, Error> {
        // Add additional bind if provided (we may need that for contracts and keyring)
        let extra_bind = extra_bind
            .map(|(bind, mount)| vec![format!("{0}:/{1}/", bind.to_string_lossy(), mount)]);

        // Build and log the full command
        let cmd = match exec.clone() {
            ClientExecType::Tx(tx, _) => {
                let mut tx_cmd = tx.to_cmd();
                debug!("Raw tx command: {:?}", tx_cmd);
                tx_cmd.extend(self.config.to_cmd_flags());
                debug!("Final tx command with flags: {:?}", tx_cmd);
                tx_cmd
            }
            ClientExecType::Query(query) => {
                let mut query_cmd = query.to_cmd();
                query_cmd.extend(self.config.to_cmd_flags());
                query_cmd
            }
        };

        // Create and manage container
        let mut container_manager = ContainerManager::new(&self.docker_conn);
        let container_id = container_manager
            .create_and_start(&self.node_image, extra_bind)
            .await?;

        // First execute key import commands if this is a transaction
        if let ClientExecType::Tx(_, key_manager) = &exec {
            for import_cmd in key_manager.import_keys_commands() {
                self.execute_command(&container_id, import_cmd).await?;
            }
        }

        // Then execute the main command
        let mut all_output = self.execute_command(&container_id, cmd).await?;

        // For transactions, parse the response and handle completion
        if let ClientExecType::Tx(..) = exec {
            // Extract the last JSON block from all_output assuming it's the actual transaction response
            let json_candidate = all_output
                .lines()
                .rev()
                .find(|line| line.trim().starts_with('{'))
                .unwrap_or(&all_output);

            let tx_response = match serde_json::from_str::<TxResponse>(json_candidate) {
                Ok(response) => response,
                Err(e) => {
                    // Cleanup container before returning error
                    container_manager.cleanup().await?;
                    return Err(Error::Cli(CliError::Parse(format!(
                        "Failed to parse transaction response: {}. Last candidate output: {}",
                        e, json_candidate
                    ))));
                }
            };

            // Check for immediate transaction failures
            if tx_response.code != 0 {
                // For other immediate failures, return the error without polling
                container_manager.cleanup().await?;
                return Err(Error::Cli(CliError::Execute(format!(
                    "Transaction failed: {}",
                    tx_response.raw_log
                ))));
            }

            // Only poll for completion if the initial broadcast was successful
            let polling_result = self
                .poll_tx(
                    &container_id,
                    &tx_response.txhash,
                    TxPollingConfig::default(),
                )
                .await?;

            all_output = serde_json::to_string(&polling_result)
                .map_err(|e: serde_json::Error| Error::TxPollingError(e.to_string()))?;
        }

        // Cleanup container
        container_manager.cleanup().await?;

        Ok(all_output)
    }
}
