use crate::errors::Error;
use bollard::{
    container::{
        Config as ContainerConfig, CreateContainerOptions, LogOutput, LogsOptions,
        RemoveContainerOptions,
    },
    service::HostConfig,
    Docker,
};
use futures::StreamExt;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tracing::{debug, info, warn};

const DEFAULT_ARM_OPTIMIZER: &str = "cosmwasm/optimizer-arm64:0.16.1";
const DEFAULT_X86_OPTIMIZER: &str = "cosmwasm/optimizer:0.16.1";

// Docker-related constant
const DOCKER_CODE_PATH: &str = "/code";

/// Configuration for the contract builder
///
/// This struct holds all necessary configuration for building CosmWasm contracts
/// using Docker containers with architecture-specific optimizers.
#[derive(Debug)]
pub struct BuilderConfig {
    /// List of contract paths to build
    pub contract_paths: Vec<PathBuf>,
    /// Full path where build artifacts should be stored
    pub artifacts_dir: PathBuf,
    /// Docker image for ARM64 architecture optimization
    pub arm_optimizer: String,
    /// Docker image for x86_64 architecture optimization
    pub x86_optimizer: String,
}

impl BuilderConfig {
    /// Creates a new BuilderConfig with custom settings
    pub fn new(
        contract_paths: Vec<PathBuf>,
        artifacts_dir: PathBuf,
        arm_optimizer: String,
        x86_optimizer: String,
    ) -> Result<Self, Error> {
        Self::validate_paths(&contract_paths, &artifacts_dir)?;

        Ok(Self {
            contract_paths,
            artifacts_dir,
            arm_optimizer,
            x86_optimizer,
        })
    }

    /// Creates a new BuilderConfig with default optimizer settings
    pub fn new_with_builder_defaults(
        contract_paths: Vec<PathBuf>,
        artifacts_dir: PathBuf,
    ) -> Result<Self, Error> {
        Self::validate_paths(&contract_paths, &artifacts_dir)?;

        Ok(Self {
            contract_paths,
            artifacts_dir,
            arm_optimizer: DEFAULT_ARM_OPTIMIZER.to_owned(),
            x86_optimizer: DEFAULT_X86_OPTIMIZER.to_owned(),
        })
    }

    /// Validates the provided paths
    fn validate_paths(contract_paths: &[PathBuf], artifacts_dir: &Path) -> Result<(), Error> {
        // Validate each contract path
        for path in contract_paths {
            if !path.exists() {
                return Err(Error::DockerBuildFailure(format!(
                    "Contract path does not exist: {}",
                    path.display()
                )));
            }

            if !path.is_dir() {
                return Err(Error::DockerBuildFailure(format!(
                    "Contract path is not a directory: {}",
                    path.display()
                )));
            }

            let cargo_toml = path.join("Cargo.toml");
            if !cargo_toml.exists() {
                return Err(Error::DockerBuildFailure(format!(
                    "No Cargo.toml found in contract directory: {}",
                    path.display()
                )));
            }
        }

        if artifacts_dir.exists() && !artifacts_dir.is_dir() {
            return Err(Error::DockerBuildFailure(format!(
                "Artifacts path exists but is not a directory: {}",
                artifacts_dir.display()
            )));
        }

        Ok(())
    }
}

/// Contract builder for CosmWasm contracts
#[derive(Debug)]
pub struct ContractBuilder {
    /// Builder configuration
    pub config: BuilderConfig,
    /// Docker client connection
    docker: Docker,
}

impl ContractBuilder {
    /// Creates a new ContractBuilder instance
    pub fn new(config: BuilderConfig) -> Result<Self, Error> {
        let docker = Docker::connect_with_unix_defaults().map_err(|e| {
            Error::DockerBuildFailure(format!("Failed to connect to Docker daemon: {}", e))
        })?;

        Ok(Self { config, docker })
    }

    /// Builds the project with architecture detection and containerized optimization
    pub async fn build(&self) -> Result<(), Error> {
        let target_arch = std::env::consts::ARCH;
        let optimizer = self.select_optimizer(target_arch)?;

        // Use the first contract path for cache name
        let first_contract =
            self.config.contract_paths.first().ok_or_else(|| {
                Error::DockerBuildFailure("No contract paths provided".to_string())
            })?;
        let cache_name = Self::sanitize_cache_name(first_contract)?;

        info!(
            arch = %target_arch,
            optimizer = %optimizer,
            paths = ?self.config.contract_paths,
            "Starting Docker build"
        );

        let (outputs, contract_names) = self.run_docker_build(optimizer).await?;

        // Clean up Docker cache volumes for each contract
        for name in contract_names {
            // Clean up both target cache and registry cache
            let target_cache = format!("{}_cache_{}", cache_name, name);
            let registry_cache = format!("registry_cache_{}_{}", cache_name, name);

            for volume in [target_cache, registry_cache] {
                if let Err(e) = self.docker.remove_volume(&volume, None).await {
                    warn!(
                        "Failed to cleanup Docker volume {} for {}: {}",
                        volume, name, e
                    );
                }
            }
        }

        for (stdout, stderr) in outputs {
            debug!("Docker build stdout: {}", stdout);
            debug!("Docker build stderr: {}", stderr);

            if stderr.contains("error[") || stderr.contains("Error:") {
                return Err(Error::DockerBuildFailure(format!(
                    "Docker build failed: {}",
                    stderr
                )));
            }
        }

        self.verify_artifacts()?;

        debug!("Docker build completed successfully");
        Ok(())
    }

