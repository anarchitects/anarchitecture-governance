use crate::{Failure, Result};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const COMMANDS: &[&str] = &[
    "assess",
    "reconcile",
    "explain",
    "plan",
    "check",
    "inspect",
    "dependencies",
    "metrics",
    "recommendations",
    "signals",
    "violations",
    "profile validate",
    "workspace validate",
];
const CONFIG: &[&str] = &["agov.config.json", "governance.config.json"];
const PROFILES: &[&str] = &[
    "tools/governance/profiles/default.json",
    "tools/governance/profile.json",
    "governance.profile.json",
    "agov.profile.json",
];
const WORKSPACES: &[&str] = &[
    "governance.workspace.json",
    "agov.workspace.json",
    "tools/governance/workspace.json",
];

pub struct Options {
    command: String,
    flags: Value,
    filters: Value,
    top: bool,
}

pub struct Request {
    pub command: String,
    pub profile: Option<PathBuf>,
    pub source: Source,
    pub output: Option<PathBuf>,
    pub format: String,
    pub filters: Value,
    pub include_top_signals: bool,
}

pub enum Source {
    Workspace(Option<PathBuf>),
    Environment(PathBuf),
    Architecture {
        environment: PathBuf,
        plan: PathBuf,
        expectation: Option<String>,
        context: Option<PathBuf>,
        fail_on: String,
    },
    Integration(Box<crate::native::Integration>),
    Node,
}

fn filter_names(command: &str) -> &'static [&'static str] {
    match command {
        "inspect" => &["project", "domain", "layer", "type"],
        "dependencies" => &["source", "target", "project", "type"],
        "violations" => &["severity", "rule", "category", "project", "source-plugin"],
        "recommendations" => &["priority"],
        "signals" => &["source", "type", "severity"],
        "metrics" => &["family", "metric", "weakest"],
        _ => &[],
    }
}

fn architecture(command: &str) -> bool {
    matches!(command, "reconcile" | "explain" | "plan")
}

fn flags(command: &str) -> Vec<&'static str> {
    if architecture(command) {
        let mut keys = vec!["environment", "plan", "fail-on", "format", "output"];
        if command == "explain" {
            keys.push("expectation");
        } else if command == "plan" {
            keys.push("remediation-context");
        }
        return keys;
    }
    let mut keys = vec!["config", "format", "output"];
    if command == "assess" {
        keys.push("environment");
    }
    if command != "profile validate" {
        keys.extend(["workspace", "root", "adapter"]);
    }
    if !matches!(command, "workspace validate" | "inspect" | "dependencies") {
        keys.push("profile");
    }
    keys
}

fn invalid(message: impl Into<String>) -> Failure {
    Failure::new(2, "invalid_config", message)
}

