use std::{path::{Path, PathBuf}, process::Command, thread::Builder};
use crate::errors::Error;
use tracing::{debug, info};
use std::process::Output;

use bollard::Docker;

const DEFAULT_ARM_OPTIMIZER: &str = "cosmwasm/optimizer-arm64:0.16.1";
const DEFAULT_X86_OPTIMIZER: &str = "cosmwasm/optimizer:0.16.1";

#[derive(Debug)]
pub struct BuilderConfig<'a> {
    /// Full path of the directory where build artifacts should be placed at
    artifacts_dir: PathBuf,
    /// Contracts directory full path
    contracts_dir: PathBuf,
    /// Docker image for ARM64 architecture
    arm_optimizer: &'a str,
    /// Docker image for x86_64 architecture
    x86_optimizer: &'a str,
}

impl <'a> BuilderConfig <'a> {
    pub fn new(
        artifacts_dir: PathBuf,
        contracts_dir: PathBuf,
        arm_optimizer: &'a str,
        x86_optimizer: &'a str,
    ) -> Self {
        Self {
            artifacts_dir,
            contracts_dir,
            arm_optimizer,
            x86_optimizer,
        }
    }

    pub fn new_with_builder_deafaults(
        artifacts_dir: PathBuf,
        contracts_dir: PathBuf,
    ) -> Self {
        Self {
            artifacts_dir,
            contracts_dir,
            arm_optimizer: DEFAULT_ARM_OPTIMIZER,
            x86_optimizer: DEFAULT_X86_OPTIMIZER,
        }
    }
}

#[derive(Debug)]
pub struct ContractBuilder<'a> {
    /// Docker manager
    docker: Docker,
    /// Builder config
    config: BuilderConfig<'a>,
}

impl <'a> ContractBuilder <'a> {
    pub fn new(docker: Docker, config: BuilderConfig<'a>) -> Self {
        Self { docker, config }
    }

    /// Build project with architecture detection and containerized optimization
    pub fn build(&self) -> Result<(), Error> {
        let target_arch = self.detect_architecture()?;
        let optimizer = self.select_optimizer(&target_arch)?;
        let cache_name = Self::sanitize_cache_name(&self.config.contracts_dir)?;
        info!(
            arch = %target_arch,
            optimizer = %optimizer,
            path = %self.config.contracts_dir.display(),
            "Starting Docker build"
        );

        let output = self.run_docker_build(&optimizer, &cache_name)?;

        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            return Err(Error::DockerBuildFailure(format!(
                "Docker build failed (exit code: {}): {}",
                output.status.code().unwrap_or(-1),
                error_msg
            )));
        }

        debug!("Docker build completed successfully");
        Ok(())
    }

    fn detect_architecture(&self) -> Result<String, Error> {
        std::env::var("CARGO_CFG_TARGET_ARCH").map_err(|e| {
            Error::ArchitectureDetectionFailure(e.to_string())
        })
    }

    fn select_optimizer(&self, target_arch: &str) -> Result<&str, Error> {
        match target_arch {
            "aarch64" | "arm" => Ok(self.config.arm_optimizer),
            "x86_64" => Ok(self.config.x86_optimizer),
            other => Err(Error::DockerBuildFailure(format!(
                "Unsupported architecture for Docker build: {}",
                other
            ))),
        }
    }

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
                Error::DockerBuildFailure(format!("Invalid build directory name: {}", path.display()))
            })
    }

    fn run_docker_build(
        &self,
        optimizer: &str,
        cache_name: &str,
    ) -> Result<Output, Error> {
        let code_mount = format!("{}:/code", self.config.contracts_dir.to_str().unwrap());
        let cache_mount = format!(
            "type=volume,source={}_cache,target=/code/target",
            cache_name
        );

        Command::new("docker")
            .args([
                "run",
                "--rm",
                "-v",
                &code_mount,
                "--mount",
                &cache_mount,
                "--mount",
                "type=volume,source=registry_cache,target=/usr/local/cargo/registry",
                optimizer,
            ])
            .output()
            .map_err(|e| Error::DockerBuildFailure(format!("Docker command execution failed: {}", e)))
    }
}
