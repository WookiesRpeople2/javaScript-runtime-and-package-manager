use deno_core::serde_json;
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleSystem {
    CommonJS,
    ESM,
}

#[derive(Deserialize)]
struct PackageJson {
    #[serde(rename = "type")]
    module_type: Option<String>,
}

#[derive(Clone)]
pub struct ModuleSystemDetector;

impl ModuleSystemDetector {
    pub fn new() -> Self {
        Self
    }

    pub fn detect(&self, file_path: &Path) -> ModuleSystem {
        if let Some(system) = self.detect_by_extension(file_path) {
            return system;
        }

        if let Some(system) = self.detect_by_path_convention(file_path) {
            return system;
        }

        self.detect_by_package_json(file_path)
            .unwrap_or(ModuleSystem::CommonJS)
    }

    pub fn detect_by_code(&self, code: &str) -> Option<ModuleSystem> {
        let has_esm = code.contains("import ") || code.contains("export ");
        let has_cjs = code.contains("require(")
            || code.contains("module.exports")
            || code.contains("exports.");

        match (has_esm, has_cjs) {
            (true, false) => Some(ModuleSystem::ESM),
            (false, true) => Some(ModuleSystem::CommonJS),
            _ => None,
        }
    }

    fn detect_by_extension(&self, file_path: &Path) -> Option<ModuleSystem> {
        file_path.extension()?.to_str().and_then(|ext| match ext {
            "mjs" | "mts" => Some(ModuleSystem::ESM),
            "cjs" | "cts" => Some(ModuleSystem::CommonJS),
            _ => None,
        })
    }

    fn detect_by_path_convention(&self, file_path: &Path) -> Option<ModuleSystem> {
        let path_str = file_path.to_string_lossy();
        let esm_patterns = ["/esm/", "/es/", "\\esm\\", "\\es\\"];

        if esm_patterns.iter().any(|p| path_str.contains(p)) {
            Some(ModuleSystem::ESM)
        } else {
            None
        }
    }

    fn detect_by_package_json(&self, file_path: &Path) -> Option<ModuleSystem> {
        let mut current_dir = file_path.parent()?;

        loop {
            let package_json_path = current_dir.join("package.json");

            if package_json_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&package_json_path) {
                    if let Ok(pkg) = serde_json::from_str::<PackageJson>(&content) {
                        return Some(match pkg.module_type.as_deref() {
                            Some("module") => ModuleSystem::ESM,
                            Some("commonjs") => ModuleSystem::CommonJS,
                            _ => ModuleSystem::CommonJS,
                        });
                    }
                }
                break;
            }

            current_dir = current_dir.parent()?;
        }

        None
    }
}
