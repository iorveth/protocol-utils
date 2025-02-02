// Network config
// - spinning up the network
// - getting vc / vp files from apis
// - adding key to docker container
// - setup OC
// - run small number of tests (querying contracts, creating an abstract-account)
pub mod configure_network;
mod docker;
use bollard::Docker;
use futures::StreamExt;
use std::{collections::HashMap, env, include_str, path::PathBuf};

use crate::vc_api::VcApi;

pub struct LocalNetworkManager {
    pub chain_id: String,
    validators_count: usize,
    pub vc_api: VcApi,
    pub docker_compose_file_path: PathBuf,
    pub docker_conn: Docker,
    pub network_config_path: PathBuf,
    pub node_image: String,
}

impl LocalNetworkManager {
    const DOCKER_COMPOSE_TEMPLATE: &'static str = include_str!("./dockerassets/docker-compose.yml");
    const DEFAULT_DCHAIN_IAMGE: &'static str = "ghcr.io/d-foundation/protocol:production-latest";

    pub fn new(
        chain_id: &str,
        network_config_dir: &str,
        vc_api: VcApi,
        docker_compose_file_path: Option<&str>,
        node_image: Option<&str>,
    ) -> Self {
        // Write the docker-compose file to disk if it doesn't exist
        let docker_compose_file_path = PathBuf::from(
            docker_compose_file_path
                .map(|s| s.to_string())
                .unwrap_or("docker-compose.yml".to_string()),
        );

        if !docker_compose_file_path.exists() {
            std::fs::write(&docker_compose_file_path, Self::DOCKER_COMPOSE_TEMPLATE)
                .expect("Failed to write docker-compose.yml");
        }

        // Use default image if none provided
        let node_image = node_image
            .map(|s| s.to_string())
            .unwrap_or(Self::DEFAULT_DCHAIN_IAMGE.to_string());

        // Initialize Docker client
        let client_docker =
            Docker::connect_with_unix_defaults().expect("Failed to connect to Docker daemon");

        let network_config_dir = env::current_dir().unwrap().join(network_config_dir);

        Self {
            chain_id: chain_id.to_string(),
            network_config_path: network_config_dir,
            validators_count: 4,
            vc_api,
            docker_compose_file_path,
            docker_conn: client_docker,
            node_image: node_image.to_string(),
        }
    }

    pub async fn check_or_get_default_image(&self) -> Result<(), Box<dyn std::error::Error>> {
        // Check if image exists locally
        //
        let mut filter = HashMap::new();
        filter.insert("reference", vec![self.node_image.as_str()]);

        let image = self
            .docker_conn
            .list_images(Some(bollard::image::ListImagesOptions {
                all: true,
                filters: filter,
                ..Default::default()
            }))
            .await?;

        if image.is_empty() {
            // Pull image if it doesn't exist
            let mut pull_stream = self.docker_conn.create_image(
                Some(bollard::image::CreateImageOptions {
                    from_image: self.node_image.as_str(),
                    ..Default::default()
                }),
                None,
                None,
            );

            while let Some(next) = pull_stream.next().await {
                let info = next?;
                if let Some(progress) = info.progress_detail {
                    tracing::debug!(?progress, "Image pull progress.");
                }
            }
        } else {
            tracing::info!("Image {} already exists locally.", self.node_image);
        }
        Ok(())
    }
}
