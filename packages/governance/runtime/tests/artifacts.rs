use anarchitects_governance_core::composition::assess_subject;
use anarchitects_governance_runtime::{WorkspaceArtifact, load_environment};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Files(PathBuf);

impl Files {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "agov-artifacts-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, doc: &Value) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, doc.to_string()).unwrap();
        path
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn header() -> Value {
    json!({"version":1,"id":"shop","asOf":"2026-01-02T00:00:00Z","links":[],"requirements":[]})
}

fn source(path: &Path) -> WorkspaceArtifact<'_> {
    WorkspaceArtifact {
        path,
        source_id: "code",
        revision: "commit-7",
        authority: "discovered",
    }
}

#[test]
fn requires_an_explicit_environment_and_a_nonempty_selection() {
    let files = Files::new();
    let path = files.write("code.json", &json!({"id":"code","nodes":[],"relations":[]}));
    let sources = [source(&path)];
    assert_eq!(
        load_environment(header(), &[]).unwrap_err().code,
        "invalid_config"
    );
    for (field, value) in [
        ("version", json!(2)),
        ("id", json!(" ")),
        ("asOf", Value::Null),
        ("links", json!({})),
        ("requirements", Value::Null),
        ("inventories", json!([])),
    ] {
        let mut input = header();
        input[field] = value;
        assert_eq!(
            load_environment(input, &sources).unwrap_err().code,
            "invalid_config"
        );
    }
}

#[test]
fn loads_independent_files_into_the_same_core_subject_in_either_order() {
    for fixture in [
        include_str!("../../core/rust/tests/fixtures/composed-assessment.json"),
        include_str!("../../core/rust/tests/fixtures/core-migration.json"),
    ] {
        let files = Files::new();
        let expected: Value = serde_json::from_str(fixture).unwrap();
        let mut header = expected["environment"].clone();
        header.as_object_mut().unwrap().remove("inventories");
        let inventories = expected["environment"]["inventories"].as_array().unwrap();
        let paths: Vec<_> = inventories
            .iter()
            .enumerate()
            .map(|(i, m)| files.write(&format!("{i}.json"), &m["workspace"]))
            .collect();
        let mut sources: Vec<_> = inventories
            .iter()
            .zip(&paths)
            .map(|(m, path)| WorkspaceArtifact {
                path,
                source_id: m["sourceId"].as_str().unwrap(),
                revision: m["revision"].as_str().unwrap(),
                authority: m["authority"].as_str().unwrap(),
            })
            .collect();
        let mut loaded = load_environment(header.clone(), &sources).unwrap();
        sources.reverse();
        assert_eq!(load_environment(header, &sources).unwrap(), loaded);
        // The host selects by workspace ID after loading, independent of file order.
        for member in loaded["inventories"].as_array_mut().unwrap() {
            let original = inventories
                .iter()
                .find(|m| m["workspace"]["id"] == member["workspace"]["id"])
                .unwrap();
            if let Some(profile) = original.get("profile") {
                member["profile"] = profile.clone();
            }
        }
        let report =
            anarchitects_governance_runtime::assess_subject(json!({"environment": loaded}))
                .unwrap();
        assert_eq!(report["status"], "covered");
        assert_eq!(report["assessments"].as_array().unwrap().len(), 1);
        assert_eq!(report, assess_subject(&expected).unwrap());
    }
}

