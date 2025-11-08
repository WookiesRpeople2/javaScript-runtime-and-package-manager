use deno_core::extension;
use deno_core::op2;
use deno_core::error::AnyError;
use deno_core::serde_json;
use crate::ext;

ext!(
    runtime_child_process,
    ops = [op_spawn, op_exec],
    esm_entry_point = "child_process.js",
    esm_source = r#"
        const core = Deno.core;

        function spawn(command, args, options) {
            const child = {
                stdout: {
                    on: (event, callback) => {
                        if (event === 'data') {
                            child._stdoutCallback = callback;
                        }
                        return child.stdout;
                    }
                },
                stderr: {
                    on: (event, callback) => {
                        if (event === 'data') {
                            child._stderrCallback = callback;
                        }
                        return child.stderr;
                    }
                },
                on: (event, callback) => {
                    if (event === 'exit') {
                        child._exitCallback = callback;
                    } else if (event === 'error') {
                        child._errorCallback = callback;
                    }
                    return child;
                }
            };

            core.ops.op_spawn(command, args || [], options || {})
                .then(result => {
                    if (child._stdoutCallback && result.stdout) {
                        child._stdoutCallback(result.stdout);
                    }
                    if (child._stderrCallback && result.stderr) {
                        child._stderrCallback(result.stderr);
                    }
                    if (child._exitCallback) {
                        child._exitCallback(result.code, result.signal);
                    }
                })
                .catch(err => {
                    if (child._errorCallback) {
                        child._errorCallback(err);
                    }
                });

            return child;
        }

        function exec(command, options, callback) {
            if (typeof options === 'function') {
                callback = options;
                options = {};
            }

            core.ops.op_exec(command, options || {})
                .then(result => {
                    if (callback) {
                        callback(null, result.stdout, result.stderr);
                    }
                })
                .catch(err => {
                    if (callback) {
                        callback(err);
                    }
                });
        }

        export const child_process = { spawn, exec };
        globalThis.child_process = { spawn, exec };
    "#
);

#[op2(async)]
#[serde]
pub async fn op_spawn(
    #[string] command: String,
    #[serde] args: Vec<String>,
    #[serde] _options: serde_json::Value,
) -> Result<serde_json::Value, AnyError> {
    use tokio::process::Command;
    
    let output = Command::new(&command)
        .args(&args)
        .output()
        .await?;

    Ok(serde_json::json!({
        "code": output.status.code().unwrap_or(-1),
        "signal": null,
        "stdout": String::from_utf8_lossy(&output.stdout).to_string(),
        "stderr": String::from_utf8_lossy(&output.stderr).to_string()
    }))
}

#[op2(async)]
#[serde]
pub async fn op_exec(
    #[string] command: String,
    #[serde] _options: serde_json::Value,
) -> Result<serde_json::Value, AnyError> {
    use tokio::process::Command;
    
    let output = if cfg!(target_os = "windows") {
        Command::new("cmd")
            .args(&["/C", &command])
            .output()
            .await?
    } else {
        Command::new("sh")
            .arg("-c")
            .arg(&command)
            .output()
            .await?
    };

    Ok(serde_json::json!({
        "stdout": String::from_utf8_lossy(&output.stdout).to_string(),
        "stderr": String::from_utf8_lossy(&output.stderr).to_string()
    }))
}
