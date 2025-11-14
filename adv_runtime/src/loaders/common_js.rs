use std::{collections::HashSet, path::{Path, PathBuf}};

use regex::Regex;

pub struct CommonJsHandler {
    project_root: PathBuf,
}

#[derive(Debug, Clone)]
struct RequireCall {
    module_path: String,
    binding_type: RequireBinding,
}

#[derive(Debug, Clone)]
enum RequireBinding {
    Direct,                        
    Assignment(Option<String>),      
    Destructured(Vec<String>),       
}


impl CommonJsHandler {
    pub fn new(project_root: PathBuf) -> Self {
        Self { project_root }
    }

    fn extract_require_calls(&self, code: &str) -> Vec<RequireCall> {
        let mut requires = Vec::new();
        let mut seen = HashSet::new();

        let re_simple = Regex::new(r#"require\s*\(\s*['"]([^'"]+)['"]\s*\)"#).unwrap();
        
        let re_assignment = Regex::new(
            r#"(?:const|let|var)\s+(\w+)\s*=\s*require\s*\(\s*['"]([^'"]+)['"]\s*\)"#
        ).unwrap();
        
        let re_destructure = Regex::new(
            r#"(?:const|let|var)\s*\{\s*([^}]+)\}\s*=\s*require\s*\(\s*['"]([^'"]+)['"]\s*\)"#
        ).unwrap();

        for cap in re_simple.captures_iter(code) {
            if let Some(module) = cap.get(1) {
                let module_path = module.as_str().to_string();
                if seen.insert(module_path.clone()) {
                    requires.push(RequireCall {
                        module_path,
                        binding_type: RequireBinding::Direct,
                    });
                }
            }
        }

        for cap in re_assignment.captures_iter(code) {
            if let Some(module) = cap.get(2) {
                let module_path = module.as_str().to_string();
                if seen.insert(module_path.clone()) {
                    let var_name = cap.get(1).map(|m| m.as_str().to_string());
                    requires.push(RequireCall {
                        module_path,
                        binding_type: RequireBinding::Assignment(var_name),
                    });
                }
            }
        }

        for cap in re_destructure.captures_iter(code) {
            if let Some(module) = cap.get(2) {
                let module_path = module.as_str().to_string();
                if seen.insert(module_path.clone()) {
                    let bindings = cap.get(1)
                        .map(|m| {
                            m.as_str()
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .collect()
                        })
                        .unwrap_or_default();
                    
                    requires.push(RequireCall {
                        module_path,
                        binding_type: RequireBinding::Destructured(bindings),
                    });
                }
            }
        }

        requires
    }

    fn normalize_path(&self, path: &str) -> String {
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut stack = Vec::new();

        for segment in segments {
            match segment {
                ".." => {
                    stack.pop();
                }
                "." => continue,
                _ => stack.push(segment),
            }
        }

        if stack.is_empty() {
            "./".to_string()
        } else {
            format!("./{}", stack.join("/"))
        }
    }

    fn get_relative_path(&self, file_path: &Path) -> String {
        let mut rel_path = file_path
            .strip_prefix(&self.project_root)
            .unwrap_or(file_path)
            .to_string_lossy()
            .replace('\\', "/");

        if !rel_path.starts_with("./") && !rel_path.starts_with("../") {
            rel_path = format!("./{}", rel_path);
        }

        rel_path
    }

    fn get_relative_dir(&self, file_path: &Path) -> String {
        file_path
            .parent()
            .and_then(|p| p.strip_prefix(&self.project_root).ok())
            .unwrap_or_else(|| Path::new("."))
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn generate_imports(&self, requires: &[RequireCall]) -> String {
        let mut imports = String::new();

        for (idx, req) in requires.iter().enumerate() {
            let import_name = format!("__cjs_import_{}", idx);

            match &req.binding_type {
                RequireBinding::Direct => {
                    imports.push_str(&format!(
                        "import * as {import_name} from '{}';\n",
                        req.module_path
                    ));
                }
                RequireBinding::Assignment(Some(var)) => {
                    imports.push_str(&format!(
                        "import * as {import_name} from '{}';\nconst {var} = {import_name}.default ?? {import_name};\n",
                        req.module_path
                    ));
                }
                RequireBinding::Assignment(None) => {
                    imports.push_str(&format!(
                        "import * as {import_name} from '{}';\n",
                        req.module_path
                    ));
                }
                RequireBinding::Destructured(vars) => {
                    let joined = vars.join(", ");
                    imports.push_str(&format!(
                        "import * as {import_name} from '{}';\nconst {{ {joined} }} = {import_name};\n",
                        req.module_path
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
            let normalized = self.normalize_path(&req.module_path);
            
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

    fn escape_code(&self, code: &str) -> String {
        code.replace('\\', "\\\\")
            .replace('`', "\\`")
            .replace("${", "\\${")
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
const __dirname = "{file_dir}";
const __filename = "{rel_path}";
const require = __cjs_createRequire("{rel_path}");

const __cjs_normalizedPath = __cjs_normalizePath("{rel_path}");
__cjs_moduleCache[__cjs_normalizedPath] = __cjs_module;
if (__cjs_normalizedPath !== "{rel_path}") {{
    __cjs_moduleCache["{rel_path}"] = __cjs_module;
}}

__cjs_loading.add(__cjs_normalizedPath);
"#,
            rel_path = rel_path,
            file_dir = file_dir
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
        `{code_escaped}`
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
            code_escaped = code_escaped
        )
    }

    pub fn wrap(&self, code: &str, file_path: &Path) -> String {
        let requires = self.extract_require_calls(code);
        let rel_path = self.get_relative_path(file_path);
        let file_dir = self.get_relative_dir(file_path);
        
        let imports = self.generate_imports(&requires);
        let import_map = self.generate_import_map(&requires);
        let runtime = self.generate_runtime(&rel_path, &file_dir);
        let code_escaped = self.escape_code(code);
        let execution = self.generate_execution(&code_escaped);

        format!(
            "{imports}\n{import_map}\n{runtime}\n{execution}",
            imports = imports,
            import_map = import_map,
            runtime = runtime,
            execution = execution
        )
    }
}

