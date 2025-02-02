use super::LocalNetworkManager;
use bollard::container::{Config as ContainerConfig, CreateContainerOptions};
use futures::StreamExt;

impl LocalNetworkManager {
    /// This is a one off execution of a D-Chain node
    pub async fn run_node_docker(
        &self,
        node_moniker: &str,
        cmd: &[&str],
    ) -> std::io::Result<String> {
        tracing::info!("run_node_docker");
        tracing::info!("cmd: {:?}", cmd);

        // Ensure node home is aboslute Path
        let node_home = self.network_config_path.join(node_moniker);

        // add binary name to cmd
        let full_cmd = cmd.iter().map(|s| s.to_string()).collect::<Vec<String>>();

        // Use the absolute path for both host and container mount points
        let binds = vec![format!("{}:/home/dchain", node_home.to_str().unwrap())];
        let container = self
            .docker_conn
            .create_container(
                None::<CreateContainerOptions<String>>,
                ContainerConfig::<String> {
                    image: Some(self.node_image.to_string()),
                    cmd: Some(full_cmd),
                    host_config: Some(bollard::service::HostConfig {
                        binds: Some(binds),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        self.docker_conn
            .start_container::<String>(&container.id, None)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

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
            let res = chunk.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            logs_str.push_str(&res.to_string());
        }

        // Wait for container to finish and check exit code
        while let Some(wait_output) = wait_stream.next().await {
            match wait_output {
                Ok(output) => {
                    if output.status_code != 0 {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::Other,
                            format!(
                                "Container exited with non-zero status code {}\nLogs:\n{}",
                                output.status_code, logs_str
                            ),
                        ));
                    }
                }
                Err(e) => return Err(std::io::Error::new(std::io::ErrorKind::Other, e)),
            }
        }

        self.docker_conn
            .remove_container(&container.id, None)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        Ok(logs_str)
    }
}
