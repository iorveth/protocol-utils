use super::LocalNetworkManager;
use bollard::container::{Config as ContainerConfig, CreateContainerOptions};
use futures::StreamExt;

impl LocalNetworkManager {
    pub async fn docker_run(&self, node_moniker: &str, cmd: &[&str]) -> std::io::Result<String> {
        let node_home = self.network_config_dir.join(node_moniker);
        let binds = vec![format!("/home/dchain:{}", node_home.to_str().unwrap())];
        let container = self
            .docker_conn
            .create_container(
                None::<CreateContainerOptions<String>>,
                ContainerConfig::<String> {
                    image: Some(self.node_image.to_string()),
                    cmd: Some(cmd.iter().map(|s| s.to_string()).collect::<Vec<String>>()),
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

        self.docker_conn
            .wait_container::<String>(&container.id, None);

        let mut logs = self.docker_conn.logs::<String>(
            &container.id,
            Some(bollard::container::LogsOptions {
                stdout: true,
                stderr: true,
                ..Default::default()
            }),
        );

        let mut logs_str = String::new();
        while let Some(chunk) = logs.next().await {
            let res = chunk.unwrap().to_string();
            tracing::info!("chunk: {}", res);
            logs_str.push_str(&res);
        }

        self.docker_conn
            .remove_container(&container.id, None)
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        Ok(logs_str)
    }
}
