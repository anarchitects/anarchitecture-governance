//! Bound both directions of the process exchange. A worker can stop reading
//! stdin, close stdout early or keep writing after a valid-looking response.
use crate::{Error, Result};
use serde_json::Value;
use std::{
    io::{self, BufWriter, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const TIMEOUT: Duration = Duration::from_secs(30);
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn unavailable(e: io::Error) -> Error {
    Error::new("host_unavailable", format!("Integration I/O failed: {e}"))
}

pub fn exchange(
    program: &Path,
    request: Value,
    cancelled: impl Fn() -> bool,
    timeout: Duration,
    limit: u64,
) -> Result<Vec<u8>> {
    let start = Instant::now();
    let mut child = Command::new(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(unavailable)?;
    let stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    // Never block the supervising thread on a pipe, including during cleanup.
    let writer = thread::spawn(move || -> io::Result<()> {
        let mut pipe = BufWriter::new(stdin);
        serde_json::to_writer(&mut pipe, &request)?;
        pipe.flush()
    });
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let mut reader = Some(reader);
    let mut response = None;
    let result = (|| loop {
        if cancelled() {
            return Err(Error::new("adapter_cancelled", "Integration cancelled."));
        }
        if start.elapsed() >= timeout {
            return Err(Error::new(
                "adapter_timeout",
                format!("Integration exceeded {timeout:?}."),
            ));
        }
        if reader.as_ref().is_some_and(thread::JoinHandle::is_finished) {
            let bytes = reader
                .take()
                .unwrap()
                .join()
                .map_err(|_| crate::protocol("Adapter output failed."))?
                .map_err(unavailable)?;
            if bytes.len() as u64 > limit {
                return Err(Error::new(
                    "adapter_output_limit",
                    format!("Integration response exceeded {limit} bytes."),
                ));
            }
            response = Some(bytes);
        }
        if let Some(status) = child.try_wait().map_err(unavailable)? {
            if !status.success() {
                return Err(Error::new(
                    "adapter_failed",
                    format!("Integration failed with {status}."),
                ));
            }
            if writer.is_finished()
                && let Some(bytes) = response.take()
            {
                writer
                    .join()
                    .map_err(|_| crate::protocol("Adapter input failed."))?
                    .map_err(unavailable)?;
                return Ok(bytes);
            }
        }
        thread::sleep(Duration::from_millis(5));
    })();
    if result.is_err() {
        let _ = child.kill();
        child.wait().map_err(unavailable)?;
    }
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn rejects_and_reaps_stalled_cancelled_and_oversized_integrations() {
        let dir = std::env::temp_dir().join(format!("agov-worker-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let program = dir.join("worker");
        for (code, body) in [
            ("adapter_timeout", "exec /bin/sleep 10"),
            ("adapter_cancelled", "exec /bin/sleep 10"),
            (
                "adapter_output_limit",
                "printf '{}       '; exec /bin/sleep 10",
            ),
        ] {
            fs::write(
                &program,
                format!("#!/bin/sh\necho $$ > \"$0.pid\"\n{body}\n"),
            )
            .unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            let pid = program.with_extension("pid");
            let started = Instant::now();
            let err = exchange(
                &program,
                Value::String("x".repeat(1_000_000)),
                || code == "adapter_cancelled" && pid.exists(),
                Duration::from_secs(1),
                8,
            )
            .unwrap_err();
            assert_eq!(err.code, code);
            assert!(started.elapsed() < Duration::from_secs(5));
            let id = fs::read_to_string(&pid).unwrap();
            assert!(
                !Command::new("kill")
                    .args(["-0", id.trim()])
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
            fs::remove_file(pid).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
