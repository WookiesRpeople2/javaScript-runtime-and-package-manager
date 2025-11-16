use super::{package_json::PackageJson, constants::{BUILTIN_MAP, EXTENSIONS}};
use deno_core::{error::AnyError, ModuleSpecifier};
use std::path::{Path, PathBuf};


pub struct ModuleResolver;

impl ModuleResolver {
    pub fn new() -> Self {
        Self
    }

    pub fn resolve(&self, specifier: &str, referrer: &str) -> Result<ModuleSpecifier, AnyError> {
        if let Some(builtin) = self.resolve_builtin(specifier) {
            return builtin;
        }

        if self.is_bare_specifier(specifier) {
            if let Ok(resolved) = self.resolve_from_referrer(specifier, referrer) {
                return Ok(resolved);
            }
        }

        self.resolve_standard(specifier, referrer)
    }

    fn resolve_builtin(&self, specifier: &str) -> Option<Result<ModuleSpecifier, AnyError>> {
        BUILTIN_MAP
            .iter()
            .find(|(name, _)| *name == specifier)
            .map(|(_, mapped)| {
                ModuleSpecifier::parse(mapped)
                    .map_err(|_| anyhow::anyhow!("Invalid builtin specifier: {}", specifier))
            })
    }

    fn is_bare_specifier(&self, specifier: &str) -> bool {
        !specifier.starts_with('.')
            && !specifier.starts_with('/')
            && !specifier.starts_with("file://")
            && !specifier.starts_with("http://")
            && !specifier.starts_with("https://")
    }

    fn resolve_from_referrer(
        &self,
        specifier: &str,
        referrer: &str,
    ) -> Result<ModuleSpecifier, AnyError> {
        let referrer_url = ModuleSpecifier::parse(referrer)?;
        let referrer_path = referrer_url.to_file_path()
            .map_err(|_| anyhow::anyhow!("Invalid referrer path"))?;

        let resolved = self.resolve_node_modules(specifier, &referrer_path)?;
        ModuleSpecifier::from_file_path(resolved)
            .map_err(|_| anyhow::anyhow!("Invalid file path"))
    }

    fn resolve_standard(
        &self,
        specifier: &str,
        referrer: &str,
    ) -> Result<ModuleSpecifier, AnyError> {
        let resolved = deno_core::resolve_import(specifier, referrer)?;

        if let Ok(path) = resolved.to_file_path() {
            if path.exists() {
                return Ok(resolved);
            }

            if let Some(with_ext) = self.try_extensions(&path) {
                return ModuleSpecifier::from_file_path(with_ext)
                    .map_err(|_| anyhow::anyhow!("Invalid file path"));
            }
        }

        Ok(resolved)
    }

    fn try_extensions(&self, path: &Path) -> Option<PathBuf> {


        for ext in EXTENSIONS {
            let path_str = path.to_string_lossy();
            let new_path = PathBuf::from(format!("{}{}", path_str, ext));
            if new_path.exists() {
                return Some(new_path);
            }
        }

        None
    }

    fn resolve_node_modules(
        &self,
        specifier: &str,
        referrer_path: &Path,
    ) -> Result<PathBuf, AnyError> {
        let spec = specifier
            .trim_start_matches("./")
            .trim_start_matches("../");

        let mut current = referrer_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();

        loop {
            let node_modules = current.join("node_modules").join(spec);

            if node_modules.is_dir() {
                if let Some(entry) = self.resolve_package_entry(&node_modules) {
                    return Ok(entry);
                }
            }

            if node_modules.is_file() {
                return Ok(node_modules);
            }

            if let Some(with_ext) = self.try_node_modules_extensions(&current, spec) {
                return Ok(with_ext);
            }

            current = current
                .parent()
                .ok_or_else(|| anyhow::anyhow!("Could not resolve module: {}", specifier))?
                .to_path_buf();
        }
    }

    fn resolve_package_entry(&self, package_dir: &Path) -> Option<PathBuf> {
        let package_json_path = package_dir.join("package.json");

        if package_json_path.exists() {
            if let Some(pkg) = PackageJson::read(&package_json_path) {
                if let Some(entry) = pkg.get_entry_point(package_dir) {
                    return Some(entry);
                }
            }
        }

        let index_js = package_dir.join("index.js");
        if index_js.exists() {
            return Some(index_js);
        }

        None
    }

    fn try_node_modules_extensions(&self, current: &Path, spec: &str) -> Option<PathBuf> {
        const EXTENSIONS: &[&str] = &[".js", ".mjs", ".ts", ".tsx", ".jsx"];

        for ext in EXTENSIONS {
            let with_ext = current
                .join("node_modules")
                .join(format!("{}{}", spec, ext));
            if with_ext.exists() {
                return Some(with_ext);
            }
        }

        None
    }
}
