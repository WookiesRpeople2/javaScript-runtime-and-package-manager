use super::{error::{Error, Result}, filesystem::{
    extract_tarball, link_package, package_dir_name, project_dirs, read_manifest,
    update_lockfile_entry, read_lockfile,
}, npm_client::NpmClient, types::{LockedPackage, ResolvedBin}};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use rayon::prelude::*;

const MAX_DEPTH: usize = 50;

pub fn install_dependencies(dir: &Path) -> Result<()> {
    let manifest = read_manifest(dir)?;
    
    println!("Installing dependencies...");
    
    let mut all_packages: Vec<(String, String, bool)> = Vec::new();
    
    for (name, spec_val) in &manifest.dependencies {
        let spec = spec_val.as_str().unwrap_or("latest");
        all_packages.push((name.clone(), spec.to_string(), false));
    }
    
    if let Some(dev_deps) = manifest.dev_dependencies.as_ref() {
        println!("Installing devDependencies...");
        for (name, spec_val) in dev_deps {
            let spec = spec_val.as_str().unwrap_or("latest");
            all_packages.push((name.clone(), spec.to_string(), true));
        }
    }
    
    let (_, _, modules) = project_dirs(dir)?;
    all_packages.retain(|(name, _spec, _is_dev)| {
        let pkg_dir = resolve_package_path(&modules, name);
        !pkg_dir.exists()
    });
    
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let visited: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
    
    all_packages.par_iter().for_each(|(name, spec, is_dev)| {
        if let Err(e) = install_package_parallel(dir, name, spec, &visited) {
            let mut errs = errors.lock().unwrap();
            errs.push(format!("Failed to install {}: {}", name, e));
            if !is_dev {
                eprintln!("  ✗ Failed to install {}: {}", name, e);
            }
        }
    });
    
    let errs = errors.lock().unwrap();
    if !errs.is_empty() {
        return Err(Error::Package(errs.join("; ")));
    }
    
    println!("✓ All dependencies installed");
    Ok(())
}

fn install_package_parallel(
    dir: &Path,
    name: &str,
    spec: &str,
    visited: &Arc<Mutex<HashSet<String>>>,
) -> Result<()> {
    {
        let mut v = visited.lock().unwrap();
        if v.contains(name) {
            return Ok(());
        }
        v.insert(name.to_string());
    }
    
    let mut local_visited = HashSet::new();
    install_recursive(dir, name, spec, 0, &mut local_visited)
}

pub fn ensure_package(dir: &Path, name: &str, spec: &str) -> Result<()> {
    let (_, _, modules) = project_dirs(dir)?;
    let pkg_dir = resolve_package_path(&modules, name);
    
    if pkg_dir.exists() {
        return Ok(());
    }
    
    let mut visited = HashSet::new();
    install_recursive(dir, name, spec, 0, &mut visited)
}

pub fn resolve_package_bin(dir: &Path, pkg: &str) -> Result<PathBuf> {
    let resolved = resolve_package_bin_full(dir, pkg)?;
    Ok(resolved.bin_path)
}

pub fn resolve_package_bin_full(dir: &Path, pkg: &str) -> Result<ResolvedBin> {
    let (_, _, modules) = project_dirs(dir)?;
    let pkg_dir = modules.join(pkg);
    let pkg_json_path = pkg_dir.join("package.json");
    
    if !pkg_json_path.exists() {
        return Err(Error::Package(format!("package not installed: {}", pkg)));
    }
    
    let data = fs::read_to_string(&pkg_json_path)?;
    let v: serde_json::Value = serde_json::from_str(&data)?;
    
    let name = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or(pkg)
        .to_string();
    
    let version = v
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    
    let bin = v
        .get("bin")
        .ok_or_else(|| Error::Package("no bin field in package.json".to_string()))?;
    
    let bin_path = extract_bin_path(bin)?;
    
    Ok(ResolvedBin {
        bin_path: pkg_dir.join(bin_path),
        package_dir: pkg_dir,
        package_name: name,
        package_version: version,
    })
}

