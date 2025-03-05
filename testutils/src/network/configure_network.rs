use super::{LocalNetworkManager, DEFAULT_VALIDATOR_TEMPLATE_ID};
use crate::errors::Error;
use utils::vc_api::attributes::AttributeType;

use utils::vc_api::{
    attributes::DynamicCredentialAttributes,
    credential::{CredentialValue, IssueCredentialRequest},
    presentation::CreatePresentationRequest,
    template::{AttributeConfig, CreateTemplateRequest, Template},
};

use std::{fs, path::Path};
use tracing;

impl LocalNetworkManager {
    async fn init_node(&self, node_moniker: &str) -> Result<(), Error> {
        tracing::info!("Initializing {}", node_moniker);

        let result = self
            .run_node_docker(
                node_moniker,
                &[
                    "init",
                    node_moniker,
                    "--chain-id",
                    &self.chain_id,
                    "--default-denom",
                    "udt",
                ],
            )
            .await?;

        tracing::info!("Init Node Result: {}", result);

        Ok(())
    }

    pub async fn configure_network(&self) -> Result<(), Error> {
        // Remove previous config and create new directory
        if self.network_config_path.exists() {
            fs::remove_dir_all(&self.network_config_path)?;
        }
        fs::create_dir_all(&self.network_config_path)?;

        // Initialize temporary node which will create a network_config_path/tmp/ dir
        let tmp_node_moniker = "tmp";
        self.init_node(tmp_node_moniker).await?;

        // Get node-0 ID for persistent peers
        let mut node_0_id = String::new();

        // Initialize and configure validator nodes
        for i in 0..self.validators_count {
            let node_moniker = format!("node-{}", i);
            let home_dir = self.network_config_path.join(&node_moniker);
            let node_home = home_dir.join(".dchain");

            self.init_node(&node_moniker).await?;

            if i == 0 {
                node_0_id = String::from_utf8(
                    self.run_node_docker(&node_moniker, &["cometbft", "show-node-id"])
                        .await?
                        .into_bytes(),
                )
                .unwrap()
                .trim()
                .to_string();
            }

            // Get validator address and presentation
            let validator_address = String::from_utf8(
                self.run_node_docker(&node_moniker, &["cometbft", "show-address"])
                    .await?
                    .into_bytes(),
            )
            .unwrap()
            .trim()
            .to_string();
            tracing::info!(
                "Validator address for {}: {}",
                node_moniker,
                validator_address
            );

            // Add validator presentation
            let presentation = self
                .get_validator_presentation(&validator_address, i as u64)
                .await?;

            tracing::debug!("Presentation for {}: {}", validator_address, presentation);

            self.run_node_docker(&node_moniker, &["vp", "add", &presentation])
                .await?;

            // Copy genesis and accumulate gentx
            let from_path = self.network_config_path.join("tmp/.dchain/config");
            let to_path = node_home.join("config");
            fs::copy(
                self.network_config_path
                    .join("tmp/.dchain/config/genesis.json"),
                node_home.join("config/genesis.json"),
            )?;

            tracing::info!(
                "Copied genesis and gentx files from {:?} to {:?}\n",
                from_path,
                to_path
            );

            self.configure_node(i).await?;
            self.validator_create_genesis_acc_and_tx(&node_moniker)
                .await?;

            // Copy gentx files
            let src_gentx = node_home.join("config/gentx");
            let dst_gentx = self.network_config_path.join("tmp/.dchain/config/gentx");
            fs::create_dir_all(&dst_gentx)?;
            for entry in fs::read_dir(&src_gentx)? {
                let entry = entry?;
                fs::copy(entry.path(), dst_gentx.join(entry.file_name()))?;
                tracing::info!(
                    "Copied gentx file: from {}/{:?} to {} ",
                    src_gentx.display(),
                    entry.path(),
                    dst_gentx.display()
                );
            }

            // Copy Genesis file (updated with genesis accounts)
            let from_path = node_home.join("config/genesis.json");
            let to_path = self
                .network_config_path
                .join("tmp/.dchain/config/genesis.json");
            fs::copy(&from_path, &to_path)?;

            tracing::info!(
                "Copied accum genesis file from {:?} to {:?}\n",
                from_path,
                to_path
            );

            // Configure persistent peers
            self.update_persistent_peers(&node_home, &node_0_id)?;
        }

        // Add genesis accounts for Oversight Committee Group
        self.fund_oversight_committee_accounts(tmp_node_moniker)
            .await?;

        // Collect and validate gentxs
        self.run_node_docker(tmp_node_moniker, &["genesis", "collect-gentxs"])
            .await?;

        self.run_node_docker(tmp_node_moniker, &["genesis", "validate-genesis"])
            .await?;

        // Distribute final genesis to all nodes
        for i in 0..self.validators_count {
            let node_moniker = format!("node-{}", i);
            let node_home = self.network_config_path.join(node_moniker);

            let from = self
                .network_config_path
                .join("tmp/.dchain/config/genesis.json");
            let to = node_home.join(".dchain/config/genesis.json");
            fs::copy(&from, &to)?;

            tracing::info!("distrubuted the genesis from {:?} to {:?}\n", from, to);
        }

        Ok(())
    }

