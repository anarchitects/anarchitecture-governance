use anarchitects_governance_bitol::{Artifact, Snapshot};

pub const CONTRACT: Artifact = Artifact {
    bytes: include_bytes!("../fixtures/contract.json"),
    sha256: "a1b48ea0ef66191a0659bd61ee66027d3f806c2b66a1f2dadafd0fc009917249",
    pack_id: "example.orchard.contract",
    pack_version: "0.1.0",
    pack_contract_version: "1",
};
pub const PRODUCT: Artifact = Artifact {
    bytes: include_bytes!("../fixtures/product.json"),
    sha256: "51e7eb3297d031ce25fc5515822a2e390c5c5212b5a54ff5ffa6ed2c0cdf17d7",
    pack_id: "example.orchard.product",
    pack_version: "0.2.0",
    pack_contract_version: "1",
};
pub const AS_OF: &str = "2026-12-29T13:00:00Z";

pub fn snapshot<'a>(artifacts: &'a [Artifact<'a>]) -> Snapshot<'a> {
    Snapshot {
        workspace_id: "orchard",
        source_id: "catalog",
        revision: "snapshot-5",
        observed_at: "2026-12-29T12:15:00Z",
        artifacts,
    }
}
