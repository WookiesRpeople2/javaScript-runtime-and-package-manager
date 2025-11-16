use deno_core::serde_json;
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize)]
pub struct PackageJson {
    pub main: Option<String>,
    pub module: Option<String>,
    pub exports: Option<serde_json::Value>,
}

impl PackageJson {
    pub fn read(path: &Path) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn get_entry_point(&self, node_modules_path: &Path) -> Option<std::path::PathBuf> {
        if let Some(entry) = self.resolve_exports(node_modules_path) {
            return Some(entry);
        }

        if let Some(module) = &self.module {
            let module_path = node_modules_path.join(module);
            if module_path.exists() {
                return Some(module_path);
            }
        }

        let esm_index = node_modules_path.join("esm/index.js");
        if esm_index.exists() {
            return Some(esm_index);
        }

        if let Some(main) = &self.main {
            let main_path = node_modules_path.join(main);
            if main_path.exists() {
                return Some(main_path);
            }
        }

        None
    }

    fn resolve_exports(&self, base_path: &Path) -> Option<std::path::PathBuf> {
        let exports = self.exports.as_ref()?;
        let obj = exports.as_object()?;
        let dot_export = obj.get(".")?;

        if let Some(path_str) = dot_export.as_str() {
            return Some(base_path.join(path_str.trim_start_matches("./")));
        }

        if let Some(export_obj) = dot_export.as_object() {
            if let Some(import_path) = export_obj.get("import").and_then(|v| v.as_str()) {
                let resolved = base_path.join(import_path.trim_start_matches("./"));
                if resolved.exists() {
                    return Some(resolved);
                }
            }

            if let Some(default_path) = export_obj.get("default").and_then(|v| v.as_str()) {
                let resolved = base_path.join(default_path.trim_start_matches("./"));
                if resolved.exists() {
                    return Some(resolved);
                }
            }
        }

        None
    }
}

