use std::collections::HashSet;
use regex::Regex;
use super::common_js::{RequireBinding, RequireCall};

pub struct RequireExtractor {
    simple_re: Regex,
    assignment_re: Regex,
    destructure_re: Regex,
}

impl RequireExtractor {
    pub fn new() -> Self {
        Self {
            simple_re: Regex::new(r#"require\s*\(\s*['"]([^'"]+)['"]\s*\)"#).unwrap(),
            assignment_re: Regex::new(
                r#"(?:const|let|var)\s+(\w+)\s*=\s*require\s*\(\s*['"]([^'"]+)['"]\s*\)"#,
            )
            .unwrap(),
            destructure_re: Regex::new(
                r#"(?:const|let|var)\s*\{\s*([^}]+)\}\s*=\s*require\s*\(\s*['"]([^'"]+)['"]\s*\)"#,
            )
            .unwrap(),
        }
    }

    pub fn extract(&self, code: &str) -> Vec<RequireCall> {
        let mut requires = Vec::new();
        let mut seen = HashSet::new();

        self.extract_simple(code, &mut requires, &mut seen);
        self.extract_assignments(code, &mut requires, &mut seen);
        self.extract_destructured(code, &mut requires, &mut seen);

        requires
    }

    fn extract_simple(
        &self,
        code: &str,
        requires: &mut Vec<RequireCall>,
        seen: &mut HashSet<String>,
    ) {
        for cap in self.simple_re.captures_iter(code) {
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
    }

    fn extract_assignments(
        &self,
        code: &str,
        requires: &mut Vec<RequireCall>,
        seen: &mut HashSet<String>,
    ) {
        for cap in self.assignment_re.captures_iter(code) {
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
    }

    fn extract_destructured(
        &self,
        code: &str,
        requires: &mut Vec<RequireCall>,
        seen: &mut HashSet<String>,
    ) {
        for cap in self.destructure_re.captures_iter(code) {
            if let Some(module) = cap.get(2) {
                let module_path = module.as_str().to_string();
                if seen.insert(module_path.clone()) {
                    let bindings = cap
                        .get(1)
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
    }
}
