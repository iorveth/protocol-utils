use crate::errors::{CliError, Error};

use super::{
    client::{ChainClient, ClientExecType},
    parsers::{parse_checksum, parse_code_id, parse_contract_address, parse_notary_info_id},
    types::{AccountWrapper, QueryGetVerifierContractResponse, TxResponse, VerifierContract},
};

/// Constants for query operations
const CLI_BINARY_NAME: &str = "dchain";
const QUERY: &str = "query";

/// Query builder for constructing chain queries
///
/// This builder provides a fluent interface for constructing and executing
/// chain queries against a Docker container.
///
/// # Example
/// ```no_run
/// use std::sync::Arc;
/// let docker = Arc::new(/* DockerManager instance */);
/// let query = QueryBuilder::new(&docker, "wasm", "contract-state")
///     .arg("contract123")
///     .args(["key1", "value1"]);
/// let response = query.execute::<serde_json::Value>().await?;
/// ```
#[derive(Debug, Clone)]
pub struct QueryBuilder {
    module: String,
    command: Option<String>,
    args: Option<Vec<String>>,
}

impl QueryBuilder {
    /// Creates a new QueryBuilder instance
    ///
    /// # Arguments
    /// * `module` - The module to query
    /// * `command` - The optional command to execute
    ///
    /// Creates a new QueryBuilder instance
    ///
    /// # Panics
    /// Panics if module is empty
    pub fn new(module: &str, command: Option<String>) -> Self {
        assert!(!module.is_empty(), "module cannot be empty");

        Self {
            module: module.to_string(),
            command,
            args: None,
        }
    }

    /// Adds a single argument to the query
    ///
    /// # Arguments
    /// * `arg` - The argument to add
    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        if let Some(args) = &mut self.args {
            args.push(arg.into());
        } else {
            self.args = Some(vec![arg.into()]);
        }
        self
    }

    /// Adds multiple arguments to the query
    ///
    /// # Arguments
    /// * `args` - Iterator of arguments to add
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let new_args: Vec<String> = args.into_iter().map(Into::into).collect();
        if let Some(builder_args) = &mut self.args {
            builder_args.extend(new_args)
        } else {
            self.args = Some(new_args);
        }
        self
    }

    /// Executes the query and parses the response
    ///
    /// # Type Parameters
    /// * `T` - The type to deserialize the response into
    ///
    /// # Returns
    /// * `Vec<String>>` - The parsed query response or error
    pub fn to_cmd(self) -> Vec<String> {
        // Start with base commands
        let mut command_args = vec![CLI_BINARY_NAME.to_owned(), QUERY.to_owned(), self.module];

        // Add optional command
        if let Some(cmd) = self.command {
            command_args.push(cmd);
        }

        // Add optional arguments
        if let Some(args) = self.args {
            command_args.extend(args);
        }

        command_args
    }
}

pub struct QueryClient<'a> {
    chain_client: &'a ChainClient,
}

impl<'a> QueryClient<'a> {
    pub fn new(chain_client: &'a ChainClient) -> Self {
        Self { chain_client }
    }

    // Tx
    pub async fn query_tx(&self, tx_hash: &str) -> Result<TxResponse, Error> {
        let tx_query_builder = QueryBuilder::new("tx", None).arg(tx_hash);
        let tx_resp = self
            .chain_client
            .execute(ClientExecType::Query(tx_query_builder), None)
            .await?;
        serde_json::from_str(&tx_resp).map_err(|e| Error::Cli(CliError::ParseTxResponse(e)))
    }

    pub async fn query_contract_code_id(&self, tx_hash: &str) -> Result<u64, Error> {
        let store_code_id_tx = self.query_tx(tx_hash).await?;

        parse_code_id(&store_code_id_tx)
    }

    /// Queries a contract address using a transaction hash. This function first retrieves
    /// the transaction details and then extracts the contract address from the response.
    ///
    /// # Arguments
    /// * `tx_hash` - The transaction hash to query
    ///
    /// # Returns
    /// * `Result<String>` - The contract address if found, or an error if not found or if
    ///   any step in the process fails
    pub async fn query_contract_address(&self, tx_hash: &str) -> Result<String, Error> {
        // Query the transaction details using the provided hash
        let instantiate_contract_tx = self.query_tx(tx_hash).await?;

        // Parse transaction response to extract the contract address
        parse_contract_address(&instantiate_contract_tx)
    }

    pub async fn query_checksum_and_code_id(&self, tx_hash: &str) -> Result<(String, u64), Error> {
        // Query the transaction details using the provided hash
        let store_contract_tx = self.query_tx(tx_hash).await?;

        //  Convert the transaction response to bytes & parse the checksum from the transaction response
        let checksum = parse_checksum(&store_contract_tx)?;

        // Convert the transaction response to bytes and parse it to extract the contract address
        let code_id = parse_code_id(&store_contract_tx)?;

        Ok((checksum, code_id))
    }

    // Vcv
    pub async fn query_verifier_contract(
        &self,
        verifier_type: &str,
    ) -> Result<VerifierContract, Error> {
        let query_builder =
            QueryBuilder::new("vcv", Some("get-verifier-contract".to_owned())).arg(verifier_type);

        let query_verifier_contract_response_str = self
            .chain_client
            .execute(ClientExecType::Query(query_builder), None)
            .await?;

        let query_get_verifier_contract_response: QueryGetVerifierContractResponse =
            serde_json::from_str(&query_verifier_contract_response_str)
                .map_err(|e| Error::QueryParse(e.to_string()))?;

        Ok(query_get_verifier_contract_response.verifier_contract)
    }

    // Auth
    pub async fn query_module_account_address(&self, module: &str) -> Result<String, Error> {
        let query_builder =
            QueryBuilder::new("auth", Some("module-account".to_owned())).arg(module);

        let query_module_account_response_str = self
            .chain_client
            .execute(ClientExecType::Query(query_builder), None)
            .await?;

        let account_wrapper: AccountWrapper =
            serde_json::from_str(&query_module_account_response_str)
                .map_err(|e| Error::QueryParse(e.to_string()))?;
        Ok(account_wrapper.account.value.address)
    }

    // Notary

    // Query the notary info id from a register notary info transaction hash
    pub async fn query_notary_info_id(&self, tx_hash: &str) -> Result<u64, Error> {
        let register_notary_info_tx = self.query_tx(tx_hash).await?;

        parse_notary_info_id(&register_notary_info_tx)
    }

    // DGov

    pub async fn query_oversight_committee_address(&self) -> Result<String, Error> {
        let query_builder = QueryBuilder::new("gov", Some("get-oversight-committee-addr".to_owned()));

        let query_response_str = self
            .chain_client
            .execute(ClientExecType::Query(query_builder), None)
            .await?;

        let address: serde_json::Value = serde_json::from_str(&query_response_str)
            .map_err(|e| Error::QueryParse(e.to_string()))?;

        // Extract the address from the JSON response
        address
            .get("oversight_committee_addr")
            .and_then(|v| v.as_str())
            .map(String::from)
            .ok_or_else(|| Error::QueryParse("Failed to parse oversight committee address".to_string()))
    }
}
