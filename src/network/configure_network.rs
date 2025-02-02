use super::LocalNetworkManager;
use std::fs;
use std::path::Path;
use std::process::Command;
use tracing;

impl LocalNetworkManager {
    async fn init_node(&self, node_moniker: &str) -> std::io::Result<()> {
        tracing::info!("Initializing {}", node_moniker);

        self.docker_run(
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

        Ok(())
    }

    pub async fn configure_network(&self) -> std::io::Result<()> {
        // Remove previous config and create new directory
        if self.network_config_dir.exists() {
            fs::remove_dir_all(&self.network_config_dir)?;
        }
        fs::create_dir_all(&self.network_config_dir)?;

        // Initialize temporary node
        let tmp_node_moniker = "tmp";
        self.init_node(tmp_node_moniker).await?;

        // Get node-0 ID for persistent peers
        let node_0_id = String::from_utf8(
            self.docker_run("node-0", &["cometbft", "show-node-id"])
                .await?
                .into_bytes(),
        )
        .unwrap()
        .trim()
        .to_string();

        // Initialize and configure validator nodes
        for i in 0..self.validators_count {
            let node_moniker = format!("node-{}", i);
            let node_home = self.network_config_dir.join(&node_moniker);

            self.init_node(&node_moniker).await?;

            // Get validator address and presentation
            let validator_address = String::from_utf8(
                self.docker_run(&node_moniker, &["cometbft", "show-address"])
                    .await?
                    .into_bytes(),
            )
            .unwrap()
            .trim()
            .to_string();

            // Add validator presentation
            let presentation = self.get_validator_presentation(&validator_address)?;
            tracing::debug!("Presentation for {}: {}", validator_address, presentation);

            self.docker_run(&node_moniker, &["vp", "add", &presentation])
                .await?;

            // Copy genesis and configure node
            self.docker_run("tmp", &["config", "export"]).await?;
            fs::copy(
                self.network_config_dir.join("config/genesis.json"),
                node_home.join("config/genesis.json"),
            )?;

            self.configure_node(i).await?;
            self.setup_validator(&node_moniker, i).await?;

            // Update tmp node with latest genesis
            self.docker_run("tmp", &["config", "import"]).await?;

            // Copy gentx files
            let src_gentx = node_home.join("config/gentx");
            let dst_gentx = self.network_config_dir.join("config/gentx");
            fs::create_dir_all(&dst_gentx)?;
            for entry in fs::read_dir(src_gentx)? {
                let entry = entry?;
                fs::copy(entry.path(), dst_gentx.join(entry.file_name()))?;
            }

            // Configure persistent peers
            self.update_persistent_peers(&node_home, &node_0_id)?;
        }

        // Add genesis accounts for Oversight Committee Group
        self.fund_oversight_committee_accounts("tmp").await?;

        // Collect and validate gentxs
        self.docker_run("tmp", &["genesis", "collect-gentxs"])
            .await?;

        self.docker_run("tmp", &["genesis", "validate-genesis"])
            .await?;

        // Distribute final genesis to all nodes
        for i in 0..self.validators_count {
            let node_moniker = format!("node-{}", i);
            self.docker_run(&node_moniker, &["config", "import"])
                .await?;
        }

        Ok(())
    }

    fn get_validator_presentation(&self, validator_address: &str) -> std::io::Result<String> {
        let output = Command::new("./ask_for_vp.sh")
            .args([validator_address, "VC_API_REST"])
            .output()?;
        Ok(String::from_utf8(output.stdout).unwrap().trim().to_string())
    }

    async fn configure_node(&self, index: usize) -> std::io::Result<()> {
        let node_moniker = format!("node-{}", index);
        self.docker_run(
            &node_moniker,
            &["config", "set", "client", "chain-id", &self.chain_id],
        )
        .await?;

        self.docker_run(
            &node_moniker,
            &["config", "set", "client", "keyring-backend", "test"],
        )
        .await?;

        Ok(())
    }

    async fn setup_validator(&self, node_moniker: &str, index: usize) -> std::io::Result<()> {
        let validator_key = format!("validator-{}", index);

        // Add validator key
        self.docker_run(
            node_moniker,
            &["keys", "add", &validator_key, "--keyring-backend", "test"],
        )
        .await?;

        // Add genesis account
        self.docker_run(
            node_moniker,
            &[
                "genesis",
                "add-genesis-account",
                &validator_key,
                "10000000udt",
                "--keyring-backend",
                "test",
            ],
        )
        .await?;

        // Generate gentx
        let node_id = String::from_utf8(
            self.docker_run(node_moniker, &["cometbft", "show-node-id"])
                .await?
                .into_bytes(),
        )
        .unwrap()
        .trim()
        .to_string();

        let val_pubkey = String::from_utf8(
            self.docker_run(node_moniker, &["cometbft", "show-validator"])
                .await?
                .into_bytes(),
        )
        .unwrap()
        .trim()
        .to_string();

        self.docker_run(
            node_moniker,
            &[
                "genesis",
                "gentx",
                &validator_key,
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

    async fn fund_oversight_committee_accounts(&self, node_moniker: &str) -> std::io::Result<()> {
        tracing::info!("Funding Oversight Committee Group members");

        let accounts = [
            "dchain1gsm8svmlvfu9txzu2ch03jm0m6ry4m4dj95mxm",
            "dchain1m43v0x5vxq7sv2ak970c4at9k0490faws3a342",
            "dchain1xxumxd2w5cw6m2y6jz60g0wkj7a0zmgvq72l7n",
        ];

        for account in accounts {
            self.docker_run(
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