#[test]
fn normalizes_flat_outputs_without_joining_snapshots_or_resolving_endpoints() {
    let files = Files::new();
    let mut doc = json!({
        "workspaceId":"first", "workspaceName":"shop", "workspaceRoot":"same",
        "metadata":{"producer":1}, "extensions":{"sample":{"contractVersion":"1"}},
        "nodes":[{"id":"orders","evidence":[{"id":"trace","type":"sample"}]}],
        "relations":[{"id":"orders","sourceNodeId":"orders","targetNodeId":"orders",
            "metadata":{"type":"loop"},"authority":"declared","evidence":[{"id":"local"}]}],
        "capabilities":[{"id":"orders","version":"1"}],
        "diagnostics":[{"code":"partial","message":"Partial data"}]
    });
    let first = files.write("first.json", &doc);
    doc["workspaceId"] = json!("second");
    let second = files.write("second.json", &doc);
    let mut header = header();
    header["links"] = json!([{
        "id":"mapping","kind":"review","sourceId":"review","revision":"1","authority":"inferred",
        "from":{"workspaceId":"first","nodeId":"orders"},
        "to":{"workspaceId":"second","nodeId":"missing"}
    }]);
    let loaded = load_environment(
        header,
        &[
            source(&first),
            WorkspaceArtifact {
                revision: "commit-8",
                ..source(&second)
            },
        ],
    )
    .unwrap();
    let workspace = &loaded["inventories"][1]["workspace"];
    assert_eq!(workspace["id"], "second");
    assert_eq!(workspace["nodes"][0]["kind"], "unknown");
    assert_eq!(
        workspace["nodes"][0]["evidence"],
        doc["nodes"][0]["evidence"]
    );
    for field in ["metadata", "authority", "evidence"] {
        assert_eq!(workspace["relations"][0][field], doc["relations"][0][field]);
    }
    for field in ["metadata", "extensions", "capabilities", "diagnostics"] {
        assert_eq!(workspace[field], doc[field]);
    }
    let report = assess_subject(&json!({"environment": loaded})).unwrap();
    assert_eq!(report["status"], "invalid");
    assert_eq!(report["diagnostics"][0]["code"], "unknown-node");
    assert_eq!(report["diagnostics"][0]["at"]["linkId"], "mapping");
}

#[test]
fn rejects_missing_and_duplicate_producer_ids_before_normalization() {
    let files = Files::new();
    let mut doc = json!({"workspaceId":"a","nodes":[],"relations":[]});
    for field in ["nodes", "relations", "capabilities"] {
        for records in [
            json!([{}]),
            json!([{"id":" "}]),
            json!([{"id":"x"},{"id":"x"}]),
        ] {
            doc[field] = records;
            let path = files.write("raw.json", &doc);
            let err = load_environment(header(), &[source(&path)]).unwrap_err();
            assert!(err.message.contains(field), "{err:?}");
            assert_eq!(err.details["sourceId"], "code");
        }
        doc[field] = json!([]);
    }
    let first = files.write("first.json", &doc);
    let second = files.write("second.json", &doc);
    let err = load_environment(header(), &[source(&first), source(&second)]).unwrap_err();
    assert!(err.message.contains("Duplicate workspace ID"));
    assert_eq!(err.details["filePath"], json!(second));
}

#[test]
fn a_bad_second_source_fails_the_whole_load_with_its_location() {
    let files = Files::new();
    let good = files.write(
        "good.json",
        &json!({"workspaceId":"ok","nodes":[],"relations":[]}),
    );
    let bad = files.0.join("bad.json");
    let check = |artifact: WorkspaceArtifact| {
        let first = WorkspaceArtifact {
            source_id: "intent",
            ..source(&good)
        };
        let err = load_environment(header(), &[first, artifact]).unwrap_err();
        assert_eq!(err.code, "workspace_load_failed");
        assert_eq!(err.details["filePath"], json!(artifact.path));
        assert_eq!(err.details["sourceId"], artifact.source_id);
    };
    check(source(&bad));
    check(source(&files.0));
    fs::write(&bad, "{").unwrap();
    check(source(&bad));
    for value in [
        json!({"nodes":[],"relations":[]}),
        json!({"workspaceId":" ","nodes":[],"relations":[]}),
        json!({"id":"a","workspaceId":"b","nodes":[],"relations":[]}),
        json!({"id":"bad","nodes":{},"relations":[]}),
        json!({"id":"bad","nodes":[],"relations":[],"diagnostics":{}}),
    ] {
        files.write("bad.json", &value);
        check(source(&bad));
    }
    files.write(
        "bad.json",
        &json!({"workspaceId":"other","nodes":[],"relations":[]}),
    );
    check(WorkspaceArtifact {
        source_id: "",
        ..source(&bad)
    });
    check(WorkspaceArtifact {
        revision: " ",
        ..source(&bad)
    });
    check(WorkspaceArtifact {
        authority: "",
        ..source(&bad)
    });
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&bad, fs::Permissions::from_mode(0)).unwrap();
        // Privileged test runners can still read mode 000 files.
        if fs::File::open(&bad).is_err() {
            check(source(&bad));
        }
    }
}
