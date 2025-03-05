#[cfg(test)]
mod tests {
    use crate::cli::consts::*;
    use testutils::{
        cli::client::OutputFormat,
        network::environment::{LocalNetwork, NetworkEnvironmentBuilder, NetworkType},
    };

    /// Initialize tracing for the network manager
    pub fn init_tracing() {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .init();
    }

    #[tokio::test]
    async fn test_dgov_oc_exec() -> Result<(), Box<dyn std::error::Error>> {
        init_tracing();

        let test_environment = NetworkEnvironmentBuilder::new(
            CHAIN_ID,
            NetworkType::Local(LocalNetwork {
                validator_num: 4,
                node_image: Some("dchain:latest"),
            }),
            None,
            LOCAL_RPC_URL,
            OutputFormat::Json,
            Some("dchain:latest"),
            &[(OC_1_ADDR, OC_1_MNEMONIC)],
        )
        .build()
        .await?;

        let query_client = test_environment.query_client();
        let tx_client = test_environment.tx_client();

        tx_client
            .set_oversight_committee_address(OC_1_ADDR, GROUP_POLICY_ADDR)
            .await?;
        let oversight_committee_address = query_client.query_oversight_committee_address().await?;

        println!("{}", oversight_committee_address);

        Ok(())
    }
}
