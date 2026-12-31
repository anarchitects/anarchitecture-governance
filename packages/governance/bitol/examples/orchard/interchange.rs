//! One-way export of the two reviewed example shapes after Modeling assessment.
//! Join by stable IDs. Do not infer identity or supply omitted facts from names.
use super::packs::Result;
use anarchitects_modeling_core::{
    ModelDocument, ModelEntityReference, ModelMember, ModelProperties, ModelValue, Scalar,
};
use serde_json::{Value, json};

fn scalar(p: &ModelProperties, key: &str) -> Result<Value> {
    Ok(match p.get(key) {
        Some(ModelValue::Scalar(Scalar::String(v))) => json!(v),
        Some(ModelValue::Scalar(Scalar::Boolean(v))) => json!(v),
        Some(ModelValue::Scalar(Scalar::Number(v))) => json!(v),
        _ => return Err(format!("Unsupported scalar {key}").into()),
    })
}

fn target(value: Option<&ModelValue>) -> Result<&str> {
    match value {
        Some(ModelValue::Reference(ModelEntityReference::Element(e))) => Ok(e.id.as_str()),
        Some(ModelValue::Reference(ModelEntityReference::Member(m))) => Ok(m.id.as_str()),
        _ => Err("Expected a resolved element or member reference".into()),
    }
}

fn members<'a>(
    model: &'a ModelDocument,
    owner: &'a str,
    kind: &'a str,
) -> impl Iterator<Item = &'a ModelMember> {
    model
        .members
        .iter()
        .filter(move |m| m.owner.id.as_str() == owner && m.type_id == kind)
}

fn owners(model: &ModelDocument, id: &str, standard: &str) -> Result<Vec<Value>> {
    members(model, id, &format!("{standard}:owner"))
        .map(|m| {
            Ok(json!({
                "id":m.id.as_str(),"name":m.name,
                "username":scalar(&m.properties,&format!("{standard}:username"))?,
                "role":scalar(&m.properties,&format!("{standard}:role"))?
            }))
        })
        .collect()
}

pub fn contract(model: &ModelDocument) -> Result<Value> {
    let single = |kind: &str| {
        let mut elements = model.elements.iter().filter(|e| e.type_id == kind);
        match (elements.next(), elements.next()) {
            (Some(one), None) => Ok(one),
            _ => Err(format!("Expected one {kind}")),
        }
    };
    let contract = single("odcs:contract")?;
    let team = single("odcs:team")?;
    let table = single("odcs:schema")?;
    let id = contract.id.as_str();
    for child in [team, table] {
        if target(child.properties.get("odcs:contract"))? != id {
            return Err("Unrelated contract child".into());
        }
    }
    let mut properties = Vec::new();
    for field in members(model, table.id.as_str(), "odcs:property") {
        let p = &field.properties;
        let mut property = json!({"id":field.id.as_str(),"name":field.name,
            "logicalType":scalar(p,"odcs:logical-type")?,"physicalType":scalar(p,"odcs:physical-type")?,
            "required":scalar(p,"odcs:required")?});
        let mut checks = Vec::new();
        for quality in model
            .elements
            .iter()
            .filter(|e| e.type_id == "odcs:quality")
        {
            let q = &quality.properties;
            if target(q.get("odcs:property"))? == field.id.as_str() {
                checks.push(json!({"id":quality.id.as_str(),"name":quality.name,"type":scalar(q,"odcs:type")?,
                    "metric":scalar(q,"odcs:metric")?,"mustBe":scalar(q,"odcs:must-be")?}));
            }
        }
        if !checks.is_empty() {
            property["quality"] = json!(checks);
        }
        properties.push(property);
    }
    let mut sla = Vec::new();
    for objective in members(model, id, "odcs:sla") {
        let p = &objective.properties;
        sla.push(
            json!({"id":objective.id.as_str(),"property":scalar(p,"odcs:property")?,
            "value":scalar(p,"odcs:value")?,"unit":scalar(p,"odcs:unit")?}),
        );
    }
    Ok(
        json!({"apiVersion":scalar(&contract.properties,"odcs:api-version")?,
        "kind":"DataContract","id":id,"name":contract.name,"version":scalar(&contract.properties,"odcs:version")?,
        "schema":[{"id":table.id.as_str(),"name":table.name,"physicalType":scalar(&table.properties,"odcs:physical-type")?,
            "properties":properties}],"slaProperties":sla,
        "team":{"id":team.id.as_str(),"name":team.name,"members":owners(model,team.id.as_str(),"odcs")?}}),
    )
}

// ODPS interchange carries contract identities, not the supplying model member.
// Retain that stronger evidence separately, including output-to-input links.
pub fn products(model: &ModelDocument) -> Result<(Vec<Value>, Vec<Value>)> {
    let member = |id: &str| {
        model
            .members
            .iter()
            .find(|m| m.id.as_str() == id)
            .ok_or("Unknown member")
    };
    let source = |input: &ModelMember| -> Result<&ModelMember> {
        Ok(member(target(input.properties.get("odps:source"))?)?)
    };
    let declaration = |output: &ModelMember| -> Result<Value> {
        let id = target(output.properties.get("odps:contract"))?;
        let contract = model
            .elements
            .iter()
            .find(|e| e.id.as_str() == id)
            .ok_or("Unknown local contract")?;
        if scalar(&contract.properties, "odps:api-version")? != "v3.2.0" {
            return Err("Unsupported ODCS API".into());
        }
        Ok(json!({"id":id,"version":scalar(&contract.properties,"odps:version")?}))
    };
    let mut products = Vec::new();
    let mut links = Vec::new();
    for product in model
        .elements
        .iter()
        .filter(|e| e.type_id == "odps:product")
    {
        let id = product.id.as_str();
        let p = &product.properties;
        let mut doc = json!({"apiVersion":scalar(p,"odps:api-version")?,"kind":"DataProduct",
            "id":id,"name":product.name,"version":scalar(p,"odps:version")?,"status":scalar(p,"odps:status")?,
            "team":{"name":scalar(p,"odps:team")?,"members":owners(model,id,"odps")?}});
        for (kind, key) in [("odps:input", "inputPorts"), ("odps:output", "outputPorts")] {
            let mut ports = Vec::new();
            for port in members(model, id, kind) {
                let mut row = json!({"id":port.id.as_str(),"name":port.name});
                let output = if kind == "odps:input" {
                    let supplier = source(port)?;
                    links.push(json!({"product":id,"input":port.id.as_str(),"supplier":supplier.owner.id.as_str(),
                        "sourceOutput":supplier.id.as_str(),"contract":declaration(supplier)?}));
                    supplier
                } else {
                    let Some(ModelValue::List(inputs)) = port.properties.get("odps:inputs") else {
                        return Err("Expected explicit output inputs".into());
                    };
                    let mut deps = Vec::new();
                    for value in inputs {
                        let input = member(target(Some(value))?)?;
                        if input.owner.id.as_str() != id {
                            return Err("Output uses another product's input".into());
                        }
                        deps.push(declaration(source(input)?)?);
                    }
                    if !deps.is_empty() {
                        row["inputContracts"] = json!(deps);
                    }
                    port
                };
                let contract = declaration(output)?;
                row["contractId"] = contract["id"].clone();
                row["version"] = contract["version"].clone();
                ports.push(row);
            }
            if !ports.is_empty() {
                doc[key] = json!(ports);
            }
        }
        products.push(doc);
    }
    links.sort_by(|a, b| a["input"].as_str().cmp(&b["input"].as_str()));
    Ok((products, links))
}