    /// Verifies that WASM artifacts were created
    fn verify_artifacts(&self) -> Result<(), Error> {
        debug!("Checking output directory for wasm files...");

        let entries = std::fs::read_dir(&self.config.artifacts_dir).map_err(|e| {
            Error::DockerBuildFailure(format!(
                "Failed to read output directory {}: {}",
                self.config.artifacts_dir.display(),
                e
            ))
        })?;

        let mut found_files = Vec::new();
        for entry in entries.flatten() {
            debug!("Found file: {}", entry.path().display());
            found_files.push(entry.path());
        }

        let has_wasm_files = found_files
            .iter()
            .any(|path| path.extension().and_then(|ext| ext.to_str()) == Some("wasm"));

        if !has_wasm_files {
            debug!(
                "No .wasm files found in output directory. Found files: {:?}",
                found_files
            );
            return Err(Error::DockerBuildFailure(
                "Build completed but no .wasm files were produced".to_string(),
            ));
        }

        Ok(())
    }

    /// Selects the appropriate optimizer based on architecture
    fn select_optimizer(&self, target_arch: &str) -> Result<&str, Error> {
        match target_arch {
            "aarch64" | "arm" => Ok(&self.config.arm_optimizer),
            "x86_64" => Ok(&self.config.x86_optimizer),
            other => Err(Error::DockerBuildFailure(format!(
                "Unsupported architecture for Docker build: {}",
                other
            ))),
        }
    }

