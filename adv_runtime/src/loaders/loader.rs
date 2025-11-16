use deno_core::{
    error::AnyError, ModuleLoadResponse, ModuleLoader, ModuleSpecifier,
    RequestedModuleType, ResolutionKind,
};
use super::{module_resolver::ModuleResolver, module_system::ModuleSystemDetector, typescript::transpiler::ModuleTranspiler};

pub struct Loader {
    resolver: ModuleResolver,
    detector: ModuleSystemDetector,
    transpiler: ModuleTranspiler,
}

impl Loader {
    pub fn new() -> Self {
        Self {
            resolver: ModuleResolver::new(),
            detector: ModuleSystemDetector::new(),
            transpiler: ModuleTranspiler::new(),
        }
    }
}

impl Default for Loader{
    fn default() -> Self {
        Self::new()
    }
}

impl ModuleLoader for Loader {
    fn resolve(
        &self,
        specifier: &str,
        referrer: &str,
        _kind: ResolutionKind,
    ) -> Result<ModuleSpecifier, AnyError> {
        self.resolver.resolve(specifier, referrer)
    }

    fn load(
        &self,
        module_specifier: &ModuleSpecifier,
        _maybe_referrer: Option<&ModuleSpecifier>,
        _is_dyn_import: bool,
        _requested_module_type: RequestedModuleType,
    ) -> ModuleLoadResponse {
        let module_specifier = module_specifier.clone();
        let detector = self.detector.clone();
        let transpiler = self.transpiler.clone();

        let module_load = move || {
            transpiler.load_and_transpile(&module_specifier, &detector)
        };

        ModuleLoadResponse::Sync(module_load())
    }
}
