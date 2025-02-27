use serde::{Deserialize, Serialize};

/// -------- Tx types --------

// TxResponse is a struct for deserializing the response from a transaction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxResponse {
    pub height: String,
    pub txhash: String,
    pub codespace: String,
    pub code: u32,
    pub data: String,
    pub raw_log: String,
    pub info: String,
    pub gas_wanted: String,
    pub gas_used: String,
    pub timestamp: String,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub event_type: String,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attribute {
    pub key: String,
    pub value: String,
}

/// --- Notary types ---

#[derive(Debug, Serialize, Deserialize)]
pub struct NotaryInfo {
    #[serde(rename = "notary_info_admin", skip_serializing_if = "String::is_empty")]
    pub notary_info_admin: String,
    #[serde(rename = "verification_mechanism")]
    pub verification_mechanism: VerificationMechanism,
    #[serde(rename = "post_verification_action")]
    pub post_verification_action: PostVerificationAction,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VerificationMechanism {
    #[serde(rename = "contract_address", skip_serializing_if = "String::is_empty")]
    pub contract_address: String,
    #[serde(rename = "code_id")]
    pub code_id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum PostVerificationAction {
    #[serde(rename = "post_ver_exec")]
    PostVerExec(ExecuteContract),
    #[serde(rename = "post_ver_inst")]
    PostVerInst(InstContract),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExecuteContract {
    #[serde(rename = "contract_address", skip_serializing_if = "String::is_empty")]
    pub contract_address: String,
    #[serde(rename = "code_id")]
    pub code_id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InstContract {
    #[serde(rename = "code_id")]
    pub code_id: u64,
    pub admin: InstContractAdmin,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum InstContractAdmin {
    #[serde(rename = "static_addr")]
    StaticAddr(String),
    #[serde(rename = "caller_addr")]
    CallerAddr(bool),
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct QueryGetVerifierContractResponse {
    pub verifier_contract: VerifierContract,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VerifierContract {
    pub code_id: String,
    pub code_hash: String,
    pub contract_address: String,
}

// The top-level structure containing the account field
#[derive(Serialize, Deserialize, Debug)]
pub struct AccountWrapper {
    pub account: Account,
}

// The account structure with type and value fields
#[derive(Serialize, Deserialize, Debug)]
pub struct Account {
    #[serde(rename = "type")] // Using rename since "type" is a reserved keyword in Rust
    pub account_type: String,
    pub value: AccountValue,
}

// The actual account details contained in the value field
#[derive(Serialize, Deserialize, Debug)]
pub struct AccountValue {
    pub address: String,
    #[serde(rename = "public_key")] // Using snake_case in Rust but keeping JSON camelCase
    public_key: String,
    #[serde(rename = "account_number")]
    account_number: u64,
    sequence: u64,
    name: String,
    permissions: Option<Vec<String>>, // Using Option since permissions can be null
}