pub fn parse(argv: &[String]) -> Result<Option<Options>> {
    let mut args = argv.iter().map(String::as_str);
    let command = match args.next() {
        None | Some("help" | "--help" | "-h") => {
            println!(
                "agov <command> [options]\n{}\nUse agov <command> --help or agov --version.",
                COMMANDS.join(", ")
            );
            return Ok(None);
        }
        Some("version" | "--version" | "-v") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        }
        Some(name @ ("workspace" | "profile")) if args.next() == Some("validate") => {
            format!("{name} validate")
        }
        Some(name) if COMMANDS.contains(&name) => name.to_owned(),
        Some(name) => {
            return Err(Failure::new(
                2,
                "unknown_command",
                format!("Unknown agov command {name:?}."),
            ));
        }
    };
    let allowed = flags(&command);
    let filters = filter_names(&command);
    let mut options = Options {
        command,
        flags: json!({}),
        filters: json!({}),
        top: false,
    };
    while let Some(arg) = args.next() {
        if matches!(arg, "-h" | "--help") {
            if architecture(&options.command) {
                let (focus, formats) = match options.command.as_str() {
                    "plan" => (
                        " [--remediation-context <review.json>]",
                        "json|markdown|github",
                    ),
                    "explain" => (" --expectation <id>", "json|markdown"),
                    _ => ("", "json|markdown"),
                };
                println!(
                    "agov {} --environment <manifest.json> --plan <plan.json>{focus}\n  [--format {formats}] [--output <file>] [--fail-on both|violation|unverified|none]\nDefaults: json, both. All views check the entire plan. No actions are executed.\nExit codes: 0 passed, 1 violation, 2 configuration, 3 source failure, 4 incomplete evidence.",
                    options.command
                );
                return Ok(None);
            }
            println!("agov {} [options]", options.command);
            for name in allowed.iter().chain(filters) {
                if *name == "environment" {
                    println!(
                        "  --environment <manifest.json>  JSON only, optional --output, no discovery"
                    );
                } else {
                    println!("  --{name} <value>");
                }
            }
            if options.command == "assess" {
                println!("  --include-top-signals");
            }
            println!(
                "Formats: text (default), table, markdown, json.\nSet AGOV_ADAPTER_<NAME> to an absolute executable path for --adapter <name>. JavaScript integrations require AGOV_NODE_CLI."
            );
            return Ok(None);
        }
        if arg == "--include-top-signals" && options.command == "assess" {
            options.top = true;
            continue;
        }
        let key = arg.strip_prefix("--").unwrap_or("");
        if !allowed.contains(&key) && !filters.contains(&key) {
            return Err(Failure::new(
                2,
                "unknown_option",
                format!("Unknown agov option {arg:?}."),
            ));
        }
        let value = args
            .next()
            .filter(|v| !v.starts_with("--") && !v.trim().is_empty())
            .ok_or_else(|| {
                Failure::new(
                    2,
                    "missing_option_value",
                    format!("Expected a value for {arg}."),
                )
            })?;
        if allowed.contains(&key) {
            if key == "environment" && options.flags.get(key).is_some() {
                return Err(invalid("Select only one environment."));
            }
            if architecture(&options.command) && options.flags.get(key).is_some() {
                return Err(invalid(format!("Pass {arg} only once.")));
            }
            options.flags[key] = json!(value);
            continue;
        }
        let valid = match key {
            "severity" => matches!(value, "error" | "warning" | "info"),
            "priority" => matches!(value, "high" | "medium" | "low"),
            "type" if options.command == "dependencies" => {
                matches!(value, "static" | "dynamic" | "implicit" | "unknown")
            }
            _ => true,
        };
        if !valid {
            return Err(invalid(format!("Invalid {arg} value {value:?}.")));
        }
        let name = match key {
            "project" if options.command == "violations" => "subject",
            "source-plugin" => "sourcePlugin",
            _ => key,
        };
        options.filters[name] = if key == "weakest" {
            json!(value.parse::<usize>().map_err(|_| Failure::new(
                2,
                "missing_option_value",
                "--weakest needs a non-negative integer."
            ))?)
        } else {
            json!(value)
        };
    }
    Ok(Some(options))
}

fn discover(root: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
}

fn config(path: &Path) -> Result<Value> {
    let bytes =
        fs::read(path).map_err(|e| invalid(format!("Cannot read {}: {e}", path.display())))?;
    let data: Value = serde_json::from_slice(&bytes)
        .map_err(|e| Failure::new(2, "invalid_json", format!("{}: {e}", path.display())))?;
    if !data.is_object() {
        return Err(invalid("Expected a JSON configuration object."));
    }
    for key in ["profile", "root", "workspace", "format", "adapter"] {
        if data
            .get(key)
            .is_some_and(|v| v.as_str().is_none_or(|s| s.trim().is_empty()))
        {
            return Err(invalid(format!("Expected a non-empty {key} string.")));
        }
    }
    for key in ["adapterOptions", "extensionOptions"] {
        if data.get(key).is_some_and(|v| {
            v.as_object()
                .is_none_or(|map| map.values().any(|entry| !entry.is_object()))
        }) {
            return Err(invalid(format!("Expected named objects in {key}.")));
        }
    }
    for key in ["extensions", "adapters"] {
        if data.get(key).is_some_and(|v| {
            v.as_array().is_none_or(|list| {
                list.iter()
                    .any(|entry| entry.as_str().is_none_or(|s| s.trim().is_empty()))
            })
        }) {
            return Err(invalid(format!("Expected package names in {key}.")));
        }
    }
    Ok(data)
}

