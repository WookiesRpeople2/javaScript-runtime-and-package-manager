use deno_core::extension;
use deno_core::op2;
use deno_core::serde_json;
use sysinfo::System;
use crate::ext;

ext!(
    runtime,
    ops = [
        op_os_platform,
        op_os_arch,
        op_os_homedir,
        op_os_hostname,
        op_os_tmpdir,
        op_os_cpus,
        op_os_totalmem,
        op_os_freemem
    ],
    esm_entry_point = "ext:runtime/os.js",
    esm_source = r#"
        const core = Deno.core;

        const EOL = core.ops.op_os_platform() === 'windows' ? '\r\n' : '\n';

        export const os = {
            platform: () => core.ops.op_os_platform(),
            arch: () => core.ops.op_os_arch(),
            homedir: () => core.ops.op_os_homedir(),
            hostname: () => core.ops.op_os_hostname(),
            tmpdir: () => core.ops.op_os_tmpdir(),
            cpus: () => core.ops.op_os_cpus(),
            totalmem: () => core.ops.op_os_totalmem(),
            freemem: () => core.ops.op_os_freemem(),
            EOL
        };

        export default os;
    "#
);

#[op2]
#[string]
pub fn op_os_platform() -> String {
    std::env::consts::OS.to_string()
}

#[op2]
#[string]
pub fn op_os_arch() -> String {
    std::env::consts::ARCH.to_string()
}

#[op2]
#[string]
pub fn op_os_homedir() -> String {
    dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("/"))
}

#[op2]
#[string]
pub fn op_os_hostname() -> String {
    hostname::get()
        .ok()
        .and_then(|h| h.into_string().ok())
        .unwrap_or_else(|| String::from("unknown"))
}

#[op2]
#[string]
pub fn op_os_tmpdir() -> String {
    std::env::temp_dir().to_string_lossy().to_string()
}

#[op2]
#[serde]
pub fn op_os_cpus() -> Vec<serde_json::Value> {
    let count = num_cpus::get();
    (0..count)
        .map(|_| {
            serde_json::json!({
                "model": "CPU",
                "speed": 0,
                "times": {
                    "user": 0,
                    "nice": 0,
                    "sys": 0,
                    "idle": 0,
                    "irq": 0
                }
            })
        })
        .collect()
}

#[op2(fast)]
#[bigint]
pub fn op_os_totalmem() -> u64 {
    let sys = System::new_all();
    sys.total_memory()
}

#[op2(fast)]
#[bigint]
pub fn op_os_freemem() -> u64 {
    let sys = System::new_all();
    sys.available_memory()
}
