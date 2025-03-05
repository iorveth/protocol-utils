use super::NETWORK_CONFIG_FILES_PATH;
use std::env;
use std::path::PathBuf;

use crate::{
    cli::{
        client::{ChainClient, ChainConfig, OutputFormat},
        keyring::KeyManager,
        query::QueryClient,
        tx::TxClient,
    },
    errors::NetworkEnvironmentError,
    network::LocalNetworkManager,
};

use utils::contract_builder::{BuilderConfig, ContractBuilder};
use utils::vc_api::{VcApi, VcApiConfig};

type Alias<'a> = &'a str;
type Mnemonic<'a> = &'a str;
type ArtifactsDir = PathBuf;

#[derive(Debug, Clone)]
pub struct LocalNetwork<'a> {
    pub validator_num: usize,
    // if not specified: default dchain image
    pub node_image: Option<&'a str>,
}

/// Network type for tests
#[derive(Debug, Clone)]
pub enum NetworkType<'a> {
    /// Local network for development and testing
    Local(LocalNetwork<'a>),
    /// Remote network for integration testing
    Remote,
}

/// Environment container to hold owned resources for testing
#[derive(Debug)]
pub struct NetworkEnvironment {
    chain_client: ChainClient,
    vc_api: VcApi,
    key_manager: KeyManager,
}

impl NetworkEnvironment {
    /// Creates a new transaction client for interacting with the blockchain
    pub fn tx_client(&self) -> TxClient {
        TxClient::new(&self.chain_client, &self.key_manager)
    }

    /// Creates a new query client for reading blockchain state
    pub fn query_client(&self) -> QueryClient {
        QueryClient::new(&self.chain_client)
    }

    /// Returns a reference to the VC API client
    pub fn vc_api(&self) -> &VcApi {
        &self.vc_api
    }

    /// Returns a reference to the key manager
    pub fn key_manager(&self) -> &KeyManager {
        &self.key_manager
    }
}

/// Builder for configuring and creating a TestEnvironment
#[derive(Debug)]
pub struct NetworkEnvironmentBuilder<'a> {
    network_type: NetworkType<'a>,
    with_contracts_build: Option<(Vec<PathBuf>, ArtifactsDir)>,
    rpc_url: &'a str,
    output_format: OutputFormat,
    client_node_image: Option<&'a str>,
    init_accounts: &'a [(Alias<'a>, Mnemonic<'a>)],
    chain_id: &'a str,
}

impl<'a> NetworkEnvironmentBuilder<'a> {
    /// Creates a new TestEnvironmentBuilder with default settings
    pub fn new(
        chain_id: &'a str,
        network_type: NetworkType<'a>,
        with_contracts_build: Option<(Vec<PathBuf>, ArtifactsDir)>,
        rpc_url: &'a str,
        output_format: OutputFormat,
        client_node_image: Option<&'a str>,
        init_accounts: &'a [(Alias<'a>, Mnemonic<'a>)],
    ) -> Self {
        Self {
            network_type,
            chain_id,
            with_contracts_build,
            rpc_url,
            output_format,
            client_node_image,
            init_accounts,
        }
    }

    /// Enables contract building during environment setup
    pub fn with_contracts_build(mut self, contract_paths: (Vec<PathBuf>, ArtifactsDir)) -> Self {
        self.with_contracts_build = Some(contract_paths);
        self
    }

    /// Sets up the test environment with the specified configuration
    ///
    /// # Arguments
    ///
    /// * `network_type` - The type of network to use (Local or Remote)
    /// * `artifacts_dir` - Directory where build artifacts will be stored
    /// * `with_contracts_build` - Whether to build contracts during setup
    ///
    /// # Returns
    ///
    /// Returns a Result containing the configured TestEnvironment or an EnvironmentError
    pub async fn build(self) -> Result<NetworkEnvironment, NetworkEnvironmentError> {
        // Setup VC API
        let vc_api_config = VcApiConfig::new_with_default_vc_api_rest_url();
        let vc_api = VcApi::new(vc_api_config);

        // Handle contract building and network setup
        if let Some(with_contracts_build) = self.with_contracts_build {
            setup_contracts_and_network(
                self.chain_id,
                self.network_type,
                with_contracts_build,
                vc_api.clone(),
            )
            .await?;
        } else {
            // For remote network without contract build, we don't need to set up anything
            // as the network is already running
            if let NetworkType::Local(config) = self.network_type {
                setup_local_network(
                    self.chain_id,
                    vc_api.clone(),
                    config.validator_num,
                    config.node_image,
                )
                .await?;
            }
        }

        // Configure chain client
        let chain_config = ChainConfig::new(self.rpc_url, self.output_format, self.chain_id);
        let chain_client = ChainClient::new(chain_config, self.client_node_image);
        let mut key_manager = KeyManager::new_with_default_keyring_backend(None);

        // Configure key manager based on network type
        for account in self.init_accounts {
            key_manager.add_key(account.0.to_string(), account.1.to_string());
        }

        Ok(NetworkEnvironment {
            chain_client,
            vc_api,
            key_manager,
        })
    }
}

/// Sets up the local network environment
async fn setup_local_network(
    chain_id: &str,
    vc_api: VcApi,
    validator_num: usize,
    node_image: Option<&str>,
) -> Result<(), NetworkEnvironmentError> {
    let network_config_files_path = env::current_dir()?.join(NETWORK_CONFIG_FILES_PATH);
    let ln = LocalNetworkManager::new(
        chain_id,
        validator_num,
        None,
        vc_api,
        &network_config_files_path.to_string_lossy(),
        node_image,
    );

    ln.configure_network()
        .await
        .map_err(|e| NetworkEnvironmentError::NetworkSetup(e.to_string()))?;
    ln.start_network_docker()
        .await
        .map_err(|e| NetworkEnvironmentError::NetworkSetup(e.to_string()))?;

    Ok(())
}

/// Builds contracts and sets up the network environment
async fn setup_contracts_and_network(
    chain_id: &str,
    network_type: NetworkType<'_>,
    with_contracts_build: (Vec<PathBuf>, ArtifactsDir),
    vc_api: VcApi,
) -> Result<(), NetworkEnvironmentError> {
    let contract_builder_config =
        BuilderConfig::new_with_builder_defaults(with_contracts_build.0, with_contracts_build.1)
            .map_err(|e| NetworkEnvironmentError::Config(e.to_string()))?;
    let contract_builder = ContractBuilder::new(contract_builder_config)
        .map_err(|e| NetworkEnvironmentError::ContractBuild(e.to_string()))?;
    let build_future = contract_builder.build();

    match network_type {
        NetworkType::Local(config) => {
            let network_future =
                setup_local_network(chain_id, vc_api, config.validator_num, config.node_image);
            let (network_result, build_result) = tokio::join!(network_future, build_future);

            network_result?;
            build_result.map_err(|e| NetworkEnvironmentError::ContractBuild(e.to_string()))?;
        }
        NetworkType::Remote => {
            build_future
                .await
                .map_err(|e| NetworkEnvironmentError::ContractBuild(e.to_string()))?;
        }
    }

    Ok(())
}