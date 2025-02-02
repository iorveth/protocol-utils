use super::LocalNetworkManager;
use std::fs;
use std::path::Path;
use tracing;

impl LocalNetworkManager {
    async fn init_node(&self, node_moniker: &str) -> std::io::Result<()> {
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

    pub async fn configure_network(&self) -> std::io::Result<()> {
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
            let node_home = self.network_config_path.join(&node_moniker);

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

            //// Add validator presentation
            //let presentation = self.get_validator_presentation(&validator_address)?;
            //tracing::debug!("Presentation for {}: {}", validator_address, presentation);

            //self.run_node_docker(&node_moniker, &["vp", "add", &presentation])
            //    .await?;

            // Copy genesis and accumulate gentx
            let from_path = self.network_config_path.join("tmp/.dchain/config");
            let to_path = node_home.join(".dchain/config");
            fs::copy(
                self.network_config_path
                    .join("tmp/.dchain/config/genesis.json"),
                node_home.join(".dchain/config/genesis.json"),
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
            let src_gentx = node_home.join(".dchain/config/gentx");
            let dst_gentx = self.network_config_path.join("tmp/.dchain/config/gentx");
            fs::create_dir_all(&dst_gentx)?;
            for entry in fs::read_dir(src_gentx)? {
                let entry = entry?;
                fs::copy(entry.path(), dst_gentx.join(entry.file_name()))?;
                tracing::info!("Copied gentx file: {:?}", entry.path());
            }
            // Copy Genesis file (updated with genesis accounts)
            fs::copy(
                node_home.join(".dchain/config/genesis.json"),
                self.network_config_path
                    .join("tmp/.dchain/config/genesis.json"),
            )?;

            tracing::info!(
                "Copied accum genesis and gentx files from {:?} to {:?}\n",
                from_path,
                to_path
            );

            // Configure persistent peers
            self.update_persistent_peers(&node_home, &node_0_id)?;
        }

        // Add genesis accounts for Oversight Committee Group
        self.fund_oversight_committee_accounts("tmp").await?;

        // Collect and validate gentxs
        self.run_node_docker("tmp", &["genesis", "collect-gentxs"])
            .await?;

        self.run_node_docker("tmp", &["genesis", "validate-genesis"])
            .await?;

        // Distribute final genesis to all nodes
        for i in 0..self.validators_count {
            let node_moniker = format!("node-{}", i);
            let node_home = self.network_config_path.join(node_moniker);
            fs::copy(
                node_home.join(".dchain/config/genesis.json"),
                self.network_config_path
                    .join("tmp/.dchain/config/genesis.json"),
            )?;
        }

        Ok(())
    }

    // TODO: impl with vcAPI
    //fn get_validator_presentation(&self, validator_address: &str) -> std::io::Result<String> {
    //    let output = Command::new("./ask_for_vp.sh")
    //        .args([validator_address, "VC_API_REST"])
    //        .output()?;
    //    Ok(String::from_utf8(output.stdout).unwrap().trim().to_string())
    //}

    async fn configure_node(&self, index: usize) -> std::io::Result<()> {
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

    async fn validator_create_genesis_acc_and_tx(&self, node_moniker: &str) -> std::io::Result<()> {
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
        let config_path = node_home.join(".dchain/config/config.toml");
        let config_content = fs::read_to_string(&config_path)?;
        let new_content = config_content.replace(
            "persistent_peers = \"\"",
            &format!("persistent_peers = \"{node_0_id}@validator-0:26656\""),
        );
        fs::write(config_path, new_content)?;
        Ok(())
    }

    async fn fund_oversight_committee_accounts(&self, node_moniker: &str) -> std::io::Result<()> {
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
