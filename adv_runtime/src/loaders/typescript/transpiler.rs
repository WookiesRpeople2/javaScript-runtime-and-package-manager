use crate::loaders::{common_js::common_js::CommonJsHandler, module_system::{ModuleSystemDetector, ModuleSystem}};
use deno_ast::{MediaType, ParseParams};
use deno_core::serde_json;
use deno_core::{error::AnyError, ModuleSource, ModuleSourceCode, ModuleSpecifier};
use std::path::PathBuf;

#[derive(Clone)]
pub struct ModuleTranspiler;

impl ModuleTranspiler {
    pub fn new() -> Self {
        Self
    }

    pub fn load_and_transpile(
        &self,
        module_specifier: &ModuleSpecifier,
        detector: &ModuleSystemDetector,
    ) -> Result<ModuleSource, AnyError> {
        let path = module_specifier
            .to_file_path()
            .map_err(|_| anyhow::anyhow!("Invalid file path for: {}", module_specifier))?;

        if !path.exists() {
            return Err(anyhow::anyhow!("File not found: {}", path.display()));
        }

        if self.is_asset(&path) {
            return self.create_asset_stub(module_specifier);
        }

        let mut media_type = MediaType::from_path(&path);
        let mut code = std::fs::read_to_string(&path)?;

        let (module_type, should_transpile) = self.determine_processing(&media_type);
        let mut should_transpile = should_transpile;

        let mut is_commonjs = detector.detect(&path) == ModuleSystem::CommonJS;

        if matches!(media_type, MediaType::JavaScript | MediaType::Unknown) {
            if let Some(detected) = detector.detect_by_code(&code) {
                is_commonjs = detected == ModuleSystem::CommonJS;
            }

            if self.looks_like_jsx(&code) {
                media_type = MediaType::Jsx;
                should_transpile = true;
            }
        }

        if should_transpile {
            code = self.transpile(&code, module_specifier, media_type)?;
        }

        if is_commonjs {
            code = self.wrap_commonjs(&code, &path);
        }

        Ok(ModuleSource::new(
            module_type,
            ModuleSourceCode::Bytes(code.into_bytes().into_boxed_slice().into()),
            module_specifier,
            None,
        ))
    }

    fn is_asset(&self, path: &std::path::Path) -> bool {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("css")
                | Some("svg")
                | Some("png")
                | Some("jpg")
                | Some("jpeg")
                | Some("gif")
                | Some("webp")
                | Some("ico")
        )
    }

    fn create_asset_stub(
        &self,
        module_specifier: &ModuleSpecifier,
    ) -> Result<ModuleSource, AnyError> {
        let file_url = module_specifier.to_string();
        let stub = format!(
            "export default {};",
            serde_json::to_string(&file_url).unwrap_or_else(|_| "\"\".toString()".into())
        );

        Ok(ModuleSource::new(
            deno_core::ModuleType::JavaScript,
            ModuleSourceCode::Bytes(stub.into_bytes().into_boxed_slice().into()),
            module_specifier,
            None,
        ))
    }

    fn determine_processing(&self, media_type: &MediaType) -> (deno_core::ModuleType, bool) {
        match media_type {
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
            MediaType::Unknown => (deno_core::ModuleType::JavaScript, false),
            _ => (deno_core::ModuleType::JavaScript, false),
        }
    }

    fn looks_like_jsx(&self, code: &str) -> bool {
        code.contains('<') && (code.contains("</") || code.contains("/>"))
    }

    fn transpile(
        &self,
        code: &str,
        module_specifier: &ModuleSpecifier,
        media_type: MediaType,
    ) -> Result<String, AnyError> {
        let parsed = deno_ast::parse_module(ParseParams {
            specifier: module_specifier.clone(),
            text: code.into(),
            media_type,
            capture_tokens: false,
            scope_analysis: false,
            maybe_syntax: None,
        })?;

        Ok(parsed
            .transpile(&Default::default(), &Default::default(), &Default::default())?
            .into_source()
            .text)
    }

    fn wrap_commonjs(&self, code: &str, path: &std::path::Path) -> String {
        let project_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let cjs_handler = CommonJsHandler::new(project_root);
        cjs_handler.wrap(code, path)
    }
}
