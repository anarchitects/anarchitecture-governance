use anarchitects_governance_core::normalize_workspace;
use anarchitects_governance_dbt::extract;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn sample(name: &str) -> Value {
    let base = fixtures().join(name);
    let load = |mode: &str| {
        extract(
            &base,
            &json!({
                "paths":{"projectDir":".","manifestPath":"manifest.json"},
                "options":{"validationMode":mode}
            }),
        )
        .unwrap()
    };
    let result = load("strict");
    assert_eq!(result, load("lenient"));
    let core = normalize_workspace(&result).unwrap();
    assert_eq!(core.id, result["workspaceId"]);
    assert_eq!(core.nodes.len(), result["nodes"].as_array().unwrap().len());
    assert_eq!(
        core.relations.len(),
        result["relations"].as_array().unwrap().len()
    );
    assert_eq!(core.extensions.as_ref(), result.get("extensions"));
    assert_eq!(core.diagnostics.as_ref(), result.get("diagnostics"));
    result
}

const EXTENSION: &str = "governance-extension:dbt";

fn data(item: &Value) -> &Value {
    let expansion = &item["extensions"][EXTENSION];
    assert_eq!(expansion["contractVersion"], "1");
    assert_eq!(expansion["extensionId"], EXTENSION);
    &expansion["data"]
}

fn node<'a>(workspace: &'a Value, id: &str) -> &'a Value {
    workspace["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap()
}

#[test]
fn explicit_project_and_optional_artifacts_are_provenance() {
    let base = fixtures();
    let paths = json!({
        "dbtProjectPath":"simple-project/dbt_project.yml",
        "manifestPath":"simple-project/manifest.json",
        "catalogPath":"unused/catalog.json","runResultsPath":"run_results.json","sourcesPath":"sources.json"
    });
    let workspace = extract(&base, &json!({"paths":paths})).unwrap();
    assert_eq!(workspace["workspaceId"], "dbt:simple_project");
    assert_eq!(workspace["nodes"], sample("simple-project")["nodes"]);
    let facts = data(&workspace);
    assert_eq!(facts["project"]["modelPaths"], json!(["models"]));
    assert_eq!(facts["configVersion"], 2);
    assert_eq!(facts["manifest"]["dbtVersion"], "1.8.0");
    assert_eq!(facts["artifactPaths"], workspace["metadata"]["paths"]);
    for (field, path) in [
        ("catalogPath", "unused/catalog.json"),
        ("runResultsPath", "run_results.json"),
        ("sourcesPath", "sources.json"),
    ] {
        assert_eq!(
            facts["artifactPaths"][field],
            json!(base.join(path.split('/').collect::<PathBuf>()))
        );
    }
}

#[test]
fn layered_graph_retains_discovered_data_lineage() {
    let workspace = sample("layered-project");
    let nodes = workspace["nodes"].as_array().unwrap();
    let edges = workspace["relations"].as_array().unwrap();
    assert_eq!((nodes.len(), edges.len()), (9, 8));
    for edge in edges {
        assert_eq!(edge["kind"], "dependency");
        assert_eq!(edge["authority"], "discovered");
        assert_eq!(edge["source"]["id"], "dbt-manifest");
        let facts = data(edge);
        assert_eq!(facts["relationKind"], "lineage");
        for (role, key) in [("source", "sourceNodeId"), ("target", "targetNodeId")] {
            assert_eq!(facts[role]["identity"]["uniqueId"], edge[key]);
            assert_eq!(
                node(&workspace, edge[key].as_str().unwrap())["kind"],
                "resource"
            );
        }
    }
    let stg = edges
        .iter()
        .find(|e| {
            e["id"]
                == "dbt:lineage:model.layered_project.stg_orders->source.layered_project.raw.orders"
        })
        .unwrap();
    assert_eq!(data(stg)["lineage"]["dependencyKind"], "source");
    assert!(
        edges
            .iter()
            .any(|e| data(e)["lineage"]["dependencyKind"] == "ref")
    );
}

