use super::{diagnostic, text};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) struct Artifacts {
    pub paths: Value,
    pub manifest: Value,
    pub project: Value,
}

const CONFIG: &str = "dbt_project.yml";
const PROJECT: &str = "paths.dbtProjectPath";
const MANIFEST: &str = "paths.manifestPath";

fn error(
    code: &str,
    message: impl Into<String>,
    hint: &str,
    field: &str,
    path: Option<&str>,
) -> Value {
    let mut issue = diagnostic(code, message, hint);
    issue["inputField"] = json!(field);
    if let Some(path) = path {
        issue["path"] = json!(path);
    }
    issue
}

// Lexical resolution preserves the caller's symlink spelling in provenance.
pub(super) fn resolve(base: &Path, path: &str) -> PathBuf {
    let mut result = PathBuf::new();
    for component in base.join(path).components() {
        match component {
            Component::CurDir => (),
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other),
        }
    }
    result
}

fn paths(base: &Path, input: &Value) -> Result<Value, Vec<Value>> {
    let base = std::path::absolute(base).map_err(|e| {
        vec![error(
            "missing_project_directory",
            format!("Cannot resolve the working directory: {e}"),
            "Provide an accessible local working directory.",
            "paths.projectDir",
            base.to_str(),
        )]
    })?;
    let mut errors = vec![];
    let mut paths = json!({});
    for key in [
        "projectDir",
        "dbtProjectPath",
        "manifestPath",
        "catalogPath",
        "runResultsPath",
        "sourcesPath",
    ] {
        if let Some(value) = input.get(key) {
            if let Some(s) = text(value) {
                let resolved = resolve(&base, s);
                if let Some(path) = resolved.to_str() {
                    paths[key] = json!(path);
                } else {
                    errors.push(error(
                        "invalid_artifact_path",
                        "Artifact paths must be UTF-8.",
                        "Select a UTF-8 path.",
                        &format!("paths.{key}"),
                        None,
                    ));
                }
            } else {
                errors.push(error(
                    "missing_artifact_path",
                    format!("Expected a non-empty path for {key}."),
                    "Provide an explicit local path.",
                    &format!("paths.{key}"),
                    None,
                ));
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let explicit = paths["dbtProjectPath"].as_str().map(Path::new);
    let supplied = paths["projectDir"].as_str().map(Path::new);
    let root = supplied.or_else(|| explicit.and_then(Path::parent));
    if supplied.is_some_and(|p| !p.is_dir()) || root.is_none() {
        errors.push(error(
            "missing_project_directory",
            "Adapter input must provide an existing dbt project directory or an explicit dbt_project.yml path.",
            "Provide a valid projectDir input or an explicit dbtProjectPath that points to dbt_project.yml.",
            "paths.projectDir",
            paths["projectDir"].as_str(),
        ));
    }
    if let Some(root) = root {
        let config = explicit
            .map(Path::to_owned)
            .unwrap_or_else(|| root.join(CONFIG));
        let file = config.to_string_lossy();
        if config.file_name().is_none_or(|s| s != CONFIG) {
            errors.push(error(
                "invalid_dbt_project_path",
                format!("Explicit dbt project path \"{file}\" must point to a file named \"dbt_project.yml\"."),
                "Pass the absolute or relative path to a file named dbt_project.yml.",
                PROJECT,
                Some(&file),
            ));
        } else if !config.is_file() && (explicit.is_some() || root.is_dir()) {
            errors.push(error(
                "missing_dbt_project_file",
                format!(
                    "No dbt_project.yml file was found for project directory \"{}\".",
                    root.display()
                ),
                "Ensure the directory contains dbt_project.yml or pass an explicit dbtProjectPath.",
                if explicit.is_some() {
                    PROJECT
                } else {
                    "paths.projectDir"
                },
                root.to_str(),
            ));
        } else if config.parent() != Some(root) && root.is_dir() {
            let mut issue = error(
                "inconsistent_project_inputs",
                "Provided projectDir and dbtProjectPath do not resolve to the same dbt project directory.",
                "Align projectDir and dbtProjectPath so they refer to the same dbt project.",
                PROJECT,
                Some(&file),
            );
            issue["details"] = json!({"projectDir":root,"dbtProjectPath":config});
            errors.push(issue);
        }
        let manifest = root.join("target").join("manifest.json");
        paths["projectDir"] = json!(root);
        paths["dbtProjectPath"] = json!(config);
        if paths.get("manifestPath").is_none() {
            paths["manifestPath"] = json!(manifest);
        }
    }
    if errors.is_empty() {
        Ok(paths)
    } else {
        Err(errors)
    }
}

pub(super) fn load(base: &Path, input: &Value) -> Result<Artifacts, Vec<Value>> {
    if let Some(mode) = input["options"].get("validationMode")
        && !matches!(mode.as_str(), Some("strict" | "lenient"))
    {
        return Err(vec![error(
            "invalid_validation_mode",
            "adapter.options.validationMode must be \"strict\" or \"lenient\".",
            "Choose strict or lenient.",
            "options.validationMode",
            None,
        )]);
    }
    let paths = paths(base, &input["paths"])?;
    let mut errors = vec![];
    let manifest = read(
        paths["manifestPath"].as_str().unwrap(),
        MANIFEST,
        &mut errors,
    );
    let project = read(
        paths["dbtProjectPath"].as_str().unwrap(),
        PROJECT,
        &mut errors,
    );
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Artifacts {
        paths,
        manifest,
        project,
    })
}

fn read(file: &str, field: &str, errors: &mut Vec<Value>) -> Value {
    let path = Path::new(file);
    let name = if field == MANIFEST {
        "manifest.json"
    } else {
        CONFIG
    };
    if !path.is_file() {
        errors.push(error(
            "missing_artifact_file",
            format!("Required artifact \"{name}\" was not found at \"{file}\"."),
            format!("Ensure {name} exists at the provided path before invoking the adapter.")
                .as_str(),
            field,
            Some(file),
        ));
        return Value::Null;
    }
    let bytes = match fs::read(path) {
        Ok(data) => data,
        Err(e) => {
            errors.push(error(
                "artifact_read_failed",
                format!("Cannot read {name}: {e}"),
                "Check local file access.",
                field,
                Some(file),
            ));
            return Value::Null;
        }
    };
    if field == MANIFEST {
        match serde_json::from_slice(&bytes) {
            Ok(doc) => {
                validate_manifest(&doc, file, errors);
                doc
            }
            Err(_) => {
                errors.push(error(
                    "malformed_manifest_json",
                    format!("Failed to parse manifest JSON file \"{file}\"."),
                    "Regenerate manifest.json or provide a valid JSON manifest artifact.",
                    MANIFEST,
                    Some(file),
                ));
                Value::Null
            }
        }
    } else {
        match serde_yaml_ng::from_slice(&bytes) {
            Ok(doc) => project_fields(&doc, file, errors),
            Err(_) => {
                errors.push(error(
                    "malformed_dbt_project_yaml",
                    format!("Failed to parse dbt project YAML file \"{file}\"."),
                    "Fix the YAML syntax in dbt_project.yml or provide a valid project configuration file.",
                    PROJECT,
                    Some(file),
                ));
                Value::Null
            }
        }
    }
}

fn validate_manifest(doc: &Value, file: &str, errors: &mut Vec<Value>) {
    let mut problem = |missing: bool, field: &str, message: &str| {
        let path = if field.is_empty() {
            file.to_owned()
        } else {
            format!("{file}#/{field}")
        };
        let (code, hint) = if missing {
            (
                "incomplete_manifest_field",
                "Regenerate the manifest so required fields are present and populated.",
            )
        } else {
            (
                "unsupported_manifest_shape",
                "Provide a dbt manifest artifact with the minimum supported object structure.",
            )
        };
        let mut d = error(code, message, hint, MANIFEST, Some(&path));
        d["details"] = json!({"manifestPath":file});
        if missing {
            d["details"]["fieldPath"] = json!(path);
        }
        errors.push(d);
    };
    if !doc.is_object() {
        problem(false, "", "dbt manifest must be a JSON object.");
        return;
    }
    let meta = &doc["metadata"];
    if !meta.is_object() {
        problem(
            true,
            "metadata",
            "dbt manifest must define a metadata object.",
        );
    } else {
        let schema = "metadata/dbt_schema_version";
        match meta["dbt_schema_version"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            None => problem(
                true,
                schema,
                "dbt manifest metadata.dbt_schema_version is required.",
            ),
            Some(s) if !supported_schema(s) => problem(
                false,
                schema,
                &format!("dbt manifest schema version \"{s}\" is not supported."),
            ),
            _ => (),
        }
        if text(&meta["project_name"]).is_none() {
            problem(
                true,
                "metadata/project_name",
                "dbt manifest metadata.project_name is required.",
            );
        }
    }
    if doc.get("nodes").is_none() {
        problem(true, "nodes", "dbt manifest nodes collection is required.");
    } else if !doc["nodes"].is_object() {
        problem(
            false,
            "nodes",
            "dbt manifest nodes collection must be an object.",
        );
    }
    for field in ["sources", "parent_map", "child_map"] {
        if doc.get(field).is_some_and(|v| !v.is_object()) {
            problem(
                false,
                field,
                &format!("dbt manifest {field} collection must be an object when provided."),
            );
        }
    }
}

fn supported_schema(schema: &str) -> bool {
    let mut parts = schema.rsplit('/');
    let version = parts
        .next()
        .and_then(|s| s.strip_prefix('v'))
        .and_then(|s| s.strip_suffix(".json"));
    parts.next() == Some("manifest")
        && version.is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn project_fields(doc: &Value, file: &str, errors: &mut Vec<Value>) -> Value {
    let mut invalid = |key: &str, msg: &str| {
        let path = if key.is_empty() {
            file.to_owned()
        } else {
            format!("{file}#/{key}")
        };
        let mut d = error(
            "invalid_dbt_project_config",
            msg,
            "Fix the dbt project configuration so required fields have the expected types.",
            PROJECT,
            Some(&path),
        );
        d["details"] = json!({"dbtProjectPath":file});
        errors.push(d);
    };
    if !doc.is_object() {
        invalid("", "dbt_project.yml must define a YAML object.");
        return Value::Null;
    }
    if text(&doc["name"]).is_none() {
        invalid(
            "name",
            "dbt_project.yml must define a non-empty project name.",
        );
        return Value::Null;
    }
    let mut project = json!({"name":doc["name"]});
    if let Some(version) = doc.get("version") {
        project["version"] = version.clone();
    }
    if let Some(profile) = text(&doc["profile"]) {
        project["profile"] = json!(profile);
    }
    if let Some(version) = doc.get("config-version") {
        if version.is_number() {
            project["configVersion"] = version.clone();
        } else {
            invalid(
                "config-version",
                "dbt_project.yml field \"config-version\" must be a number when provided.",
            );
        }
    }
    for kind in ["model", "seed", "snapshot", "analysis", "macro", "test"] {
        let key = format!("{kind}-paths");
        if let Some(paths) = doc.get(&key) {
            if paths
                .as_array()
                .is_some_and(|a| a.iter().all(|p| text(p).is_some()))
            {
                project[format!("{kind}Paths")] = paths.clone();
            } else {
                invalid(
                    &key,
                    &format!(
                        "dbt_project.yml field \"{key}\" must be an array of non-empty strings when provided."
                    ),
                );
            }
        }
    }
    project
}
