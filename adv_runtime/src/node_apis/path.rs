use deno_core::extension;
use deno_core::op2;
use std::path::{Path, PathBuf};
use crate::ext;

ext!(
    runtime,
    ops = [
        op_path_join,
        op_path_resolve,
        op_path_dirname,
        op_path_basename,
        op_path_extname,
        op_path_normalize,
        op_path_is_absolute
    ],
    esm_entry_point = "ext:runtime/path.js",
    esm_source = r#"
        const core = Deno.core;

        const sep = core.ops.op_os_platform() === 'windows' ? '\\' : '/';
        const delimiter = core.ops.op_os_platform() === 'windows' ? ';' : ':';

        export const path = {
            join: (...paths) => core.ops.op_path_join(paths),
            resolve: (...paths) => core.ops.op_path_resolve(paths),
            dirname: (p) => core.ops.op_path_dirname(p),
            basename: (p, ext) => core.ops.op_path_basename(p, ext || ''),
            extname: (p) => core.ops.op_path_extname(p),
            normalize: (p) => core.ops.op_path_normalize(p),
            isAbsolute: (p) => core.ops.op_path_is_absolute(p),
            sep,
            delimiter
        };

        export default path;
    "#
);

#[op2]
#[string]
pub fn op_path_join(#[serde] paths: Vec<String>) -> String {
    let mut path = PathBuf::new();
    for p in paths {
        path.push(p);
    }
    path.to_string_lossy().to_string()
}

#[op2]
#[string]
pub fn op_path_resolve(#[serde] paths: Vec<String>) -> String {
    let mut path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for p in paths {
        if Path::new(&p).is_absolute() {
            path = PathBuf::from(p);
        } else {
            path.push(p);
        }
    }
    path.to_string_lossy().to_string()
}

#[op2]
#[string]
pub fn op_path_dirname(#[string] path: String) -> String {
    Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("."))
}

#[op2]
#[string]
pub fn op_path_basename(#[string] path: String, #[string] ext: String) -> String {
    let basename = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    
    if !ext.is_empty() && basename.ends_with(&ext) {
        basename[..basename.len() - ext.len()].to_string()
    } else {
        basename
    }
}

#[op2]
#[string]
pub fn op_path_extname(#[string] path: String) -> String {
    Path::new(&path)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default()
}

#[op2]
#[string]
pub fn op_path_normalize(#[string] path: String) -> String {
    let p = PathBuf::from(path);
    p.to_string_lossy().to_string()
}

#[op2(fast)]
pub fn op_path_is_absolute(#[string] path: String) -> bool {
    Path::new(&path).is_absolute()
}

