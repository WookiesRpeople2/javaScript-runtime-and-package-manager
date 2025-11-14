use deno_core::extension;
use deno_core::op2;
use std::collections::HashMap;
use std::process::Command;
use crate::ext;

ext!(
    runtime,
    ops = [
        op_process_exit,
        op_process_cwd,
        op_process_chdir,
        op_process_pid,
        op_process_platform,
        op_process_arch,
        op_process_env_get,
        op_process_env_set,
        op_process_env_delete,
        op_process_env_all,
        op_process_argv,
        op_process_execpath,
        op_process_version,
        op_process_versions,
    ],
    esm_entry_point = "ext:runtime/process.js",
    esm_source = r#"
        const core = Deno.core;
        
        class Process {
          constructor() {
            this._exitHandlers = [];
          }
          
          get pid() {
            return core.ops.op_process_pid();
          }
          
          get platform() {
            return core.ops.op_process_platform();
          }
          
          get arch() {
            return core.ops.op_process_arch();
          }
          
          get argv() {
            return core.ops.op_process_argv();
          }
          
          get execPath() {
            return core.ops.op_process_execpath();
          }
          
          get version() {
            return core.ops.op_process_version();
          }
          
          get versions() {
            return core.ops.op_process_versions();
          }
          
          cwd() {
            return core.ops.op_process_cwd();
          }
          
          chdir(directory) {
            core.ops.op_process_chdir(directory);
          }
          
          exit(code = 0) {
            for (const handler of this._exitHandlers) {
              try {
                handler(code);
              } catch (e) {
                console.error('Error in exit handler:', e);
              }
            }
            core.ops.op_process_exit(code);
          }
          
          on(event, handler) {
            if (event === 'exit') {
              this._exitHandlers.push(handler);
            }
          }
          
          get env() {
            const self = this;
            return new Proxy({}, {
              get(target, prop) {
                if (typeof prop === 'string') {
                  return core.ops.op_process_env_get(prop);
                }
              },
              set(target, prop, value) {
                if (typeof prop === 'string') {
                  core.ops.op_process_env_set(prop, String(value));
                  return true;
                }
                return false;
              },
              deleteProperty(target, prop) {
                if (typeof prop === 'string') {
                  core.ops.op_process_env_delete(prop);
                  return true;
                }
                return false;
              },
              ownKeys() {
                return Object.keys(core.ops.op_process_env_all());
              },
              getOwnPropertyDescriptor(target, prop) {
                const env = core.ops.op_process_env_all();
                if (prop in env) {
                  return {
                    enumerable: true,
                    configurable: true,
                    value: env[prop]
                  };
                }
              }
            });
          }
        }
        
        globalThis.process = new Process();
    "#
);

#[op2(fast)]
fn op_process_exit(#[smi] code: i32) -> Result<(), deno_core::error::AnyError> {
    std::process::exit(code);
}

#[op2]
#[string]
fn op_process_cwd() -> Result<String, deno_core::error::AnyError> {
    Ok(std::env::current_dir()?
        .to_string_lossy()
        .to_string())
}

#[op2(fast)]
fn op_process_chdir(#[string] directory: String) -> Result<(), deno_core::error::AnyError> {
    std::env::set_current_dir(directory)?;
    Ok(())
}

#[op2(fast)]
#[smi]
fn op_process_pid() -> u32 {
    std::process::id()
}

#[op2]
#[string]
fn op_process_platform() -> &'static str {
    #[cfg(target_os = "windows")]
    return "win32";
    
    #[cfg(target_os = "macos")]
    return "darwin";
    
    #[cfg(target_os = "linux")]
    return "linux";
    
    #[cfg(target_os = "freebsd")]
    return "freebsd";
    
    #[cfg(target_os = "openbsd")]
    return "openbsd";
    
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd"
    )))]
    return "unknown";
}

#[op2]
#[string]
fn op_process_arch() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    return "x64";
    
    #[cfg(target_arch = "x86")]
    return "ia32";
    
    #[cfg(target_arch = "aarch64")]
    return "arm64";
    
    #[cfg(target_arch = "arm")]
    return "arm";
    
    #[cfg(not(any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm"
    )))]
    return "unknown";
}

#[op2]
#[string]
fn op_process_env_get(#[string] key: String) -> Option<String> {
    std::env::var(key).ok()
}

#[op2(fast)]
fn op_process_env_set(#[string] key: String, #[string] value: String) {
    unsafe {
        std::env::set_var(key, value);
    }
}

#[op2(fast)]
fn op_process_env_delete(#[string] key: String) {
    unsafe{
        std::env::remove_var(key);
    }
}

#[op2]
#[serde]
fn op_process_env_all() -> HashMap<String, String> {
    std::env::vars().collect()
}

#[op2]
#[serde]
fn op_process_argv() -> Vec<String> {
    std::env::args().collect()
}

#[op2]
#[string]
fn op_process_execpath() -> Result<String, deno_core::error::AnyError> {
    Ok(std::env::current_exe()?
        .to_string_lossy()
        .to_string())
}

#[op2]
#[string]
fn op_process_version() -> &'static str {
    "v1.0.0"
}

#[op2]
#[serde]
fn op_process_versions() -> HashMap<String, String> {
    let mut versions = HashMap::new();
    if let Ok(output) = Command::new("node").arg("-p").arg("process.versions.node").output() {
        if let Ok(ver) = String::from_utf8(output.stdout) {
            versions.insert("node".to_string(), ver.trim().to_string());
        }
    }

    if let Ok(output) = Command::new("node").arg("-p").arg("process.versions.v8").output() {
        if let Ok(ver) = String::from_utf8(output.stdout) {
            versions.insert("v8".to_string(), ver.trim().to_string());
        }
    }

    versions.insert("deno_core".to_string(), env!("CARGO_PKG_VERSION").to_string());
    versions
}