    async fn get_validator_presentation(
        &self,
        validator_address: &str,
        idx: u64,
    ) -> std::io::Result<String> {
        // Issue credential
        let mut attributes = DynamicCredentialAttributes::new();
        attributes.add_attribute("validator", CredentialValue::string(validator_address));
        attributes.add_attribute("idx", CredentialValue::number(idx));

        let template_id = self
            .validator_template_id
            .clone()
            .unwrap_or(DEFAULT_VALIDATOR_TEMPLATE_ID.to_string());

        let credential_request = IssueCredentialRequest {
            template_id,
            attributes,
        };

        println!("Credential request: {:?}", credential_request);

        let credential = self
            .vc_api
            .issue_credential(&credential_request)
            .await
            .map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to issue credential: {}", e),
                )
            })?;

        // Create presentation
        let mut claims = DynamicCredentialAttributes::new();
        claims.add_attribute("validator", CredentialValue::string(validator_address));
        claims.add_attribute("idx", CredentialValue::number(idx));

        let presentation_request = CreatePresentationRequest {
            credential: credential.as_str().to_string(),
            claims_to_disclose: claims,
        };

        let presentation = self
            .vc_api
            .create_presentation(&presentation_request)
            .await
            .map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to create presentation: {}", e),
                )
            })?;

        Ok(presentation.presentation)
    }

    // TODO: not sure if we need this
    #[allow(dead_code)]
    pub(crate) async fn create_validator_template(&mut self) -> std::io::Result<Template> {
        let attribute = AttributeConfig::new(
            "validator",
            "Validator address",
            AttributeType::String,
            false,
        );

        let create_template_request = CreateTemplateRequest::new(
            "default".to_string(),
            "DCHAIN".to_string(),
            "Template for running dchain network".to_string(),
            "did:cheqd:testnet".to_string(),
            "ValidatorDocument".to_string(),
            vec![attribute],
        );

        let template = self
            .vc_api
            .create_template(create_template_request)
            .await
            .map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to create template: {}", e),
                )
            })?;

        self.validator_template_id = Some(template.get_id().to_owned());
        Ok(template)
    }

    async fn configure_node(&self, index: usize) -> Result<(), Error> {
        let node_moniker = format!("node-{}", index);
        self.run_node_docker(
            &node_moniker,
            &["config", "set", "client", "chain-id", &self.chain_id],
        )
        .await?;

        self.run_node_docker(
            &node_moniker,
            &["config", "set", "client", "keyring-backend", "test"],
        )
        .await?;

        Ok(())
    }

    async fn validator_create_genesis_acc_and_tx(&self, node_moniker: &str) -> Result<(), Error> {
        // Add validator key
        self.run_node_docker(
            node_moniker,
            &["keys", "add", node_moniker, "--keyring-backend", "test"],
        )
        .await?;

        // Add genesis account
        self.run_node_docker(
            node_moniker,
            &[
                "genesis",
                "add-genesis-account",
                node_moniker,
                "10000000udt",
                "--keyring-backend",
                "test",
            ],
        )
        .await?;

        // Generate gentx
        let node_id = String::from_utf8(
            self.run_node_docker(node_moniker, &["cometbft", "show-node-id"])
                .await?
                .into_bytes(),
        )
        .unwrap()
        .trim()
        .to_string();

        let val_pubkey = String::from_utf8(
            self.run_node_docker(node_moniker, &["cometbft", "show-validator"])
                .await?
                .into_bytes(),
        )
        .unwrap()
        .trim()
        .to_string();

        self.run_node_docker(
            node_moniker,
            &[
                "genesis",
                "gentx",
                node_moniker,
                "10000000udt",
                "--chain-id",
                &self.chain_id,
                "--node-id",
                &node_id,
                "--pubkey",
                &val_pubkey,
                "--keyring-backend",
                "test",
            ],
        )
        .await?;

        Ok(())
    }

    fn update_persistent_peers(&self, node_home: &Path, node_0_id: &str) -> std::io::Result<()> {
        // This is a simplified version - you might want to use a proper TOML parser
        let config_path = node_home.join("config/config.toml");
        let config_content = fs::read_to_string(&config_path)?;
        let new_content = config_content.replace(
            "persistent_peers = \"\"",
            &format!("persistent_peers = \"{node_0_id}@validator-0:26656\""),
        );
        fs::write(config_path, new_content)?;
        Ok(())
    }

    async fn fund_oversight_committee_accounts(&self, node_moniker: &str) -> Result<(), Error> {
        tracing::info!("Funding Oversight Committee Group members");

        let accounts = [
            "dchain1gsm8svmlvfu9txzu2ch03jm0m6ry4m4dj95mxm",
            "dchain1m43v0x5vxq7sv2ak970c4at9k0490faws3a342",
            "dchain1xxumxd2w5cw6m2y6jz60g0wkj7a0zmgvq72l7n",
        ];

        for account in accounts {
            self.run_node_docker(
                node_moniker,
                &[
                    "genesis",
                    "add-genesis-account",
                    account,
                    "10000000udt",
                    "--keyring-backend",
                    "test",
                ],
            )
            .await?;
        }

        Ok(())
    }
}