fn candidates(root: &Path) -> bool {
    let Some(package) = fs::read(root.join("package.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return false;
    };
    ["agov", "governance"].iter().any(|key| {
        package[key]["adapters"].as_array().is_some_and(|a| {
            a.iter()
                .any(|s| s.as_str().is_some_and(|v| !v.trim().is_empty()))
        })
    })
}

impl Options {
    pub fn resolve(self) -> Result<Request> {
        let cwd = env::current_dir().map_err(|e| invalid(e.to_string()))?;
        let explicit = |key: &str| self.flags[key].as_str().map(|s| cwd.join(s));
        // An environment declares all its inputs. Never discover local defaults
        // or dispatch to an adapter or the Node host for this request.
        if architecture(&self.command) {
            let required = |key: &str| {
                self.flags[key]
                    .as_str()
                    .ok_or_else(|| invalid(format!("Missing --{key}.")))
            };
            let format = self.flags["format"].as_str().unwrap_or("json");
            let fail_on = self.flags["fail-on"].as_str().unwrap_or("both");
            match (self.command.as_str(), format) {
                (_, "json" | "markdown") | ("plan", "github") => {}
                ("plan", _) => return Err(invalid("Use --format json, markdown or github.")),
                _ => return Err(invalid("Use --format json or markdown.")),
            }
            if !matches!(fail_on, "both" | "violation" | "unverified" | "none") {
                return Err(invalid(
                    "Use --fail-on both, violation, unverified or none.",
                ));
            }
            let source = Source::Architecture {
                environment: cwd.join(required("environment")?),
                plan: cwd.join(required("plan")?),
                context: explicit("remediation-context"),
                expectation: if self.command == "explain" {
                    Some(required("expectation")?.to_owned())
                } else {
                    None
                },
                fail_on: fail_on.to_owned(),
            };
            return Ok(Request {
                command: self.command,
                profile: None,
                source,
                output: explicit("output"),
                format: format.to_owned(),
                filters: self.filters,
                include_top_signals: false,
            });
        }
        if let Some(manifest) = explicit("environment") {
            if self.top
                || ["workspace", "adapter", "root", "profile", "config"]
                    .iter()
                    .any(|key| self.flags.get(*key).is_some())
                || self
                    .flags
                    .get("format")
                    .is_some_and(|format| format != "json")
            {
                return Err(invalid(
                    "Use --environment only with --format json and/or --output.",
                ));
            }
            return Ok(Request {
                command: self.command,
                profile: None,
                source: Source::Environment(manifest),
                output: explicit("output"),
                format: "json".into(),
                filters: self.filters,
                include_top_signals: false,
            });
        }
        let config_path = explicit("config")
            .or_else(|| explicit("root").and_then(|p| discover(&p, CONFIG)))
            .or_else(|| discover(&cwd, CONFIG));
        let base = config_path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(&cwd);
        let data = config_path
            .as_deref()
            .map(config)
            .transpose()?
            .unwrap_or_default();
        let path = |key: &str| explicit(key).or_else(|| data[key].as_str().map(|s| base.join(s)));
        let root = path("root").unwrap_or(cwd.clone());
        let format = self.flags["format"]
            .as_str()
            .or(data["format"].as_str())
            .unwrap_or("text");
        if !matches!(format, "json" | "text" | "markdown" | "table") {
            return Err(Failure::new(
                2,
                "unsupported_format",
                "Use text, table, markdown or json.",
            ));
        }
        let explicit_adapter = self.flags.get("adapter").is_some();
        let explicit_workspace = self.flags.get("workspace").is_some();
        if explicit_adapter && explicit_workspace {
            return Err(Failure::new(
                2,
                "ambiguous_workspace_and_adapter",
                "Choose --workspace or --adapter.",
            ));
        }
        let configured =
            data.get("adapter").is_some() || !crate::input::list(&data["adapters"]).is_empty();
        let workspace = path("workspace");
        if self.command != "profile validate"
            && !explicit_workspace
            && !explicit_adapter
            && configured
            && workspace.is_some()
        {
            return Err(invalid("Configure one workspace or adapter input."));
        }
        if explicit_adapter && workspace.is_some() {
            return Err(invalid(
                "Remove the configured workspace before selecting --adapter.",
            ));
        }
        let adapter = self.flags.get("adapter").or_else(|| data.get("adapter"));
        let integration = if self.command != "profile validate"
            && !explicit_workspace
            && let Some(id) = adapter.and_then(Value::as_str)
        {
            crate::native::Integration::resolve(id, &data, base, &root)?
        } else {
            None
        };
        let needs_profile = flags(&self.command).contains(&"profile");
        let profile = if needs_profile {
            let found = path("profile").or_else(|| discover(&root, PROFILES));
            if found.is_none()
                && integration.is_none()
                && (adapter.is_none() || self.command == "profile validate" || explicit_workspace)
            {
                return Err(Failure::new(
                    2,
                    "missing_profile",
                    "Pass --profile <path> or supply governance.profile.json.",
                ));
            }
            found
        } else {
            None
        };
        let source = if let Some(selected) = integration {
            Source::Integration(Box::new(
                selected.with_cancellation(crate::native::cancelled),
            ))
        } else if self.command != "profile validate"
            && (explicit_adapter
                || (workspace.is_none() && (configured || candidates(&root)))
                || (needs_profile && !crate::input::list(&data["extensions"]).is_empty()))
        {
            Source::Node
        } else {
            Source::Workspace(workspace.or_else(|| discover(&root, WORKSPACES)))
        };
        Ok(Request {
            command: self.command,
            profile,
            source,
            output: explicit("output"),
            format: format.to_owned(),
            filters: self.filters,
            include_top_signals: self.top,
        })
    }
}
