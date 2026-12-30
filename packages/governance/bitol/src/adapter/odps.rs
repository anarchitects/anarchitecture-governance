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
