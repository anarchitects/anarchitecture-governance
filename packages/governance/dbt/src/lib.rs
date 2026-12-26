//! Native dbt integration for Governance Foundation.
mod adapter;
mod extension;

pub const EXTENSION_ID: &str = "governance-extension:dbt";
pub const CONTRACT_VERSION: &str = "1";

pub use extension::{Contributions, interpret, validate_expansion};

pub use adapter::extract;
