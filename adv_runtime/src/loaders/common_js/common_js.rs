use std::path::{Path, PathBuf};
use super::{code_generator::CodeGenerator, path_normalizer::PathNormalizer, require_extractor::RequireExtractor};

#[derive(Debug, Clone)]
pub struct RequireCall {
    pub module_path: String,
    pub binding_type: RequireBinding,
}

#[derive(Debug, Clone)]
pub enum RequireBinding {
    Direct,
    Assignment(Option<String>),
    Destructured(Vec<String>),
}

pub struct CommonJsHandler {
    require_extractor: RequireExtractor,
    path_normalizer: PathNormalizer,
    code_generator: CodeGenerator
}

impl CommonJsHandler {
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            require_extractor: RequireExtractor::new(),
            path_normalizer: PathNormalizer::new(project_root.clone()),
            code_generator: CodeGenerator::new(project_root),
        }
    }

    pub fn wrap(&self, code: &str, file_path: &Path) -> String {
        let normalized = self.path_normalizer.normalize(file_path.to_str().expect("not a file path"));
        let normalized_path = Path::new(&normalized);
        let requires = self.require_extractor.extract(code);
        self.code_generator.generate(code, &normalized_path, &requires)
    }
}
