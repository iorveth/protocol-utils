pub mod configure_network;
pub mod environment;

mod docker;
use utils::vc_api::VcApi;

use bollard::Docker;
use futures::StreamExt;
use std::{collections::HashMap, env, path::PathBuf};

const DEFAULT_VALIDATOR_TEMPLATE_ID: &str = "67a686669d9133aed677e12e";
const DEFAULT_DCHAIN_IMAGE: &str = "ghcr.io/d-foundation/protocol:production-latest";
const DEFAULT_GROUP_CREATOR_MNEMONIC: &str = "impact exist donkey then noise luxury grit master sight submit eye praise fringe behind combine drive leopard square minute portion today endless seek embark";
const DEFAULT_GROUP_CREATOR_NAME: &str = "oc_1";
pub const NETWORK_CONFIG_FILES_PATH: &str = "tmp_config";

pub struct LocalNetworkManager {
    pub chain_id: String,
    validators_count: usize,
    validator_template_id: Option<String>,
    pub vc_api: VcApi,
    pub docker_conn: Docker,
    pub network_config_path: PathBuf,
    pub node_image: String,
}

impl LocalNetworkManager {
    pub fn new(
        chain_id: &str,
        validators_count: usize,
        // Whether we should use a custom validator template
        // TODO: address this comment?
        validator_template_id: Option<String>,
        vc_api: VcApi,
        network_config_dir: &str,
        node_image: Option<&str>,
    ) -> Self {
        // Use default image if none provided
        let node_image = node_image
            .map(|s| s.to_string())
            .unwrap_or(DEFAULT_DCHAIN_IMAGE.to_string());

        // Initialize Docker client
        let client_docker =
            Docker::connect_with_unix_defaults().expect("Failed to connect to Docker daemon");

        let network_config_dir = env::current_dir().unwrap().join(network_config_dir);

        let validator_template_id = if let Some(validator_template_id) = validator_template_id {
            Some(validator_template_id)
        } else {
            Some(DEFAULT_VALIDATOR_TEMPLATE_ID.to_string())
        };

        Self {
            chain_id: chain_id.to_string(),
            network_config_path: network_config_dir,
            validators_count,
            validator_template_id,
            vc_api,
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