fn install_recursive(
    dir: &Path,
    name: &str,
    spec: &str,
    depth: usize,
    visited: &mut HashSet<String>,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::MaxDepth(format!(
            "Dependency depth exceeded for {}",
            name
        )));
    }
    
    if visited.contains(name) {
        return Ok(());
    }
    visited.insert(name.to_string());
    
    let (_, cache, modules) = project_dirs(dir)?;
    let pkg_path = resolve_package_path(&modules, name);
    
    if pkg_path.exists() {
        return Ok(());
    }
    
    let indent = "  ".repeat(depth);
    println!("{}→ Fetching {}@{}", indent, name, spec);
    
    let lockfile = read_lockfile(dir).unwrap_or_default();
    let (ver, tar_bytes, integrity) = if let Some(locked) = lockfile.packages.get(name) {
        if locked.version.parse::<f32>().is_ok() || locked.version.contains('.') {
            match NpmClient::download_tarball(&locked.resolved) {
                Ok((bytes, integ)) => {
                    let meta = NpmClient::fetch_metadata(name)?;
                    if let Some(v) = meta.versions.get(&locked.version) {
                        println!("{}✓ Using cached {} version {}", indent, name, locked.version);
                        (v.clone(), bytes, integ)
                    } else {
                        fetch_fresh(name, spec, &indent)?
                    }
                }
                Err(_) => fetch_fresh(name, spec, &indent)?
            }
        } else {
            fetch_fresh(name, spec, &indent)?
        }
    } else {
        fetch_fresh(name, spec, &indent)?
    };
    
    let pkg_dir = cache.join(package_dir_name(&ver.name, &ver.version));
    
    if !pkg_dir.exists() {
        fs::create_dir_all(&pkg_dir)?;
        extract_tarball(&tar_bytes, &pkg_dir)?;
    }
    
    link_package(&pkg_dir, &modules, &ver.name)?;
    
    update_lockfile_entry(
        dir,
        &ver.name,
        LockedPackage {
            version: ver.version.clone(),
            resolved: ver.dist.tarball.clone(),
            integrity,
        },
    )?;
    
    install_package_dependencies(dir, &pkg_dir, &modules, depth, visited)?;
    
    Ok(())
}

fn fetch_fresh(name: &str, spec: &str, indent: &str) -> Result<(super::types::NpmVersionMeta, Vec<u8>, String)> {
    let meta = NpmClient::fetch_metadata(name)?;
    let ver = NpmClient::select_version(&meta, spec)?;
    println!("{}✓ Resolved {} to version {}", indent, name, ver.version);
    let (tar_bytes, integrity) = NpmClient::download_tarball(&ver.dist.tarball)?;
    Ok((ver, tar_bytes, integrity))
}

fn install_package_dependencies(
    dir: &Path,
    pkg_dir: &Path,
    modules: &Path,
    depth: usize,
    visited: &mut HashSet<String>,
) -> Result<()> {
    let pkg_json_path = pkg_dir.join("package").join("package.json");
    
    if !pkg_json_path.exists() {
        return Ok(());
    }
    
    let data = fs::read_to_string(&pkg_json_path)?;
    let pkg_json: serde_json::Value = serde_json::from_str(&data)?;
    
    if let Some(deps) = pkg_json.get("dependencies").and_then(|d| d.as_object()) {
        for (dep_name, dep_spec) in deps {
            if let Some(spec_str) = dep_spec.as_str() {
                let dep_path = resolve_package_path(modules, dep_name);
                
                if !dep_path.exists() {
                    let indent = "  ".repeat(depth + 1);
                    if let Err(e) = install_recursive(dir, dep_name, spec_str, depth + 1, visited) {
                        eprintln!("{}✗ Failed to install dependency {}: {}", indent, dep_name, e);
                    }
                }
            }
        }
    }
    
    Ok(())
}

fn resolve_package_path(modules: &Path, name: &str) -> PathBuf {
    if name.contains('/') {
        let parts: Vec<&str> = name.splitn(2, '/').collect();
        if parts.len() == 2 {
            modules.join(parts[0]).join(parts[1])
        } else {
            modules.join(name)
        }
    } else {
        modules.join(name)
    }
}

fn extract_bin_path(bin: &serde_json::Value) -> Result<String> {
    if let Some(s) = bin.as_str() {
        Ok(s.to_string())
    } else if let Some(obj) = bin.as_object() {
        obj.values()
            .next()
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| Error::Package("invalid bin field".to_string()))
    } else {
        Err(Error::Package("invalid bin field type".to_string()))
    }
}
