use std::path::{Path, PathBuf};

use deno_ast::{MediaType, ParseParams};
use deno_core::{
    error::AnyError, serde_json, ModuleLoadResponse, ModuleLoader, ModuleSource,
    ModuleSourceCode, ModuleSpecifier, RequestedModuleType, ResolutionKind,
};
use serde::Deserialize;

use crate::loaders::{common_js::CommonJsHandler, constants::BUILTIN_MAP};

#[derive(Debug, Clone, Copy, PartialEq)]
enum ModuleSystem {
    CommonJS,
    ESM,
}

#[derive(Deserialize)]
struct PackageJson {
    #[serde(rename = "type")]
    module_type: Option<String>,
    main: Option<String>,
    module: Option<String>,
    exports: Option<serde_json::Value>,
}

pub struct TsLoader;

impl TsLoader {
    fn detect_module_system(file_path: &Path) -> ModuleSystem {
        if let Some(ext) = file_path.extension() {
            match ext.to_str() {
                Some("mjs") | Some("mts") => return ModuleSystem::ESM,
                Some("cjs") | Some("cts") => return ModuleSystem::CommonJS,
                _ => {}
            }
        }

        let path_str = file_path.to_string_lossy();
        if path_str.contains("/esm/") || path_str.contains("/es/") || path_str.contains("\\esm\\") || path_str.contains("\\es\\") {
            return ModuleSystem::ESM;
        }

        let mut current_dir = file_path.parent().unwrap_or_else(|| Path::new("."));

        loop {
            let package_json_path = current_dir.join("package.json");

            if package_json_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&package_json_path) {
                    if let Ok(pkg) = serde_json::from_str::<PackageJson>(&content) {
                        return match pkg.module_type.as_deref() {
                            Some("module") => ModuleSystem::ESM,
                            Some("commonjs") => ModuleSystem::CommonJS,
                            _ => ModuleSystem::CommonJS,
                        };
                    }
                }
                break;
            }