#[test]
fn preserves_classification_owner_documentation_and_contract() {
    let workspace = sample("metadata-rich");
    let orders = node(&workspace, "model.metadata_rich.orders");
    assert_eq!(
        orders["classification"],
        json!({"domain":"finance","layer":"mart","scope":"analytics","tags":["finance","published","scope:analytics"]})
    );
    assert_eq!(
        orders["ownership"],
        json!({"source":"dbt-manifest","team":"finance-platform","contacts":["finance@example.com"]})
    );
    assert_eq!(orders["metadata"]["documentation"], true);
    assert_eq!(data(orders)["validation"]["contract"]["enforced"], true);
    assert_eq!(data(orders)["resource"]["meta"]["sla"], "daily");
    assert_eq!(data(orders)["documentation"]["docsShow"], true);
}

#[test]
fn partial_graph_reports_missing_and_unusable_targets_without_inventing_edges() {
    let workspace = sample("unresolved-dependency");
    assert_eq!(workspace["relations"], json!([]));
    let issue = &workspace["diagnostics"][1];
    assert_eq!(
        issue["code"],
        "governance.dbt_adapter.unresolved_dependency_target"
    );
    assert_eq!(
        issue["reference"]["relatedNodeIds"],
        json!([
            "model.unresolved_dependency.orders",
            "model.unresolved_dependency.missing_upstream"
        ])
    );
    let mixed = sample("valid-project");
    assert_eq!(
        mixed["relations"][0]["id"],
        "dbt:lineage:model.valid_project.orders_regional->model.valid_project.orders"
    );
    assert_eq!(
        mixed["diagnostics"].as_array().unwrap().last().unwrap()["details"],
        json!({"mappedCount":5,"unresolvedCount":1,"notNormalizedCount":1,"unsupportedCount":1})
    );
    assert_eq!(
        data(&mixed)["semanticResources"][0]["role"],
        "consumer-context"
    );
}

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "governance-dbt-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let project = Self(path);
        fs::create_dir(project.0.join("target")).unwrap();
        project.write("dbt_project.yml", "name: demo\n");
        project
    }
    fn write(&self, file: &str, content: &str) {
        fs::write(self.0.join(file), content).unwrap();
    }
    fn read(&self, mode: &str) -> Result<Value, Vec<Value>> {
        extract(
            &self.0,
            &json!({"paths":{"projectDir":"."},"options":{"validationMode":mode}}),
        )
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn source_inheritance_test_evidence_and_semantic_context_stay_distinct() {
    let project = Project::new();
    let mut manifest = json!({
        "metadata":{"dbt_schema_version":"manifest/v12.json","project_name":"demo"},
        "sources":{"source.demo.raw.orders":{
            "resource_type":"source","unique_id":"source.demo.raw.orders","package_name":"demo","name":"orders",
            "source_meta":{"governance":{"domain":"inherited","layer":"source","owner":"data"}},
            "meta":{"anarchitects":{"governance":{"domain":"table","publicInterface":false}}},
            "config":{"meta":{"governance":{"domain":"configured"}}}
        }},
        "nodes":{
            "test.demo.pk":{"unique_id":"test.demo.pk","name":"pk","package_name":"demo","resource_type":"test",
                "test_metadata":{"name":"unique"},"depends_on":{"nodes":["model.demo.orders"]}},
            "model.demo.orders":{"unique_id":"model.demo.orders","name":"orders","package_name":"demo","resource_type":"model",
                "depends_on":{"nodes":["source.demo.raw.orders","source.demo.raw.orders"]}}
        },
        "metrics":{"metric.demo.total":{"unique_id":"metric.demo.total","name":"total","package_name":"demo",
            "resource_type":"metric","type":"sum","depends_on":{"nodes":["model.demo.orders"]}}}
    });
    let load = |doc: &Value| {
        project.write("target/manifest.json", &doc.to_string());
        project.read("strict").unwrap()
    };
    let w = load(&manifest);
    let source = node(&w, "source.demo.raw.orders");
    assert_eq!(
        source["classification"],
        json!({"domain":"configured","layer":"source"})
    );
    assert_eq!(source["ownership"]["team"], "data");
    let meta = &data(source)["resource"]["resolvedGovernanceMeta"];
    assert_eq!(meta["publicInterface"], false);
    assert_eq!(meta["provenance"]["domain"], "config.meta.governance");
    assert_eq!(meta["provenance"]["layer"], "source.meta.governance");
    assert_eq!(w["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(w["relations"].as_array().unwrap().len(), 1);
    let test = &data(&w)["testEvidence"][0];
    assert_eq!(test["testType"], "unique");
    assert_eq!(test["targetNodeIds"], json!(["model.demo.orders"]));
    let metric = &data(&w)["semanticResources"][0];
    assert_eq!(metric["canonicalNodeId"], "metric.demo.total");
    assert_eq!(metric["payload"], manifest["metrics"]["metric.demo.total"]);
    manifest["nodes"].as_object_mut().unwrap().sort_keys();
    assert_eq!(load(&manifest), w);
}

#[test]
fn input_diagnostics_identify_configured_fields() {
    for (paths, field, code) in [
        (json!({}), "paths.projectDir", "missing_project_directory"),
        (
            json!({"projectDir":"missing"}),
            "paths.projectDir",
            "missing_project_directory",
        ),
        (
            json!({"dbtProjectPath":"wrong.yml"}),
            "paths.dbtProjectPath",
            "invalid_dbt_project_path",
        ),
        (
            json!({"projectDir":"simple-project","dbtProjectPath":"metadata-rich/dbt_project.yml"}),
            "paths.dbtProjectPath",
            "inconsistent_project_inputs",
        ),
        (
            json!({"projectDir":"simple-project","manifestPath":42}),
            "paths.manifestPath",
            "missing_artifact_path",
        ),
    ] {
        let d = extract(&fixtures(), &json!({"paths":paths})).unwrap_err();
        assert_eq!(d[0]["inputField"], field);
        assert_eq!(d[0]["code"], format!("governance.dbt_adapter.{code}"));
    }
    let project = Project::new();
    assert_eq!(
        project.read("other").unwrap_err()[0]["inputField"],
        "options.validationMode"
    );
}

#[test]
fn both_modes_require_valid_artifacts_and_preserve_field_paths() {
    for mode in ["strict", "lenient"] {
        let p = Project::new();
        let error = |code: &str| {
            let d = p.read(mode).unwrap_err();
            assert_eq!(d[0]["inputField"], "paths.manifestPath");
            assert_eq!(d[0]["code"], format!("governance.dbt_adapter.{code}"));
            d
        };
        error("missing_artifact_file");
        assert!(!p.0.join("target/manifest.json").exists());
        p.write("target/manifest.json", "{");
        error("malformed_manifest_json");
        p.write("dbt_project.yml", "name: [");
        assert_eq!(
            error("malformed_manifest_json")[1]["code"],
            "governance.dbt_adapter.malformed_dbt_project_yaml"
        );
        p.write(
            "target/manifest.json",
            r#"{"metadata":{"dbt_schema_version":"catalog/v1.json"},"nodes":{}}"#,
        );
        let d = error("unsupported_manifest_shape");
        assert!(
            d[0]["path"]
                .as_str()
                .unwrap()
                .ends_with("#/metadata/dbt_schema_version")
        );
        assert!(
            d[1]["path"]
                .as_str()
                .unwrap()
                .ends_with("#/metadata/project_name")
        );
        p.write("target/manifest.json", "{}");
        p.write("dbt_project.yml", "name: demo\nmodel-paths: [42]\n");
        let d = error("incomplete_manifest_field");
        assert!(d[1]["path"].as_str().unwrap().ends_with("#/nodes"));
        assert_eq!(d[2]["inputField"], "paths.dbtProjectPath");
        assert!(d[2]["path"].as_str().unwrap().ends_with("#/model-paths"));
    }
}
