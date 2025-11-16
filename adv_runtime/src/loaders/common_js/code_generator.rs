use std::path::{Path, PathBuf};
use super::{common_js::{RequireBinding, RequireCall}, path_normalizer::PathNormalizer};

pub struct CodeGenerator {
    path_normalizer: PathNormalizer,
}

impl CodeGenerator {
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            path_normalizer: PathNormalizer::new(project_root),
        }
    }

    pub fn generate(&self, code: &str, file_path: &Path, requires: &[RequireCall]) -> String {
        let rel_path = self.path_normalizer.get_relative_path(file_path);
        let file_dir = self.path_normalizer.get_relative_dir(file_path);

        let imports = self.generate_imports(requires);
        let import_map = self.generate_import_map(requires);
        let runtime = self.generate_runtime(&rel_path, &file_dir);
        let code_escaped = self.escape_code(code);
        let execution = self.generate_execution(&code_escaped);

        format!(
            "{}\n{}\n{}\n{}",
            imports, import_map, runtime, execution
        )
    }

    fn generate_imports(&self, requires: &[RequireCall]) -> String {
        let mut imports = String::new();

        for (idx, req) in requires.iter().enumerate() {
            let import_name = format!("__cjs_import_{}", idx);

            match &req.binding_type {
                RequireBinding::Direct => {
                    imports.push_str(&format!(
                        "import * as {} from '{}';\n",
                        import_name, req.module_path
                    ));
                }
                RequireBinding::Assignment(Some(var)) => {
                    imports.push_str(&format!(
                        "import * as {} from '{}';\nconst {} = {}.default ?? {};\n",
                        import_name, req.module_path, var, import_name, import_name
                    ));
                }
                RequireBinding::Assignment(None) => {
                    imports.push_str(&format!(
                        "import * as {} from '{}';\n",
                        import_name, req.module_path
                    ));
                }
                RequireBinding::Destructured(vars) => {
                    let joined = vars.join(", ");
                    imports.push_str(&format!(
                        "import * as {} from '{}';\nconst {{ {} }} = {};\n",
                        import_name, req.module_path, joined, import_name
                    ));
                }
            }
        }

        imports
    }

    fn generate_import_map(&self, requires: &[RequireCall]) -> String {
        let mut map = String::from("const __cjs_importMap = {\n");

        for (idx, req) in requires.iter().enumerate() {
            let import_name = format!("__cjs_import_{}", idx);
            let normalized = self.path_normalizer.normalize(&req.module_path);

            map.push_str(&format!("  '{}': {},\n", normalized, import_name));

            if normalized != req.module_path {
                map.push_str(&format!("  '{}': {},\n", req.module_path, import_name));
            }

            if !req.module_path.ends_with(".js") {
                map.push_str(&format!("  '{}.js': {},\n", normalized, import_name));
            }
        }

        map.push_str("};\n");
        map
    }

    fn generate_runtime(&self, rel_path: &str, file_dir: &str) -> String {
        format!(
            r#"
const __cjs_moduleCache = globalThis.__cjs_moduleCache || (globalThis.__cjs_moduleCache = {{}});
const __cjs_loading = globalThis.__cjs_loading || (globalThis.__cjs_loading = new Set());

function __cjs_normalizePath(p) {{
    const segments = p.split("/").filter(Boolean);
    const stack = [];
    for (const seg of segments) {{
        if (seg === "..") {{
            stack.pop();
        }} else if (seg !== ".") {{
            stack.push(seg);
        }}
    }}
    return "./" + stack.join("/");
}}

function __cjs_resolvePath(from, to) {{
    if (to.startsWith("/")) return __cjs_normalizePath(to);
    
    const fromDir = from.substring(0, from.lastIndexOf("/")) || ".";
    const fromParts = fromDir.split("/");
    const toParts = to.split("/");
    
    for (const part of toParts) {{
        if (part === "..") {{
            fromParts.pop();
        }} else if (part !== ".") {{
            fromParts.push(part);
        }}
    }}
    
    return __cjs_normalizePath(fromParts.join("/"));
}}

function __cjs_createRequire(currentPath) {{
    function require(id) {{
        const resolvedBase = id.startsWith("./") || id.startsWith("../")
            ? __cjs_resolvePath(currentPath, id)
            : __cjs_normalizePath(id);
        
        if (__cjs_importMap[resolvedBase]) {{
            const imported = __cjs_importMap[resolvedBase];
            return imported.default !== undefined ? imported.default : imported;
        }}
        
        if (__cjs_moduleCache[resolvedBase]) {{
            return __cjs_moduleCache[resolvedBase].exports;
        }}
        
        const extensions = [".js", ".json", ".node"];
        for (const ext of extensions) {{
            const pathWithExt = resolvedBase + ext;
            
            if (__cjs_importMap[pathWithExt]) {{
                const imported = __cjs_importMap[pathWithExt];
                return imported.default !== undefined ? imported.default : imported;
            }}
            
            if (__cjs_moduleCache[pathWithExt]) {{
                return __cjs_moduleCache[pathWithExt].exports;
            }}
        }}
        
        throw new Error(
            `Cannot find module '${{id}}'` +
            `\n  Resolved to: ${{resolvedBase}}` +
            `\n  Required from: ${{currentPath}}` +
            `\n  Available in imports: ${{Object.keys(__cjs_importMap).join(", ") || "(none)"}}` +
            `\n  Available in cache: ${{Object.keys(__cjs_moduleCache).join(", ") || "(none)"}}`
        );
    }}
    
    require.resolve = function(id) {{
        const resolvedBase = id.startsWith("./") || id.startsWith("../")
            ? __cjs_resolvePath(currentPath, id)
            : __cjs_normalizePath(id);
        
        if (__cjs_importMap[resolvedBase] || __cjs_moduleCache[resolvedBase]) {{
            return resolvedBase;
        }}
        
        for (const ext of [".js", ".json", ".node"]) {{
            const pathWithExt = resolvedBase + ext;
            if (__cjs_importMap[pathWithExt] || __cjs_moduleCache[pathWithExt]) {{
                return pathWithExt;
            }}
        }}
        
        throw new Error(`Cannot resolve module: ${{id}}`);
    }};
    
    require.cache = __cjs_moduleCache;
    
    return require;
}}

const __cjs_module = {{ exports: {{}} }};
const __cjs_exports = __cjs_module.exports;
const __dirname = "{}";
const __filename = "{}";
const require = __cjs_createRequire("{}");

const __cjs_normalizedPath = __cjs_normalizePath("{}");
__cjs_moduleCache[__cjs_normalizedPath] = __cjs_module;
if (__cjs_normalizedPath !== "{}") {{
    __cjs_moduleCache["{}"] = __cjs_module;
}}

__cjs_loading.add(__cjs_normalizedPath);
"#,
            file_dir, rel_path, rel_path, rel_path, rel_path, rel_path
        )
    }

    fn generate_execution(&self, code_escaped: &str) -> String {
        format!(
            r#"
try {{
    const __cjs_moduleFunction = new Function(
        "exports",
        "require", 
        "module",
        "__filename",
        "__dirname",
        `{}`
    );
    
    __cjs_moduleFunction(
        __cjs_module.exports,
        require,
        __cjs_module,
        __filename,
        __dirname
    );
}} catch (error) {{
    delete __cjs_moduleCache[__cjs_normalizedPath];
    throw error;
}} finally {{
    __cjs_loading.delete(__cjs_normalizedPath);
}}

export default __cjs_module.exports;
"#,
            code_escaped
        )
    }

    fn escape_code(&self, code: &str) -> String {
        code.replace('\\', "\\\\")
            .replace('`', "\\`")
            .replace("${", "\\${")
    }
}

