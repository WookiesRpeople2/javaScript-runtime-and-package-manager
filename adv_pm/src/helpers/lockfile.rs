use std::fs;
use std::path::{Path, PathBuf};
use anyhow::{Result, Context};
use crate::structs::structs::{Manifest, Lockfile};

pub fn project_dirs(dir: &Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let root = dir.canonicalize().unwrap_or(dir.to_path_buf());
    let cache = root.join(".node").join("cache");
    let modules = root.join("node_modules");
    fs::create_dir_all(&cache)?;
    fs::create_dir_all(&modules)?;
    Ok((root, cache, modules))
}


pub fn init_project(dir: &Path, name: &str) -> Result<()> {
    let manifest = Manifest {
        name: name.to_string(),
        version: "0.1.0".into(),
        dependencies: Default::default(),
    };
    let path = dir.join("package.json");
    let json = serde_json::to_string_pretty(&manifest)?;
    fs::write(&path, json).with_context(|| format!("write {}", path.display()))?;
    
    fs::write(dir.join("package-lock.json"), serde_json::to_string_pretty(&Lockfile::default())?)?;
    Ok(())
}

pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    let path = dir.join("package.json");
    let data = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let manifest: Manifest = serde_json::from_str(&data)?;
    Ok(manifest)
}

pub fn read_lockfile(dir: &Path) -> Result<Lockfile> {
    let path = dir.join("package-lock.json");
    if !path.exists() {
        return Ok(Lockfile::default());
    }
    let data = fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&data)?)
}

pub fn write_lockfile(dir: &Path, lock: &Lockfile) -> Result<()> {
    fs::write(dir.join("package-lock.json"), serde_json::to_string_pretty(lock)?)?;
    Ok(())
}

pub fn add_dependency(dir: &Path, name: &str, version: &str) -> Result<()> {
    let mut manifest = read_manifest(dir)?;
    manifest
        .dependencies
        .insert(name.to_string(), serde_json::json!(version));
    let path = dir.join("package.json");
    fs::write(&path, serde_json::to_string_pretty(&manifest)?)?;
    Ok(())
}