    /// Sanitizes the cache name for Docker volume usage
    fn sanitize_cache_name(path: &Path) -> Result<String, Error> {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|name| {
                name.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                Error::DockerBuildFailure(format!(
                    "Invalid build directory name: {}",
                    path.display()
                ))
            })
    }

    /// Prepares the build environment and validates contracts
    async fn prepare_build_environment(&self) -> Result<Vec<PathBuf>, Error> {
        self.setup_artifacts_directory()?;

        // Validate and canonicalize paths
        let mut valid_paths = Vec::new();
        for path in &self.config.contract_paths {
            let cargo_toml = path.join("Cargo.toml");
            let content = std::fs::read_to_string(&cargo_toml).map_err(|e| {
                Error::DockerBuildFailure(format!("Failed to read Cargo.toml: {}", e))
            })?;

            let is_cdylib = content.contains("crate-type = [\"cdylib");
            let has_cosmwasm = content.contains("cosmwasm-std") || content.contains("cosmwasm_std");

            if !is_cdylib || !has_cosmwasm {
                return Err(Error::DockerBuildFailure(format!(
                    "Invalid contract at {}: missing cdylib crate-type or cosmwasm-std dependency",
                    path.display()
                )));
            }

            valid_paths.push(path.canonicalize().map_err(|e| {
                Error::DockerBuildFailure(format!(
                    "Failed to canonicalize path {}: {}",
                    path.display(),
                    e
                ))
            })?);
        }
        Ok(valid_paths)
    }

    /// Sets up the artifacts directory with proper permissions
    fn setup_artifacts_directory(&self) -> Result<(), Error> {
        if !self.config.artifacts_dir.exists() {
            debug!(
                "Creating artifacts directory: {}",
                self.config.artifacts_dir.display()
            );
            std::fs::create_dir_all(&self.config.artifacts_dir).map_err(|e| {
                Error::DockerBuildFailure(format!("Failed to create output directory: {}", e))
            })?;
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&self.config.artifacts_dir)
                .map_err(|e| {
                    Error::DockerBuildFailure(format!("Failed to get directory metadata: {}", e))
                })?
                .permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&self.config.artifacts_dir, perms).map_err(|e| {
                Error::DockerBuildFailure(format!("Failed to set directory permissions: {}", e))
            })?;
        }

        debug!(
            "Verified artifacts directory is writable: {}",
            self.config.artifacts_dir.display()
        );
        Ok(())
    }

    /// Creates container configuration
    async fn create_container_config(
        &self,
        optimizer: &str,
        contract_path: &Path,
    ) -> Result<ContainerConfig<String>, Error> {
        let artifacts_path = self.config.artifacts_dir.canonicalize().map_err(|e| {
            Error::DockerBuildFailure(format!("Failed to canonicalize artifacts path: {}", e))
        })?;

        // Find the workspace root (parent directory containing Cargo.toml with [workspace])
        let mut workspace_root = contract_path;
        while let Some(parent) = workspace_root.parent() {
            let cargo_toml = parent.join("Cargo.toml");
            if cargo_toml.exists() {
                let content = std::fs::read_to_string(&cargo_toml).map_err(|e| {
                    Error::DockerBuildFailure(format!("Failed to read Cargo.toml: {}", e))
                })?;
                if content.contains("[workspace]") {
                    workspace_root = parent;
                    break;
                }
            }
            workspace_root = parent;
        }

        let workspace_str = workspace_root.to_str().ok_or_else(|| {
            Error::DockerBuildFailure("Invalid characters in workspace path".to_string())
        })?;

        let artifacts_str = artifacts_path.to_str().ok_or_else(|| {
            Error::DockerBuildFailure("Invalid characters in artifacts path".to_string())
        })?;

        // Get relative path from workspace root to contract
        let relative_path = contract_path.strip_prefix(workspace_root).map_err(|_| {
            Error::DockerBuildFailure("Contract must be under workspace root".to_string())
        })?;

        let relative_str = relative_path.to_str().ok_or_else(|| {
            Error::DockerBuildFailure("Invalid characters in relative path".to_string())
        })?;

        let host_config = HostConfig {
            binds: Some(vec![
                format!("{}:{}:rw", workspace_str, DOCKER_CODE_PATH),
                format!("{}:{}/artifacts:rw", artifacts_str, DOCKER_CODE_PATH),
            ]),
            cap_add: Some(vec!["SYS_ADMIN".to_string()]),
            security_opt: Some(vec!["apparmor=unconfined".to_string()]),
            tmpfs: Some(HashMap::from([(
                "/tmp".to_string(),
                "exec,rw,size=1g".to_string(),
            )])),
            ..Default::default()
        };

        let config = ContainerConfig {
            image: Some(optimizer.to_string()),
            cmd: Some(vec![relative_str.to_string()]),
            env: Some(vec![
                "RUSTFLAGS=-C target-feature=+crt-static".to_string(),
                "CARGO_TARGET_DIR=/tmp/target".to_string(),
                "CARGO_TERM_PROGRESS_WHEN=never".to_string(),
                "CARGO_HOME=/usr/local/cargo".to_string(),
                "PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                "TMPDIR=/tmp".to_string(),
            ]),
            host_config: Some(host_config),
            working_dir: Some(DOCKER_CODE_PATH.to_string()),
            ..Default::default()
        };

        Ok(config)
    }

    /// Creates and starts a container
    async fn create_and_start_container(
        &self,
        container_name: &str,
        config: ContainerConfig<String>,
    ) -> Result<bollard::models::ContainerCreateResponse, Error> {
        let container = self
            .docker
            .create_container(
                Some(CreateContainerOptions {
                    name: container_name,
                    platform: None,
                }),
                config,
            )
            .await
            .map_err(|e| Error::DockerBuildFailure(format!("Failed to create container: {}", e)))?;

        self.docker
            .start_container::<String>(&container.id, None)
            .await
            .map_err(|e| Error::DockerBuildFailure(format!("Failed to start container: {}", e)))?;

        Ok(container)
    }

    /// Collects logs from a running container
    async fn collect_container_logs(&self, container_id: &str) -> Result<(String, String), Error> {
        let mut stdout = String::new();
        let mut stderr = String::new();

        let mut log_stream = self.docker.logs::<String>(
            container_id,
            Some(LogsOptions {
                follow: true,
                stdout: true,
                stderr: true,
                ..Default::default()
            }),
        );

        while let Some(log_result) = log_stream.next().await {
            match log_result {
                Ok(log) => match log {
                    LogOutput::StdOut { message } => {
                        stdout.push_str(&String::from_utf8_lossy(&message));
                    }
                    LogOutput::StdErr { message } => {
                        stderr.push_str(&String::from_utf8_lossy(&message));
                    }
                    _ => {}
                },
                Err(e) => {
                    warn!("Error collecting logs: {}", e);
                }
            }
        }

        Ok((stdout, stderr))
    }

    /// Checks container status and verifies the output
    async fn check_container_status(
        &self,
        container_id: &str,
        stdout: &str,
        stderr: &str,
    ) -> Result<(), Error> {
        let mut status_code: Option<i64> = None;
        let mut wait_stream = self.docker.wait_container::<String>(container_id, None);

        while let Some(result) = wait_stream.next().await {
            match result {
                Ok(response) => {
                    status_code = Some(response.status_code);
                    break;
                }
                Err(e) => {
                    warn!("Error waiting for container {}: {}", container_id, e);
                }
            }
        }

        // Check exit code
        if let Some(code) = status_code {
            if code != 0 {
                return Err(Error::DockerBuildFailure(format!(
                    "Container {} build failed (exit code: {}):\nstdout:\n{}\nstderr:\n{}",
                    container_id, code, stdout, stderr
                )));
            }
        }

        // Check for various types of build errors
        if stderr.contains("error[") || stderr.contains("Error:") || stderr.contains("error:") {
            debug!("Build error detected in stderr:\n{}", stderr);
            return Err(Error::DockerBuildFailure(format!(
                "Container {} build failed:\nstdout:\n{}\nstderr:\n{}",
                container_id, stdout, stderr
            )));
        }

        // Check if wasm files were actually created
        if !stdout.contains(".wasm") {
            debug!("No .wasm files found in build output");
            return Err(Error::DockerBuildFailure(format!(
                "No .wasm files were generated during build in container {}",
                container_id
            )));
        }

        Ok(())
    }

    /// Cleans up a container
    async fn cleanup_container(&self, container_id: &str) {
        if let Err(e) = self
            .docker
            .remove_container(
                container_id,
                Some(RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await
        {
            warn!("Failed to remove container {}: {}", container_id, e);
        }
    }

    /// Process a single contract build
    async fn process_contract(
        &self,
        optimizer: String,
        contract_dir: PathBuf,
    ) -> Result<(String, String, String), Error> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| {
                Error::DockerBuildFailure(format!("Failed to generate container name: {}", e))
            })?
            .as_secs();

        let contract_name = contract_dir
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| {
                Error::DockerBuildFailure("Failed to get contract directory name".to_string())
            })?;

        let container_name = format!("optimizer_{}_{}", timestamp, contract_name);

        debug!(
            "Creating container for contract: {}",
            contract_dir.display()
        );

        let config = self
            .create_container_config(&optimizer, &contract_dir)
            .await?;
        let container = self
            .create_and_start_container(&container_name, config)
            .await?;

        let (stdout, stderr) = self.collect_container_logs(&container.id).await?;
        self.check_container_status(&container.id, &stdout, &stderr)
            .await?;

        self.cleanup_container(&container.id).await;

        Ok((stdout, stderr, contract_name.to_string()))
    }

    /// Runs the Docker build process
    async fn run_docker_build(
        &self,
        optimizer: &str,
    ) -> Result<(Vec<(String, String)>, Vec<String>), Error> {
        let valid_contracts = self.prepare_build_environment().await?;

        let mut outputs = Vec::new();
        let mut final_names = Vec::new();

        // Process contracts in parallel using futures::future::join_all
        let futures = valid_contracts
            .into_iter()
            .map(|contract_dir| self.process_contract(optimizer.to_string(), contract_dir));

        let results = futures::future::join_all(futures).await;

        // Process results and handle errors
        for result in results {
            match result {
                Ok((stdout, stderr, name)) => {
                    debug!(
                        "Build output for {}:\nstdout:\n{}\nstderr:\n{}",
                        name, stdout, stderr
                    );
                    outputs.push((stdout, stderr));
                    final_names.push(name);
                }
                Err(e) => {
                    debug!("Build failed, cleaning up containers");
                    return Err(e);
                }
            }
        }

        debug!("All contracts built successfully in parallel");
        Ok((outputs, final_names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    const EXAMPLE_CONTRACTS_RELATIVE_PATH: &str = "src/contract_builder/example_contracts";

    /// Initialize tracing for tests
    fn init_tracing() {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .try_init();
    }

    #[tokio::test]
    async fn test_contract_builder() -> Result<(), Error> {
        init_tracing();
        let current_dir = env::current_dir().map_err(|e| {
            Error::DockerBuildFailure(format!("Failed to get current directory: {}", e))
        })?;

        // Get example contract paths
        let example_contracts_dir = current_dir
            .join(EXAMPLE_CONTRACTS_RELATIVE_PATH)
            .join("contracts");
        let contract_paths = vec![
            example_contracts_dir.join("example_no"),
            example_contracts_dir.join("example_nv"),
        ];
        let artifacts_dir = current_dir.join("test_artifacts");

        let builder_config =
            BuilderConfig::new_with_builder_defaults(contract_paths, artifacts_dir)?;
        let contract_builder = ContractBuilder::new(builder_config)?;

        contract_builder.build().await?;
        Ok(())
    }

    #[tokio::test]
    async fn test_invalid_contract_path() {
        init_tracing();
        let invalid_paths = vec![PathBuf::from("/nonexistent")];
        let artifacts_dir = PathBuf::from("/nonexistent/artifacts");
        let result = BuilderConfig::new_with_builder_defaults(invalid_paths, artifacts_dir);
        assert!(result.is_err());
    }
}
