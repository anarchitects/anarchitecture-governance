use serde::{Deserialize, de::IgnoredAny};

#[derive(Deserialize)]
struct Contract {
    schema: Option<Vec<Object>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Object {
    name: String,
    logical_type: Option<String>,
    properties: Option<Vec<Property>>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    name: String,
    logical_type: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

// An absent collection supplies no evidence of removal. Only an explicit
// list with usable names can establish that a name is missing.
#[derive(serde::Serialize)]
#[serde(tag = "status", content = "logicalType", rename_all = "camelCase")]
pub(crate) enum Declaration {
    Missing,
    Incomplete,
    Unsupported(String),
    Scalar(String),
}

fn named<T>(items: Vec<T>, name: impl Fn(&T) -> &str, selected: &str) -> Result<Option<T>, String> {
    let mut found = None;
    for item in items {
        let key = name(&item);
        if key.trim().is_empty() {
            return Err("Blank schema name".into());
        }
        if key == selected {
            if found.is_some() {
                return Err(format!("Ambiguous schema name {selected}"));
            }
            found = Some(item);
        }
    }
    Ok(found)
}

pub(crate) fn declaration(bytes: &[u8], field: &crate::Field<'_>) -> Result<Declaration, String> {
    let contract: Contract = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let Some(schema) = contract.schema else {
        return Ok(Declaration::Incomplete);
    };
    let Some(object) = named(schema, |o| &o.name, field.object)? else {
        return Ok(Declaration::Missing);
    };
    if let Some(t) = object.logical_type
        && t != "object"
    {
        return Ok(Declaration::Unsupported(t));
    }
    let Some(properties) = object.properties else {
        return Ok(Declaration::Incomplete);
    };
    let Some(property) = named(properties, |p| &p.name, field.property)? else {
        return Ok(Declaration::Missing);
    };
    Ok(match property.logical_type {
        None => Declaration::Incomplete,
        Some(t)
            if matches!(
                t.as_str(),
                "string" | "number" | "integer" | "boolean" | "date" | "time" | "timestamp"
            ) =>
        {
            Declaration::Scalar(t)
        }
        Some(t) => Declaration::Unsupported(t),
    })
}
