use std::path::{Path, PathBuf};

pub struct PathNormalizer {
    project_root: PathBuf,
}

impl PathNormalizer {
    pub fn new(project_root: PathBuf) -> Self {
        Self { project_root }
    }

    pub fn normalize(&self, path: &str) -> String {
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

    pub fn get_relative_path(&self, file_path: &Path) -> String {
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

    pub fn get_relative_dir(&self, file_path: &Path) -> String {
        file_path
            .parent()
            .and_then(|p| p.strip_prefix(&self.project_root).ok())
            .unwrap_or_else(|| Path::new("."))
            .to_string_lossy()
            .replace('\\', "/")
    }
}
