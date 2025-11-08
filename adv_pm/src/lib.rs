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

fn parse_semver(version: &str) -> Result<(u32, u32, u32)> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3 {
        bail!("Invalid semver: {}", version);
    }
    Ok((
        parts[0].parse()?,
        parts[1].parse()?,
        parts[2].parse()?,
    ))
}

fn matches_caret_range(version: &str, spec: &str) -> Result<bool> {
    let (v_major, v_minor, v_patch) = parse_semver(version)?;
    let (s_major, s_minor, s_patch) = parse_semver(spec)?;
    
    if v_major != s_major {
        return Ok(false);
    }
    
    if s_major > 0 {
        // ^1.2.3 := >=1.2.3 <2.0.0
        Ok(v_major == s_major && (v_minor > s_minor || (v_minor == s_minor && v_patch >= s_patch)))
    } else if s_minor > 0 {
        // ^0.2.3 := >=0.2.3 <0.3.0
        Ok(v_minor == s_minor && v_patch >= s_patch)
    } else {
        // ^0.0.3 := >=0.0.3 <0.0.4
        Ok(v_patch == s_patch)
    }
}

fn matches_tilde_range(version: &str, spec: &str) -> Result<bool> {
    let (v_major, v_minor, v_patch) = parse_semver(version)?;
    let (s_major, s_minor, s_patch) = parse_semver(spec)?;
    
    // ~1.2.3 := >=1.2.3 <1.3.0
    Ok(v_major == s_major && v_minor == s_minor && v_patch >= s_patch)
}

fn select_version(meta: &NpmPackageMeta, spec: &str) -> Result<NpmVersionMeta> {
    let spec = spec.trim();
    
    // Handle "latest" tag
    if spec == "latest" || spec.is_empty() {
        let version = meta
            .dist_tags
            .get("latest")
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no latest dist-tag"))?;
        let v = meta
            .versions
            .get(&version)
            .ok_or_else(|| anyhow::anyhow!("version not found: {}", version))?;
        return Ok(v.clone());
    }
    
    // Handle exact version (no prefix)
    if !spec.starts_with('^') && !spec.starts_with('~') && !spec.starts_with('>') && !spec.starts_with('<') && !spec.starts_with('=') {
        if let Some(v) = meta.versions.get(spec) {
            return Ok(v.clone());
        }
    }
    
    // Handle caret range (^)
    if let Some(base_version) = spec.strip_prefix('^') {
        let mut matching_versions: Vec<(&String, &NpmVersionMeta)> = meta
            .versions
            .iter()
            .filter(|(version, _)| {
                matches_caret_range(version, base_version).unwrap_or(false)
            })
            .collect();
        
        if !matching_versions.is_empty() {
            // Sort by version (descending) and pick the latest
            matching_versions.sort_by(|(a, _), (b, _)| {
                let a_parts = parse_semver(a).unwrap_or((0, 0, 0));
                let b_parts = parse_semver(b).unwrap_or((0, 0, 0));
                b_parts.cmp(&a_parts)
            });
            
            return Ok(matching_versions[0].1.clone());
        }
    }
    
    // Handle tilde range (~)
    if let Some(base_version) = spec.strip_prefix('~') {
        let mut matching_versions: Vec<(&String, &NpmVersionMeta)> = meta
            .versions
            .iter()
            .filter(|(version, _)| {
                matches_tilde_range(version, base_version).unwrap_or(false)
            })
            .collect();
        
        if !matching_versions.is_empty() {
            matching_versions.sort_by(|(a, _), (b, _)| {
                let a_parts = parse_semver(a).unwrap_or((0, 0, 0));
                let b_parts = parse_semver(b).unwrap_or((0, 0, 0));
                b_parts.cmp(&a_parts)
            });
            
            return Ok(matching_versions[0].1.clone());
        }
    }
    
    // Handle >= and > prefixes (simple implementation)
    if spec.starts_with(">=") {
        let base_version = spec.trim_start_matches(">=").trim();
        let mut matching_versions: Vec<(&String, &NpmVersionMeta)> = meta
            .versions
            .iter()
            .filter(|(version, _)| {
                if let (Ok(v_parts), Ok(s_parts)) = (parse_semver(version), parse_semver(base_version)) {
                    v_parts >= s_parts
                } else {
                    false
                }
            })
            .collect();
        
        if !matching_versions.is_empty() {
            matching_versions.sort_by(|(a, _), (b, _)| {
                let a_parts = parse_semver(a).unwrap_or((0, 0, 0));
                let b_parts = parse_semver(b).unwrap_or((0, 0, 0));
                b_parts.cmp(&a_parts)
            });
            
            return Ok(matching_versions[0].1.clone());
        }
    }
    
    bail!("No matching version found for spec: {}", spec)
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
    
    println!("  → Fetching {}@{}", name, spec);
    
    let meta = npm_metadata(name)?;
    let ver = select_version(&meta, spec)?;
    
    println!("  ✓ Resolved {} to version {}", name, ver.version);
    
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
    
    println!("Installing dependencies...");
    
    // Install regular dependencies
    for (name, spec_val) in manifest.dependencies.iter() {
        let spec = spec_val.as_str().unwrap_or("latest");
        if let Err(e) = install_one(dir, name, spec) {
            eprintln!("  ✗ Failed to install {}: {}", name, e);
            return Err(e);
        }
    }
    
    if let Some(dev_deps) = manifest.dev_dependencies.as_ref() {
        println!("Installing devDependencies...");
        for (name, spec_val) in dev_deps.iter() {
            let spec = spec_val.as_str().unwrap_or("latest");
            if let Err(e) = install_one(dir, name, spec) {
                eprintln!("  ✗ Failed to install {}: {}", name, e);
                // Don't fail on devDependencies errors, just warn
                eprintln!("  ⚠ Continuing despite devDependency error");
            }
        }
    }
    
    println!("✓ All dependencies installed");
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

pub fn resolve_package_bin_full(dir: &Path, pkg: &str) -> Result<structs::structs::ResolvedBin> {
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
    
    Ok(structs::structs::ResolvedBin {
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
