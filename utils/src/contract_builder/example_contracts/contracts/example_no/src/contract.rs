use cosmwasm_std::{from_json, to_json_string, Addr, Binary, Event, Response, StdError};
use cw2::set_contract_version;
use cw_storage_plus::Item;
use sylvia::{
    contract, entry_points, schemars,
    types::{InstantiateCtx, QueryCtx},
};

use crate::error::ExampleNOError;

use example_notary_verifier::types::{ExpectedVerifyInputData, ExpectedVerifyOutputData};

use dchain_interfaces::notary::types::VmVerifyInput;

const CONTRACT_NAME: &str = env!("CARGO_PKG_NAME");
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct ExampleNotarisedObject<'a> {
    pub verified_for: Item<'a, Addr>,
}

impl Default for ExampleNotarisedObject<'_> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(not(feature = "library"), entry_points)]
#[contract]
#[sv::error(ExampleNOError)]
impl ExampleNotarisedObject<'_> {
    pub const fn new() -> Self {
        Self {
            verified_for: Item::new("verified_for"),
        }
    }

    #[sv::msg(query)]
    pub fn get_verified_for(&self, ctx: QueryCtx) -> Result<String, StdError> {
        let QueryCtx { deps, .. } = ctx;
        let verified_for = self.verified_for.load(deps.storage)?;
        Ok(verified_for.to_string())
    }

    #[sv::msg(instantiate)]
    fn instantiate(
        &self,
        ctx: InstantiateCtx,
        ver_input: Binary,
        ver_output: Binary,
    ) -> Result<Response, ExampleNOError> {
        let InstantiateCtx { deps, .. } = ctx;

        set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;

        let ExpectedVerifyOutputData { verified_for } = from_json(&ver_output)?;

        self.verified_for
            .save(deps.storage, &deps.api.addr_validate(&verified_for)?)?;

        let input_data: VmVerifyInput = from_json(&ver_input)?;
        let expected_input: ExpectedVerifyInputData = from_json(&input_data.input)?;

        let event = Event::new("instantiate")
            .add_attribute("verified_for", verified_for)
            .add_attribute("original input", to_json_string(&expected_input)?)
            .add_attribute("original caller", input_data.caller);

        Ok(Response::new().add_event(event))
    }
}
