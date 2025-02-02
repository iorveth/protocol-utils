use cosmwasm_schema::cw_serde;
use cosmwasm_std::{to_json_binary, Binary};

#[cw_serde]
pub struct ExpectedVerifyInputData {
    pub ty: String,
    pub data: String,
}

#[cw_serde]
pub struct ExpectedVerifyOutputData {
    pub verified_for: String,
}

// This will always be able to convert into binary
impl From<ExpectedVerifyOutputData> for Binary {
    fn from(response: ExpectedVerifyOutputData) -> Self {
        to_json_binary(&response).unwrap()
    }
}
