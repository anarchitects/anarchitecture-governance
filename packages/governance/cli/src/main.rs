//! Standalone host. Executable integrations require an operator-selected host.
mod architecture;
mod args;
mod environment;
mod input;
mod native;
mod report;
use anarchitects_governance_runtime::validate;

use anarchitects_governance_core::assessment::assessment_artifacts;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::{Command, ExitCode},
};

struct Failure {
    exit: u8,
    error: Value,
}
type Result<T> = std::result::Result<T, Failure>;

impl Failure {
    fn new(exit: u8, code: &str, message: impl Into<String>) -> Self {
        Self {
            exit,
            error: json!({"code":format!("agov.cli.{code}"),"message":message.into()}),
        }
    }
    fn details(mut self, data: Value) -> Self {
        self.error["details"] = data;
        self
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code.into(),
        Err(failure) => {
            let _ = writeln!(io::stderr(), "{:#}", json!({"error":failure.error}));
            failure.exit.into()
        }
    }
}

fn run() -> Result<u8> {
    let argv = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| Failure::new(2, "invalid_config", "Arguments must be UTF-8."))
        })
        .collect::<Result<Vec<_>>>()?;
    let Some(options) = args::parse(&argv)? else {
        return Ok(0);
    };
    let request = options.resolve()?;
    if matches!(request.source, args::Source::Node) {
        return node_host(&argv);
    }
    let report = execute(&request)?;
    let code = match (report["success"].as_bool(), request.command.as_str()) {
        (_, "reconcile" | "explain" | "plan") => report["gate"]["exitCode"].as_u64().unwrap() as u8,
        (Some(false), "assess") if report["status"] == "invalid" => 2,
        (Some(false), "check" | "assess") => 1,
        (Some(false), _) => 2,
        _ => 0,
    };
    let output = report::render(&report, &request.format);
    if let Some(path) = request.output {
        fs::write(&path, output).map_err(|e| {
            Failure::new(2, "output_write_failed", e.to_string()).details(json!({"filePath":path}))
        })?;
    } else {
        writeln!(io::stdout(), "{output}")
            .map_err(|e| Failure::new(2, "output_write_failed", e.to_string()))?;
    }
    Ok(code)
}

fn node_host(argv: &[String]) -> Result<u8> {
    // Only the operator can choose the executable. Never evaluate a shell command
    // or select a binary from an untrusted repository's config or node_modules.
    let script = env::var_os("AGOV_NODE_CLI")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .ok_or_else(|| Failure::new(
            3,
            "adapter_not_found",
            concat!(
                "Register a native adapter with AGOV_ADAPTER_<NAME>. For JavaScript, ",
                "set AGOV_NODE_CLI to the absolute path of its dist/bin/agov.js or use the npm CLI."
            ),
        ))?;
    let status = Command::new("node")
        .arg(script)
        .args(argv)
        .status()
        .map_err(|e| {
            Failure::new(
                3,
                "host_unavailable",
                format!("Cannot start Node.js compatibility host: {e}"),
            )
        })?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(3))
}

fn execute(request: &args::Request) -> Result<Value> {
    let command = request.command.as_str();
    if let Some(path) = &request.profile
        && command == "profile validate"
    {
        return input::profile(path, true);
    }
    let validate = command == "workspace validate";
    let (workspace, profile, integration) = match &request.source {
        args::Source::Architecture {
            environment,
            plan,
            expectation,
            context,
            fail_on,
        } => {
            return architecture::run(
                command,
                environment,
                plan,
                expectation.as_deref(),
                fail_on,
                context.as_deref(),
            );
        }
        args::Source::Environment(path) => return environment::assess(path),
        args::Source::Workspace(path) => {
            let path = path.as_ref().ok_or_else(|| {
                Failure::new(
                    2,
                    "missing_workspace_or_adapter",
                    "Pass --workspace <path> or configure an adapter.",
                )
            })?;
            let profile = request
                .profile
                .as_deref()
                .map(|p| input::profile(p, false))
                .transpose()?;
            (input::workspace(path, validate)?, profile, None)
        }
        args::Source::Integration(host) => {
            native::enable_cancellation()?;
            if validate {
                return native::check_workspace(host);
            }
            let (workspace, defaults) = host.load()?;
            let profile = if matches!(command, "inspect" | "dependencies") {
                None
            } else {
                Some(native::profile(request.profile.as_deref(), defaults)?)
            };
            (workspace, profile, Some(host))
        }
        args::Source::Node => unreachable!("Node host owns the complete invocation"),
    };
    if validate {
        return Ok(workspace);
    }
    let Some(profile) = profile else {
        let mut result = report::inventory(command, &workspace, &request.filters);
        if let Some(host) = integration
            && command == "inspect"
        {
            result["adapterPackage"] = json!(host.id);
            result["adapter"]["id"] = json!(host.id);
        }
        return Ok(result);
    };
    let artifacts = if let Some(host) = integration {
        host.assess(workspace, &profile, request.include_top_signals)?
    } else {
        assessment_artifacts(&json!({
            "workspace":workspace,"profile":profile,
            "includeTopSignals":request.include_top_signals,
            "capabilities":workspace["capabilities"],"diagnostics":workspace["diagnostics"]
        }))
        .map_err(|e| Failure::new(3, "unhandled_error", e.to_string()))?
    };
    Ok(report::assessed(
        command,
        &artifacts,
        &profile,
        &request.filters,
    ))
}
