use serde::{Deserialize, de::IgnoredAny};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    output_ports: Option<Vec<OutputPort>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputPort {
    pub name: String,
    pub version: Option<String>,
    pub contract_id: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

pub(crate) fn output_ports(bytes: &[u8]) -> Result<Vec<OutputPort>, String> {
    let product: Product = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut ports = product.output_ports.unwrap_or_default();
    ports.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    if ports.iter().any(|port| {
        port.name.trim().is_empty() || port.version.as_ref().is_some_and(|v| v.trim().is_empty())
    }) || ports
        .windows(2)
        .any(|p| p[0].name == p[1].name && p[0].version == p[1].version)
    {
        return Err("Blank or duplicate output port identity".into());
    }
    Ok(ports)
}

// The historical output-only policy does not inspect inputs or dependencies.
// Keep stricter parsing opt-in so unrelated fields cannot change its results.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ports {
    #[serde(default)]
    pub input_ports: Vec<Port>,
    #[serde(default)]
    pub output_ports: Vec<Port>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Port {
    pub id: Option<String>,
    pub name: String,
    pub version: Option<String>,
    pub contract_id: Option<String>,
    #[serde(default)]
    pub input_contracts: Vec<Dependency>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

#[derive(Deserialize)]
pub(crate) struct Dependency {
    pub id: Option<String>,
    pub version: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

pub(crate) fn ports(bytes: &[u8]) -> Result<Ports, String> {
    let mut product: Ports = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut ids = std::collections::BTreeSet::new();
    for ports in [&mut product.input_ports, &mut product.output_ports] {
        ports.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
        if ports
            .windows(2)
            .any(|p| p[0].name == p[1].name && p[0].version == p[1].version)
        {
            return Err("Duplicate port key".into());
        }
        for port in ports {
            if port.name.trim().is_empty()
                || port
                    .id
                    .as_ref()
                    .is_some_and(|id| id.trim().is_empty() || !ids.insert(id.clone()))
            {
                return Err("Blank port name or invalid port ID".into());
            }
            port.input_contracts
                .sort_by(|a, b| (&a.id, &a.version).cmp(&(&b.id, &b.version)));
        }
    }
    Ok(product)
}
