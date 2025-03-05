use super::keyring::KeyManager;
use super::types::NotaryInfo;
use super::{
    client::{ChainClient, ClientExecType},
    types::TxResponse,
};
use crate::{errors::CliError, errors::Error};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{path::PathBuf, time::Duration};

const GAS_ADJUSTMENT_FLAG: &str = "--gas-adjustment";
const DEFAULT_GAS_ADJUSTMENT: f64 = 1.3;

const GAS_LIMIT_FLAG: &str = "--gas";
const DEFAULT_GAS_LIMIT: u64 = 3_000_000;

const VP_FLAG: &str = "--verifiable-presentation";
const FROM_FLAG: &str = "--from";

pub const KEYRING_BACKEND_FLAG: &str = "--keyring-backend";
pub const KEYRING_BACKEND_TEST: &str = "test";

const YES_FLAG: &str = "--yes";

pub const CLI_BINARY_NAME: &str = "dchain";

pub const CHAIN_ID_FLAG: &str = "--chain-id";

/// Configuration for transaction polling
#[derive(Debug, Clone, Copy)]
pub struct TxPollingConfig {
    /// Maximum time to wait for transaction
    pub timeout: Duration,
    /// Interval between polling attempts
    pub interval: Duration,
}

impl Default for TxPollingConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(60),
            interval: Duration::from_secs(1),
        }
    }
}

// // TODO: implement TxCommand for more type safety
// pub enum TxCommand {

// }

#[derive(Debug, Default, Clone)]
pub struct TxBuilder {
    /// The module name for the transaction
    module: String,
    /// The command to execute within the module
    command: String,
    /// Additional arguments for the transaction
    args: Vec<String>,
    /// Sender account
    sender: String,
    // Chain id for the transaction
    chain_id: String,
    /// Gas adjustment factor for transaction fee calculation
    pub gas_adjustment: Option<f64>,
    /// Default gas limit for transactions
    pub gas_limit: Option<u64>,
    /// The optional verifiable presentation for the transaction
    pub verifiable_presentation: Option<String>,
    // TODO support other optional flags
}

impl TxBuilder {
    /// Creates a new Tx with the specified module and command
    pub fn new(
        module: impl Into<String>,
        command: impl Into<String>,
        sender: impl Into<String>,
        chain_id: impl Into<String>,
    ) -> Self {
        Self {
            module: module.into(),
            command: command.into(),
            sender: sender.into(),
            chain_id: chain_id.into(),
            args: vec![],
            gas_adjustment: None,
            gas_limit: None,
            verifiable_presentation: None,
        }
    }

    /// Sets the sender address for the transaction
    pub fn with_sender(mut self, sender: impl Into<String>) -> Self {
        self.sender = sender.into();
        self
    }

    /// Adds an argument to the transaction
    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Adds multiple arguments to the transaction
    pub fn with_args(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    /// Sets the gas adjustment factor
    pub fn with_gas_adjustment(mut self, adjustment: f64) -> Self {
        self.gas_adjustment = Some(adjustment);
        self
    }

    /// Sets the gas limit
    pub fn with_gas_limit(mut self, limit: u64) -> Self {
        self.gas_limit = Some(limit);
        self
    }

    /// Sets the verifiable-presentation
    pub fn with_verifiable_presentation(mut self, vp: impl Into<String>) -> Self {
        self.verifiable_presentation = Some(vp.into());
        self
    }

    pub fn to_cmd(self) -> Vec<String> {
        let mut cmd = vec![
            CLI_BINARY_NAME.to_owned(),
            "tx".to_string(),
            self.module,
            self.command,
        ];
        cmd.extend(self.args);

        let mut flags = vec![
            FROM_FLAG.to_string(),
            self.sender,
            GAS_ADJUSTMENT_FLAG.to_string(),
            self.gas_adjustment
                .unwrap_or(DEFAULT_GAS_ADJUSTMENT)
                .to_string(),
            GAS_LIMIT_FLAG.to_string(),
            self.gas_limit.unwrap_or(DEFAULT_GAS_LIMIT).to_string(),
            KEYRING_BACKEND_FLAG.to_string(),
            KEYRING_BACKEND_TEST.to_string(),
            YES_FLAG.to_string(),
        ];

        if let Some(vp) = self.verifiable_presentation {
            flags.push(VP_FLAG.to_string());
            flags.push(vp);
        }
        flags.push(CHAIN_ID_FLAG.to_string());
        flags.push(self.chain_id.to_string());

        cmd.extend(flags);
        cmd
    }
}

pub struct TxClient<'a> {
    chain_client: &'a ChainClient,
    key_manager: &'a KeyManager,
}

