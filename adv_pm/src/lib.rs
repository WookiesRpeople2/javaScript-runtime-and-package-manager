
use anyhow::{bail, Context, Result};
use base64::Engine;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tar::Archive;
use structs::structs::{LockedPackage, NpmPackageMeta, NpmVersionMeta};
use helpers::lockfile::{project_dirs, read_lockfile, write_lockfile, read_manifest};

pub mod helpers;
pub mod structs;


fn npm_metadata(name: &str) -> Result<NpmPackageMeta> {
    let url = format!("https://registry.npmjs.org/{}", name);
    let res = reqwest::blocking::get(url)?.error_for_status()?;
    Ok(res.json()?)
}

fn select_version(meta: &NpmPackageMeta, spec: &str) -> Result<NpmVersionMeta> {
    let version = if spec == "latest" {
        meta
            .dist_tags
            .get("latest")
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no latest dist-tag"))?
    } else {
        spec.to_string()
    };
    let v = meta
        .versions
        .get(&version)
        .ok_or_else(|| anyhow::anyhow!("version not found"))?;
    Ok(v.clone())
}

fn download_tarball(url: &str) -> Result<(Vec<u8>, String)> {
    let res = reqwest::blocking::get(url)?.error_for_status()?;
    let bytes = res.bytes()?.to_vec();
    let hash = Sha256::digest(&bytes);
    Ok((
        bytes,
        format!(
            "sha256-{}",
            base64::engine::general_purpose::STANDARD.encode(hash)
        ),
    ))
}

fn extract_tarball(bytes: &[u8], dest: &Path) -> Result<()> {
    let gz = flate2::read::GzDecoder::new(bytes);
    let mut arch = Archive::new(gz);
    arch.unpack(dest)?;
    Ok(())
}

fn package_dir_name(name: &str, version: &str) -> String {
    format!("{}_{}", name.replace('/', "_"), version)
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry?;
        let path = entry.path();
        let rel = path.strip_prefix(from).unwrap();
        let dest = to.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&dest)?;
        } else if entry.file_type().is_file() {
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(path, &dest)?;
        }
    }
    Ok(())
}

fn link_into_modules(pkg_root: &Path, modules: &Path, name: &str) -> Result<()> {
    let link = modules.join(name);
    if link.exists() {
        let _ = fs::remove_dir_all(&link);
    }
    // npm tarballs usually contain package/ prefix
    let actual = pkg_root.join("package");
    match std::os::unix::fs::symlink(&actual, &link) {
        Ok(_) => {}
        Err(_) => {
            copy_dir_all(&actual, &link).context("copy fallback when symlink fails")?;
        }
    }
    Ok(())
}

fn install_one(dir: &Path, name: &str, spec: &str) -> Result<()> {
    let mut lock = read_lockfile(dir)?;
    let (_root, cache, modules) = project_dirs(dir)?;
    let meta = npm_metadata(name)?;
    let ver = select_version(&meta, spec)?;
    let (tar_bytes, integrity) = download_tarball(&ver.dist.tarball)?;
    let pkg_dir = cache.join(package_dir_name(&ver.name, &ver.version));
    if !pkg_dir.exists() {
        fs::create_dir_all(&pkg_dir)?;
        extract_tarball(&tar_bytes, &pkg_dir)?;
    }
    link_into_modules(&pkg_dir, &modules, &ver.name)?;
    lock.packages.insert(
        ver.name.clone(),
        LockedPackage {
            version: ver.version.clone(),
            resolved: ver.dist.tarball.clone(),
            integrity,
        },
    );
    write_lockfile(dir, &lock)?;
    Ok(())
}

pub fn install_dependencies(dir: &Path) -> Result<()> {
    let manifest = read_manifest(dir)?;
    for (name, spec_val) in manifest.dependencies.iter() {
        let spec = spec_val.as_str().unwrap_or("latest");
        install_one(dir, name, spec)?;
    }
    Ok(())
}

pub fn ensure_package(dir: &Path, name: &str, spec: &str) -> Result<()> {
    let (_root, _cache, modules) = project_dirs(dir)?;
    let pkg_dir = modules.join(name);
    if pkg_dir.exists() { return Ok(()); }
    install_one(dir, name, spec)
}

pub fn resolve_package_bin(dir: &Path, pkg: &str) -> Result<PathBuf> {
    let (_root, _cache, modules) = project_dirs(dir)?;
    let pkg_dir = modules.join(pkg);
    let pkg_json = pkg_dir.join("package.json");
    if !pkg_json.exists() {
        bail!("package not installed: {}", pkg);
    }
    let data = fs::read_to_string(&pkg_json)?;
    let v: serde_json::Value = serde_json::from_str(&data)?;
    let bin = v
        .get("bin")
        .ok_or_else(|| anyhow::anyhow!("no bin field"))?;
    let bin_path = if bin.is_string() {
        bin.as_str().unwrap().to_string()
    } else if bin.is_object() {
        bin.as_object()
            .unwrap()
            .values()
            .next()
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("invalid bin"))?
            .to_string()
    } else {
        bail!("invalid bin field")
    };
    Ok(pkg_dir.join(bin_path))
}

/// Represents resolved binary information for a package
#[derive(Debug)]
pub struct ResolvedBin {
    pub bin_path: PathBuf,
    pub package_dir: PathBuf,
    pub package_name: String,
    pub package_version: String,
}

pub fn resolve_package_bin_full(dir: &Path, pkg: &str) -> Result<ResolvedBin> {
    let (_root, _cache, modules) = project_dirs(dir)?;
    let pkg_dir = modules.join(pkg);
    let pkg_json = pkg_dir.join("package.json");
    
    if !pkg_json.exists() {
        bail!("package not installed: {}", pkg);
    }
    
    let data = fs::read_to_string(&pkg_json)?;
    let v: serde_json::Value = serde_json::from_str(&data)?;
    
    let name = v.get("name")
        .and_then(|n| n.as_str())
        .unwrap_or(pkg)
        .to_string();
    
    let version = v.get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    
    let bin = v
        .get("bin")
        .ok_or_else(|| anyhow::anyhow!("no bin field in package.json"))?;
    
    let bin_path = if bin.is_string() {
        bin.as_str().unwrap().to_string()
    } else if bin.is_object() {
        bin.as_object()
            .unwrap()
            .values()
            .next()
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("invalid bin field"))?
            .to_string()
    } else {
        bail!("invalid bin field type")
    };
    
    Ok(ResolvedBin {
        bin_path: pkg_dir.join(bin_path),
        package_dir: pkg_dir,
        package_name: name,
        package_version: version,
    })
}

pub fn remove_dependency(dir: &Path, name: &str) -> Result<()> {
    let mut manifest = read_manifest(dir)?;
    manifest.dependencies.remove(name);
    let path = dir.join("package.json");
    fs::write(&path, serde_json::to_string_pretty(&manifest)?)?;
    
    let mut lock = read_lockfile(dir)?;
    lock.packages.remove(name);
    write_lockfile(dir, &lock)?;
    
    let (_root, _cache, modules) = project_dirs(dir)?;
    let pkg_dir = modules.join(name);
    if pkg_dir.exists() {
        fs::remove_dir_all(&pkg_dir)?;
    }
    
    Ok(())
}