            if let Some(parent) = current_dir.parent() {
                current_dir = parent;
            } else {
                break;
            }
        }

        ModuleSystem::CommonJS
    }

    fn resolve_node_modules(
        specifier: &str,
        referrer_path: &Path,
    ) -> Result<PathBuf, AnyError> {
        let spec = specifier.trim_start_matches("./").trim_start_matches("../");
        
        let mut current = referrer_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();

        loop {
            let node_modules = current.join("node_modules").join(spec);

            if node_modules.exists() {
                let package_json = node_modules.join("package.json");

                if package_json.exists() {
                    if let Ok(content) = std::fs::read_to_string(&package_json) {
                        if let Ok(pkg) = serde_json::from_str::<PackageJson>(&content) {
                            if let Some(exports) = pkg.exports {
                                if let Some(obj) = exports.as_object() {
                                    if let Some(default) = obj.get(".") {
                                        if let Some(path) = default.as_str() {
                                            let resolved = node_modules.join(path.trim_start_matches("./"));
                                            if resolved.exists() {
                                                return Ok(resolved);
                                            }
                                        } else if let Some(obj) = default.as_object() {
                                            if let Some(import) = obj.get("import") {
                                                if let Some(path) = import.as_str() {
                                                    let resolved = node_modules.join(path.trim_start_matches("./"));
                                                    if resolved.exists() {
                                                        return Ok(resolved);
                                                    }
                                                }
                                            }
                                            if let Some(default_path) = obj.get("default") {
                                                if let Some(path) = default_path.as_str() {
                                                    let resolved = node_modules.join(path.trim_start_matches("./"));
                                                    if resolved.exists() {
                                                        return Ok(resolved);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if let Some(module) = pkg.module {
                                let module_path = node_modules.join(&module);
                                if module_path.exists() {
                                    return Ok(module_path);
                                }
                            }

                            let esm_index = node_modules.join("esm/index.js");
                            if esm_index.exists() {
                                return Ok(esm_index);
                            }

                            if let Some(main) = pkg.main {
                                let main_path = node_modules.join(&main);
                                if main_path.exists() {
                                    return Ok(main_path);
                                }
                            }
                        }
                    }
                }

                let index_js = node_modules.join("index.js");
                if index_js.exists() {
                    return Ok(index_js);
                }

                if node_modules.exists() && node_modules.is_file() {
                    return Ok(node_modules);
                }
            }

            for ext in &[".js", ".mjs", ".ts", ".tsx", ".jsx"] {
                let with_ext = current.join("node_modules").join(format!("{}{}", spec, ext));
                if with_ext.exists() {
                    return Ok(with_ext);
                }
            }

            if let Some(parent) = current.parent() {
                current = parent.to_path_buf();
            } else {
                break;
            }
        }

        Err(anyhow::anyhow!("Could not resolve module: {}", specifier))
    }
}

impl ModuleLoader for TsLoader {
    fn resolve(
        &self,
        specifier: &str,
        referrer: &str,
        _kind: ResolutionKind,
    ) -> Result<ModuleSpecifier, AnyError> {

       
        if let Some((_, mapped)) = BUILTIN_MAP.iter().find(|(name, _)| *name == specifier) {
            return ModuleSpecifier::parse(mapped)
                .map_err(|_| anyhow::anyhow!("Invalid builtin specifier: {}", specifier));
        }

        if !specifier.starts_with(".")
            && !specifier.starts_with("/")
            && !specifier.starts_with("file://")
            && !specifier.starts_with("http://")
            && !specifier.starts_with("https://")
        {
            if let Ok(referrer_url) = ModuleSpecifier::parse(referrer) {
                if let Ok(referrer_path) = referrer_url.to_file_path() {
                    if let Ok(resolved) = Self::resolve_node_modules(specifier, &referrer_path) {
                        return ModuleSpecifier::from_file_path(resolved)
                            .map_err(|_| anyhow::anyhow!("Invalid file path"));
                    }
                }
            }
        }

        match deno_core::resolve_import(specifier, referrer) {
            Ok(resolved) => {
                if let Ok(path) = resolved.to_file_path() {
                    if path.exists() {
                        return Ok(resolved);
                    }
                    
                    for ext in &[".js", ".mjs", ".ts", ".tsx", ".jsx", ".json"] {
                        let with_ext = path.with_extension(
                            path.extension()
                                .and_then(|e| e.to_str())
                                .map(|e| format!("{}{}", e, ext))
                                .unwrap_or_else(|| ext.trim_start_matches('.').to_string())
                        );
                        if with_ext.exists() {
                            return ModuleSpecifier::from_file_path(with_ext)
                                .map_err(|_| anyhow::anyhow!("Invalid file path"));
                        }
                    }
                    
                    for ext in &[".js", ".mjs", ".ts", ".tsx", ".jsx", ".json"] {
                        let path_str = path.to_string_lossy();
                        let new_path = PathBuf::from(format!("{}{}", path_str, ext));
                        if new_path.exists() {
                            return ModuleSpecifier::from_file_path(new_path)
                                .map_err(|_| anyhow::anyhow!("Invalid file path"));
                        }
                    }
                }
                Ok(resolved)
            }
            Err(e) => Err(e.into()),
        }
    }

    fn load(
        &self,
        module_specifier: &ModuleSpecifier,
        _maybe_referrer: Option<&ModuleSpecifier>,
        _is_dyn_import: bool,
        _requested_module_type: RequestedModuleType,
    ) -> ModuleLoadResponse {
        let module_specifier = module_specifier.clone();
        let module_load = move || {
            let path = module_specifier.to_file_path()
                .map_err(|_| anyhow::anyhow!("Invalid file path for: {}", module_specifier))?;

            if !path.exists() {
                return Err(anyhow::anyhow!("File not found: {}", path.display()));
            }

            // Special-case: treat asset imports as stub modules to unblock typical web-app code
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("css") | Some("svg") | Some("png") | Some("jpg") | Some("jpeg") | Some("gif") | Some("webp") | Some("ico")
            ) {
                let file_url = module_specifier.to_string();
                let stub = format!("export default {};", serde_json::to_string(&file_url).unwrap_or("\"\".toString()".into()));
                let module = ModuleSource::new(
                    deno_core::ModuleType::JavaScript,
                    ModuleSourceCode::Bytes(stub.into_bytes().into_boxed_slice().into()),
                    &module_specifier,
                    None,
                );
                return Ok(module);
            }

            let mut media_type = MediaType::from_path(&path);
            let (mut module_type, mut should_transpile) = match media_type {
                MediaType::JavaScript | MediaType::Mjs | MediaType::Cjs => {
                    (deno_core::ModuleType::JavaScript, false)
                }
                MediaType::Jsx => (deno_core::ModuleType::JavaScript, true),
                MediaType::TypeScript
                | MediaType::Mts
                | MediaType::Cts
                | MediaType::Dts
                | MediaType::Dmts
                | MediaType::Dcts
                | MediaType::Tsx => (deno_core::ModuleType::JavaScript, true),
                MediaType::Json => (deno_core::ModuleType::Json, false),
                MediaType::Unknown => {
                    (deno_core::ModuleType::JavaScript, false)
                }
                _ => {
                    return Err(anyhow::anyhow!(
                        "Unknown extension {:?} for file: {}",
                        path.extension(),
                        path.display()
                    ));
                }
            };

            let mut code = std::fs::read_to_string(&path)?;

            let module_system = Self::detect_module_system(&path);
            let is_commonjs = module_system == ModuleSystem::CommonJS;
            let mut is_commonjs = is_commonjs;

            // Heuristic: if a .js file contains ESM syntax (import/export), treat it as ESM
            // Also, detect JSX in .js files and transpile it.
            if matches!(media_type, MediaType::JavaScript | MediaType::Unknown) {
                let looks_like_esm = code.contains("import ") || code.contains("export ");
                if looks_like_esm {
                    is_commonjs = false;
                }
                let looks_like_cjs = code.contains("require(") || code.contains("module.exports") || code.contains("exports.");
                if looks_like_cjs {
                    is_commonjs = true;
                }

                let looks_like_jsx = code.contains("<") && (code.contains("</") || code.contains("/>"));
                if looks_like_jsx {
                    media_type = MediaType::Jsx;
                    should_transpile = true;
                    module_type = deno_core::ModuleType::JavaScript;
                }
            }
            
            if should_transpile {
                let parsed = deno_ast::parse_module(ParseParams {
                    specifier: module_specifier.clone(),
                    text: code.into(),
                    media_type,
                    capture_tokens: false,
                    scope_analysis: false,
                    maybe_syntax: None,
                })?;
                code = parsed
                    .transpile(
                        &Default::default(),
                        &Default::default(),
                        &Default::default(),
                    )?
                    .into_source()
                    .text;
            }

            if is_commonjs {
                let project_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                let cjs_handler = CommonJsHandler::new(project_root);
                code = cjs_handler.wrap(&code, &path);
            }

            let module = ModuleSource::new(
                module_type,
                ModuleSourceCode::Bytes(code.into_bytes().into_boxed_slice().into()),
                &module_specifier,
                None,
            );
            Ok(module)
        };

        ModuleLoadResponse::Sync(module_load())
    }
}
