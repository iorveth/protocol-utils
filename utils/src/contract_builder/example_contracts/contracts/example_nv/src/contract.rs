use cosmwasm_std::{from_json, Addr, Event, Response};
use cw2::set_contract_version;
use cw_storage_plus::Item;
use sylvia::{
    contract, schemars,
    types::{ExecCtx, InstantiateCtx},
};

use dchain_interfaces::notary::{
    types::VmVerifyInput, vm_trait, vm_trait::VerificationMechanismTrait,
};

use crate::{
    error::ExampleNVError,
    types::{ExpectedVerifyInputData, ExpectedVerifyOutputData},
};

#[cfg(not(feature = "library"))]
use sylvia::entry_points;

const CONTRACT_NAME: &str = env!("CARGO_PKG_NAME");
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct ExampleNotaryVerifier<'a> {
    pub module_addr: Item<'a, Addr>,
}

impl Default for ExampleNotaryVerifier<'_> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(not(feature = "library"), entry_points)]
#[contract]
#[sv::error(ExampleNVError)]
#[sv::messages(vm_trait as VerificationMechanismTrait)]
impl ExampleNotaryVerifier<'_> {
    pub const fn new() -> Self {
        Self {
            module_addr: Item::new("module_addr"),
        }
    }

    #[sv::msg(instantiate)]
    pub fn instantiate(
        &self,
        ctx: InstantiateCtx,
        notary_module_addr: String,
    ) -> Result<Response, ExampleNVError> {
        let InstantiateCtx { deps, .. } = ctx;

        set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;
        self.module_addr
            .save(deps.storage, &deps.api.addr_validate(&notary_module_addr)?)?;

        Ok(Response::new())
    }
}

#[contract(module=crate::contract)]
#[sv::messages(vm_trait as VerificationMechanismTrait)]
impl VerificationMechanismTrait for ExampleNotaryVerifier<'_> {
    type Error = ExampleNVError;

    #[sv::msg(exec)]
    fn notary_verify(
        &self,
        ctx: ExecCtx,
        ver_input: VmVerifyInput,
    ) -> Result<Response, Self::Error> {
        let ExecCtx { deps, info, .. } = ctx;

        // we can check that this is called by notary module
        let stored_module_addr = self.module_addr.load(deps.storage)?;
        if info.sender != stored_module_addr {
            return Err(ExampleNVError::Unauthorized);
        }

        // we can now do the example verification
        let expected_data: ExpectedVerifyInputData = from_json(&ver_input.input)?;
        if expected_data.ty != "example" || expected_data.data != "example_data" {
            return Err(ExampleNVError::VerificationFailed);
        }
        // set up event
        let event =
            Event::new("example_notary_verifier").add_attribute("notarise_for", &ver_input.caller);

        let output = ExpectedVerifyOutputData {
            verified_for: ver_input.caller.clone(),
        };

        Ok(Response::new().set_data(output).add_event(event))
    }
}