impl<'a> TxClient<'a> {
    pub fn new(chain_client: &'a ChainClient, key_manager: &'a KeyManager) -> Self {
        Self {
            chain_client,
            key_manager,
        }
    }

    pub fn get_key_manager(&self) -> &KeyManager {
        self.key_manager
    }

    // Wasm

    pub async fn wasm_store(
        &self,
        sender: &str,
        wasm_bind: PathBuf,
        directory_name: &str,
        file_name: &str,
    ) -> Result<TxResponse, Error> {
        let wasm_path = format!("/{}/{}", directory_name, file_name);
        let tx_builder = TxBuilder::new("wasm", "store", sender, self.chain_client.chain_id())
            .with_arg(wasm_path);

        let execute_resp_str = self
            .chain_client
            .execute(
                ClientExecType::Tx(tx_builder, self.key_manager),
                Some((wasm_bind, directory_name)),
            )
            .await?;

        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;
        Ok(execute_tx_resp)
    }

    pub async fn wasm_instantiate(
        &self,
        sender: &str,
        code_id: u64,
        label: &str,
        init_msg: &str,
    ) -> Result<TxResponse, Error> {
        let tx_builder =
            TxBuilder::new("wasm", "instantiate", sender, self.chain_client.chain_id())
                .with_arg(code_id.to_string())
                .with_arg(init_msg)
                .with_arg("--label")
                .with_arg(label)
                .with_arg("--admin")
                .with_arg(sender);

        let execute_resp_str = self
            .chain_client
            .execute(ClientExecType::Tx(tx_builder, self.key_manager), None)
            .await?;
        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;
        Ok(execute_tx_resp)
    }

    pub async fn execute_contract(
        &self,
        sender: &str,
        contract_address: &str,
        msg: &str,
    ) -> Result<TxResponse, Box<dyn std::error::Error>> {
        let tx_builder = TxBuilder::new("wasm", "execute", sender, self.chain_client.chain_id())
            .with_arg(contract_address)
            .with_arg(msg);

        let execute_resp_str = self
            .chain_client
            .execute(ClientExecType::Tx(tx_builder, self.key_manager), None)
            .await?;

        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;
        Ok(execute_tx_resp)
    }

    // Notary

    pub async fn register_notary_info(
        &self,
        actor_alias: &str,
        verifiable_presentation: &str,
        notary_info: NotaryInfo,
    ) -> Result<TxResponse, Error> {
        let notary_info_json =
            serde_json::to_string(&notary_info).map_err(|e| Error::Cli(e.into()))?;

        let tx_builder = TxBuilder::new(
            "notary",
            "register",
            actor_alias,
            self.chain_client.chain_id(),
        )
        .with_verifiable_presentation(verifiable_presentation)
        .with_arg(notary_info_json);

        let execute_resp_str = self
            .chain_client
            .execute(ClientExecType::Tx(tx_builder, self.key_manager), None)
            .await?;
        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;

        Ok(execute_tx_resp)
    }

    // DGov

    pub async fn set_oversight_committee_address(
        &self,
        sender: &str,
        address: &str,
    ) -> Result<TxResponse, Error> {
        let tx_builder = TxBuilder::new("dgov", "set-oversight-committee-address", sender, self.chain_client.chain_id())
            .with_arg(address);

        let execute_resp_str = self
            .chain_client
            .execute(ClientExecType::Tx(tx_builder, self.key_manager), None)
            .await?;
        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;

        Ok(execute_tx_resp)
    }

    pub async fn notarise(
        &self,
        sender: &str,
        notary_info_id: u64,
        data: Vec<u8>,
        salt: Vec<u8>,
    ) -> Result<TxResponse, Error> {
        // Convert the notary_info_id to string
        let notary_info_id_string = notary_info_id.to_string();

        // Encode binary data to base64 strings
        let data_base64 = STANDARD.encode(&data);
        let salt_base64 = STANDARD.encode(&salt);

        let tx_builder = TxBuilder::new("notary", "notarise", sender, self.chain_client.chain_id())
            .with_arg(notary_info_id_string)
            .with_arg(data_base64)
            .with_arg(salt_base64);

        let execute_resp_str = self
            .chain_client
            .execute(ClientExecType::Tx(tx_builder, self.key_manager), None)
            .await?;
        let execute_tx_resp: TxResponse = serde_json::from_str(&execute_resp_str)
            .map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))?;

        Ok(execute_tx_resp)
    }
}
