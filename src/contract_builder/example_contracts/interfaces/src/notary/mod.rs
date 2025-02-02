pub mod types;
pub use pve_trait as post_verification_exec_trait;
pub use vm_trait as verification_mechanism_trait;

use cosmwasm_std::{Binary, Response, StdError};
use sylvia::types::ExecCtx;
use sylvia::{interface, schemars};
use types::VmVerifyInput;

pub use pve_trait::PostVerificationExecTrait;
pub use vm_trait::VerificationMechanismTrait;

/// Verification Mechanism Contracts should implement this trait
pub mod vm_trait {
    use super::*;
    /// The trait common for verifier contracts
    #[interface]
    pub trait VerificationMechanismTrait {
        type Error: From<StdError>;

        #[sv::msg(exec)]
        fn notary_verify(
            &self,
            ctx: ExecCtx,
            ver_input: VmVerifyInput,
        ) -> Result<Response, Self::Error>;
    }
}

/// Post Verification Exec Contracts should implement this trait
pub mod pve_trait {
    use super::*;

    #[interface]
    pub trait PostVerificationExecTrait {
        type Error: From<StdError>;

        #[sv::msg(exec)]
        fn notary_pve(
            &self,
            ctx: ExecCtx,
            ver_input: VmVerifyInput,
            ver_output: Binary,
        ) -> Result<Response, Self::Error>;
    }
}
