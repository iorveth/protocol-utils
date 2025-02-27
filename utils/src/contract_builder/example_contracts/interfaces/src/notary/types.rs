use cosmwasm_schema::cw_serde;
use cosmwasm_std::Binary;

#[cw_serde]
pub struct VmVerifyInput {
    pub input: Binary,
    pub caller: String,
}

/// Post Verification Instantiation Contract Message
#[cw_serde]
pub struct PostVerInstMsg {
    pub verification_input: VmVerifyInput,
    pub verifiaction_output: Binary,
}
