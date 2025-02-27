use super::LocalNetworkManager;
use crate::errors::Error;
use bollard::container::{Config as ContainerConfig, CreateContainerOptions};
use bollard_stubs::models::{HealthConfig, HealthStatusEnum};
use futures::StreamExt;

impl LocalNetworkManager {
    /// This is a one off execution of a D-Chain node
    pub async fn run_node_docker(&self, node_moniker: &str, cmd: &[&str]) -> Result<String, Error> {
        tracing::info!("run_node_docker: dchain {:?}", cmd);

        // Ensure node home is aboslute Path
        let home_dir = self.network_config_path.join(node_moniker);
        tracing::info!("mounting:{:?}", home_dir);

        // add binary name to cmd
        let full_cmd = cmd.iter().map(|s| s.to_string()).collect::<Vec<String>>();

        // Create the directory with proper permissions before mounting
        std::fs::create_dir_all(&home_dir)?;

        // Use the absolute path for both host and container mount points
        let binds = vec![format!("{}:/home/dchain", home_dir.to_string_lossy())];

        let container = self
            .docker_conn
            .create_container(
                None::<CreateContainerOptions<String>>,
                ContainerConfig::<String> {
                    image: Some(self.node_image.to_string()),
                    cmd: Some(full_cmd),
                    user: Some("1000:1000".to_string()), // Run as non-root user
                    host_config: Some(bollard::service::HostConfig {
                        binds: Some(binds),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await?;

        self.docker_conn
            .start_container::<String>(&container.id, None)
            .await?;

        let mut wait_stream = self
            .docker_conn
            .wait_container::<String>(&container.id, None);

        let mut logs = self.docker_conn.logs::<String>(
            &container.id,
            Some(bollard::container::LogsOptions {
                stdout: true,
                stderr: true,
                follow: true,
                ..Default::default()
            }),
        );

        let mut logs_str = String::new();
        while let Some(chunk) = logs.next().await {
            let res = chunk?;
            logs_str.push_str(&res.to_string());
        }

        // Wait for container to finish and check exit code
        let wait_result = wait_stream.next().await;

        // Store logs for both success and error cases
        tracing::debug!("Container logs:\n{}", logs_str);

        // Check container exit status
        match wait_result {
            Some(Ok(output)) => {
                if output.status_code != 0 {
                    // Remove container before returning error
                    let _ = self.docker_conn.remove_container(&container.id, None).await;

                    return Err(Error::ContainerExitNonZeroCode(
                        output.status_code,
                        cmd.join(" "),
                        logs_str,
                    ));
                }
            }
            Some(Err(e)) => {
                // Remove container before returning error
                self.docker_conn
                    .remove_container(&container.id, None)
                    .await?;
                return Err(Error::ContainerExitError(e.to_string()));
            }
            None => {
                // Remove container before returning error
                self.docker_conn
                    .remove_container(&container.id, None)
                    .await?;
            }
        }

        // Remove container after successful execution
        self.docker_conn
            .remove_container(&container.id, None)
            .await?;

        Ok(logs_str)
    }

    /// Run docker containers to start the local network with the configurations
    pub async fn start_network_docker(&self) -> Result<(), Error> {
        // Create network if it doesn't exist
        let network_name = "dchain_network";
        match self
            .docker_conn
            .create_network(bollard::network::CreateNetworkOptions {
                name: network_name,
                ..Default::default()
            })
            .await
        {
            Ok(_) => tracing::info!("Created docker network {}", network_name),
            Err(e) if e.to_string().contains("already exists") => {
                tracing::info!("Network {} already exists", network_name);
            }
            Err(e) => return Err(Error::DockerNetwork(e.to_string())),
        }

        // Start validator nodes
        for i in 0..self.validators_count {
            let container_name = format!("validator-{}", i);
            let node_moniker = format!("node-{}", i);
            let port_offset = i * 100;
            let home_dir = self.network_config_path.join(&node_moniker);
            let binds = vec![format!("{}:/home/dchain", home_dir.to_str().unwrap())];

            // Port mappings
            let ports = vec![
                (26656 + port_offset, 26656), // P2P
                (26657 + port_offset, 26657), // RPC
                (1317 + port_offset, 1317),   // API
                (9090 + port_offset, 9090),   // gRPC
                (9091 + port_offset, 9091),   // gRPC-web
            ];

            let mut port_map = bollard::service::PortMap::new();
            let mut exposed_ports = std::collections::HashMap::new();

            for (host_port, container_port) in ports {
                let port_key = format!("{}/tcp", container_port);
                let empty = std::collections::HashMap::new();

                // Set up port bindings (host -> container mapping)
                port_map.insert(
                    port_key.clone(),
                    Some(vec![bollard::service::PortBinding {
                        host_ip: Some("".to_string()),
                        host_port: Some(host_port.to_string()),
                    }]),
                );

                // Expose the container ports
                exposed_ports.insert(port_key, empty);
            }

            let healthcheck = HealthConfig {
                test: Some(vec![
                    "CMD".to_string(),
                    "curl".to_string(),
                    "-f".to_string(),
                    "http://localhost:26657/status".to_string(),
                ]),
                interval: Some(5_000_000_000), // 5 seconds in nanoseconds
                timeout: Some(3_000_000_000),  // 3 seconds in nanoseconds
                retries: Some(10),
                start_period: Some(10_000_000_000), // 10 seconds in nanoseconds
                start_interval: None,
            };

            let host_config = bollard::service::HostConfig {
                port_bindings: Some(port_map),
                binds: Some(binds),
                network_mode: Some(network_name.to_string()),
                ..Default::default()
            };

            let container = self
                .docker_conn
                .create_container(
                    Some(CreateContainerOptions::<String> {
                        name: container_name,
                        ..Default::default()
                    }),
                    ContainerConfig {
                        image: Some(self.node_image.to_string()),
                        // Potentially need to bind more to 0.0.0.0 for outside world
                        cmd: Some(vec![
                            "start".to_string(),
                            "--rpc.laddr".to_string(),
                            "tcp://0.0.0.0:26657".to_string(),
                        ]),
                        healthcheck: Some(healthcheck),
                        exposed_ports: Some(exposed_ports),
                        host_config: Some(host_config),
                        ..Default::default()
                    },
                )
                .await?;

            self.docker_conn
                .start_container::<String>(&container.id, None)
                .await?;
            tracing::info!("Started validator-{}", i);
        }

        // Wait for all validators to be healthy
        loop {
            let mut all_healthy = true;

            for i in 0..self.validators_count {
                let container_name = format!("validator-{}", i);
                match self
                    .docker_conn
                    .inspect_container(&container_name, None)
                    .await
                {
                    Ok(info) => {
                        let is_healthy = info
                            .state
                            .and_then(|state| state.health)
                            .and_then(|health| health.status)
                            == Some(HealthStatusEnum::HEALTHY);

                        if !is_healthy {
                            all_healthy = false;
                            tracing::debug!("Validator {} is not yet healthy", i);
                        }
                    }
                    Err(e) => {
                        return Err(Error::DockerInspect(format!(
                            "Failed to inspect container {}: {}",
                            container_name, e
                        )));
                    }
                }
            }

            if all_healthy {
                tracing::info!("All validators are healthy");
                break;
            }

            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }

        tracing::info!("Starting setup container");

        // Start oc-setup container after validators are running and healthy
        let oc_setup_container = self
            .docker_conn
            .create_container(
                Some(CreateContainerOptions {
                    name: "oc-setup",
                    ..Default::default()
                }),
                ContainerConfig {
                    image: Some(self.node_image.to_string()),
                    entrypoint: Some(vec!["oversight-committee-setup.sh".to_string()]),
                    env: Some(vec![
                        format!("ENV_CHAIN_ID={}", self.chain_id),
                        format!("ENV_RPC_URL={}", "tcp://validator-0".to_string()),
                        format!("ENV_RPC_PORT={}", "26657".to_string()),
                        format!(
                            "ENV_GROUP_CREATOR_MNEMONIC={}",
                            super::DEFAULT_GROUP_CREATOR_MNEMONIC
                        ),
                        format!(
                            "ENV_GROUP_CREATOR_NAME={}",
                            super::DEFAULT_GROUP_CREATOR_NAME
                        ),
                        format!("ENV_GOV_CONFIG_DIR={}", "/data/exports/gov-config/devnet"),
                    ]),
                    host_config: Some(bollard::service::HostConfig {
                        network_mode: Some(network_name.to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await?;

        self.docker_conn
            .start_container::<String>(&oc_setup_container.id, None)
            .await?;

        // Wait for setup container to finish
        let mut wait_stream = self
            .docker_conn
            .wait_container::<String>(&oc_setup_container.id, None);

        if let Some(Ok(output)) = wait_stream.next().await {
            if output.status_code != 0 {
                return Err(Error::ContainerExitNonZeroCode(
                    output.status_code,
                    "oc-setup".to_string(),
                    "Setup failed".to_string(),
                ));
            }
        }

        // Remove setup container after completion
        self.docker_conn
            .remove_container(&oc_setup_container.id, None)
            .await?;

        Ok(())
    }
}
