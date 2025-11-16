use super::{error::Result, types::{Lockfile, LockedPackage, Manifest}};
use std::fs;
use std::path::{Path, PathBuf};
use tar::Archive;

pub fn project_dirs(dir: &Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let root = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let cache = root.join(".node").join("cache");
    let modules = root.join("node_modules");
    
    let _ = fs::create_dir_all(&cache);
    let _ = fs::create_dir_all(&modules);
    
    Ok((root, cache, modules))
}

pub fn init_project(dir: &Path, name: &str) -> Result<()> {
    let manifest = Manifest {
        name: name.to_string(),
        version: "0.1.0".to_string(),
        dependencies: Default::default(),
        dev_dependencies: None,
        scripts: None,
    };
    
    let path = dir.join("package.json");
    let json = serde_json::to_string_pretty(&manifest)?;
    
    let temp_path = path.with_extension("tmp");
    fs::write(&temp_path, json)?;
    fs::rename(temp_path, path)?;
    
    Ok(())
}

pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    let path = dir.join("package.json");
    let data = fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&data)?)
}

pub fn write_manifest(dir: &Path, manifest: &Manifest) -> Result<()> {
    let path = dir.join("package.json");
    let temp_path = path.with_extension("tmp");
    
    fs::write(&temp_path, serde_json::to_string_pretty(manifest)?)?;
    fs::rename(temp_path, path)?;
    
    Ok(())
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
    let path = dir.join("package-lock.json");
    let temp_path = path.with_extension("tmp");
    
    fs::write(&temp_path, serde_json::to_string_pretty(lock)?)?;
    fs::rename(temp_path, path)?;
    
    Ok(())
}

pub fn add_dependency(dir: &Path, name: &str, version: &str) -> Result<()> {
    let mut manifest = read_manifest(dir)?;
    manifest.dependencies.insert(name.to_string(), serde_json::json!(version));
    write_manifest(dir, &manifest)
}

pub fn remove_dependency(dir: &Path, name: &str) -> Result<()> {
    let mut manifest = read_manifest(dir)?;
    manifest.dependencies.remove(name);
    write_manifest(dir, &manifest)?;
    
    let mut lock = read_lockfile(dir)?;
    lock.packages.remove(name);
    write_lockfile(dir, &lock)?;
    
    let (_, _, modules) = project_dirs(dir)?;
    let pkg_dir = resolve_package_path(&modules, name);
    
    if pkg_dir.exists() {
        fs::remove_dir_all(&pkg_dir)?;
    }
    
    Ok(())
}

pub fn extract_tarball(bytes: &[u8], dest: &Path) -> Result<()> {
    let gz = flate2::read::GzDecoder::new(bytes);
    let mut arch = Archive::new(gz);
    
    arch.set_preserve_permissions(false);
    arch.set_preserve_mtime(false);
    arch.unpack(dest)?;
    
    Ok(())
}

pub fn copy_dir_all(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    
    for entry in walkdir::WalkDir::new(from).min_depth(1) {
        let entry = entry?;
        let path = entry.path();
        let rel = path.strip_prefix(from).unwrap();
        let dest = to.join(rel);
        
        if entry.file_type().is_dir() {
            let _ = fs::create_dir_all(&dest);
        } else if entry.file_type().is_file() {
            if let Some(p) = dest.parent() {
                let _ = fs::create_dir_all(p);
            }
            
            let metadata = fs::metadata(path)?;
            if metadata.len() > 1024 * 1024 {
                let mut src = fs::File::open(path)?;
                let mut dst = fs::File::create(&dest)?;
                std::io::copy(&mut src, &mut dst)?;
            } else {
                fs::copy(path, &dest)?;
            }
        }
    }
    Ok(())
}

pub fn link_package(pkg_root: &Path, modules: &Path, name: &str) -> Result<()> {
    let link = resolve_package_path(modules, name);
    
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)?;
    }
    
    if link.exists() {
        let _ = fs::remove_dir_all(&link);
    }
    
    let actual = pkg_root.join("package");
    
    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(&actual, &link).is_ok() {
            return Ok(());
        }
    }
    
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_dir(&actual, &link).is_ok() {
            return Ok(());
        }
    }
    
    copy_dir_all(&actual, &link)?;
    
    Ok(())
}

pub fn package_dir_name(name: &str, version: &str) -> String {
    let safe_name = name.replace('/', "_").replace('@', "");
    format!("{}_{}", safe_name, version)
}

pub fn update_lockfile_entry(dir: &Path, name: &str, package: LockedPackage) -> Result<()> {
    let mut lock = read_lockfile(dir)?;
    lock.packages.insert(name.to_string(), package);
    write_lockfile(dir, &lock)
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
