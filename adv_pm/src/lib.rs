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

fn parse_semver_flexible(version: &str) -> Result<(u32, u32, u32)> {
    let version = version.split('-').next().unwrap_or(version);
    let version = version.split('+').next().unwrap_or(version);
    
    let parts: Vec<&str> = version.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        bail!("Invalid semver: {}", version);
    }
    
    let major = parts.get(0).and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    
    Ok((major, minor, patch))
}

fn expand_partial_version(spec: &str) -> String {
    let spec = spec.trim();
    
    if !spec.contains('^') && !spec.contains('~') && !spec.contains('>') && 
       !spec.contains('<') && !spec.contains('=') && spec != "latest" && !spec.is_empty() {
        
        let parts: Vec<&str> = spec.split('.').collect();
        
        match parts.len() {
            1 => {
                if let Ok(major) = parts[0].parse::<u32>() {
                    return format!(">=1.0.0 <{}.0.0", major + 1);
                }
            }
            2 => {
                if let (Ok(major), Ok(minor)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                    return format!(">={}.{}.0 <{}.{}.0", major, minor, major, minor + 1);
                }
            }
            3 => {
                return spec.to_string();
            }
            _ => {}
        }
    }
    
    spec.to_string()
}


fn normalize_spec(spec: &str) -> String {
    let spec = spec.trim();
    
    if spec.is_empty() || spec == "latest" {
        return spec.to_string();
    }
    
    let spec = if spec.contains(' ') {
        let parts: Vec<&str> = spec.split_whitespace().collect();
        
        if parts.len() == 2 {
            let first = parts[0];
            let second = parts[1];
            
            if second.parse::<u32>().is_ok() {
                let dots_in_first = first.matches('.').count();
                
                if dots_in_first == 1 && 
                   (first.starts_with(">=") || first.starts_with(">") || 
                    first.starts_with("<=") || first.starts_with("<") ||
                    first.starts_with("^") || first.starts_with("~")) {
                    format!("{}.{}", first, second)
                } else {
                    spec.to_string()
                }
            } else {
                spec.to_string()
            }
        } else {
            spec.to_string()
        }
    } else {
        spec.to_string()
    };
    
    expand_partial_version(&spec)
}

fn matches_caret_range(version: &str, spec: &str) -> Result<bool> {
    let (v_major, v_minor, v_patch) = parse_semver(version)?;
    let (s_major, s_minor, s_patch) = parse_semver_flexible(spec)?;
    
    if v_major != s_major {
        return Ok(false);
    }
    
    if s_major > 0 {
        Ok(v_major == s_major && (v_minor > s_minor || (v_minor == s_minor && v_patch >= s_patch)))
    } else if s_minor > 0 {
        Ok(v_minor == s_minor && v_patch >= s_patch)
    } else {
        Ok(v_patch == s_patch)
    }
}

fn matches_tilde_range(version: &str, spec: &str) -> Result<bool> {
    let (v_major, v_minor, v_patch) = parse_semver(version)?;
    let (s_major, s_minor, s_patch) = parse_semver_flexible(spec)?;
    
    Ok(v_major == s_major && v_minor == s_minor && v_patch >= s_patch)
}

fn matches_single_range(version: &str, spec: &str) -> Result<bool> {
    let spec = spec.trim();
    
    if let Some(base) = spec.strip_prefix(">=") {
        let base = base.trim();
        let v_parts = parse_semver(version)?;
        let s_parts = parse_semver_flexible(base)?;
        return Ok(v_parts >= s_parts);
    }
    
    if let Some(base) = spec.strip_prefix('>') {
        let base = base.trim();
        let v_parts = parse_semver(version)?;
        let s_parts = parse_semver_flexible(base)?;
        return Ok(v_parts > s_parts);
    }
    
    if let Some(base) = spec.strip_prefix("<=") {
        let base = base.trim();
        let v_parts = parse_semver(version)?;
        let s_parts = parse_semver_flexible(base)?;
        return Ok(v_parts <= s_parts);
    }
    
    if let Some(base) = spec.strip_prefix('<') {
        let base = base.trim();
        let v_parts = parse_semver(version)?;
        let s_parts = parse_semver_flexible(base)?;
        return Ok(v_parts < s_parts);
    }
    
    if let Some(base_version) = spec.strip_prefix('^') {
        return matches_caret_range(version, base_version);
    }
    
    if let Some(base_version) = spec.strip_prefix('~') {
        return matches_tilde_range(version, base_version);
    }
    
    Ok(version == spec)
}

fn matches_version_range(version: &str, spec: &str) -> Result<bool> {
    let spec = normalize_spec(spec);
    let spec = spec.trim();
    
    if spec.contains(' ') && !spec.starts_with('^') && !spec.starts_with('~') {
        let parts: Vec<&str> = spec.split_whitespace().collect();
        
        for part in parts {
            if !matches_single_range(version, part)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    
    matches_single_range(version, spec)
}

fn select_version(meta: &NpmPackageMeta, spec: &str) -> Result<NpmVersionMeta> {
    let spec = normalize_spec(spec);
    let spec = spec.trim();
    
    if spec == "latest" || spec.is_empty() || spec == "*" {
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
    
    if !spec.contains('^') && !spec.contains('~') && !spec.contains('>') && !spec.contains('<') && !spec.contains('=') && !spec.contains(' ') {
        if let Some(v) = meta.versions.get(spec) {
            return Ok(v.clone());
        }
    }
    
    let mut matching_versions: Vec<(&String, &NpmVersionMeta)> = meta
        .versions
        .iter()
        .filter(|(version, _)| {
            matches_version_range(version, &spec).unwrap_or(false)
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
    
    bail!("No matching version found for spec: {} (normalized from original)", spec)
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
    let link = if name.contains('/') {
        let parts: Vec<&str> = name.splitn(2, '/').collect();
        if parts.len() == 2 {
            let scope_dir = modules.join(parts[0]);
            fs::create_dir_all(&scope_dir)?;
            scope_dir.join(parts[1])
        } else {
            modules.join(name)
        }
    } else {
        modules.join(name)
    };
    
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

fn package_dir_name(name: &str, version: &str) -> String {
    let safe_name = name.replace('/', "_").replace('@', "");
    format!("{}_{}", safe_name, version)
}

fn install_with_deps(dir: &Path, name: &str, spec: &str, depth: usize) -> Result<()> {
    const MAX_DEPTH: usize = 50; // Prevent infinite recursion
    if depth > MAX_DEPTH {
        bail!("Dependency depth exceeded for {}", name);
    }
    
    let mut lock = read_lockfile(dir)?;
    let (_root, cache, modules) = project_dirs(dir)?;
    
    if depth == 0 {
        println!("  → Fetching {}@{}", name, spec);
    } else {
        println!("{}→ Fetching {}@{}", "  ".repeat(depth), name, spec);
    }
    
    let meta = npm_metadata(name)?;
    let ver = select_version(&meta, spec)?;
    
    if depth == 0 {
        println!("  ✓ Resolved {} to version {}", name, ver.version);
    } else {
        println!("{}✓ Resolved {} to version {}", "  ".repeat(depth), name, ver.version);
    }
    
    let (tar_bytes, integrity) = download_tarball(&ver.dist.tarball)?;
    let pkg_dir = cache.join(package_dir_name(&ver.name, &ver.version));
    
    let needs_extraction = !pkg_dir.exists();
    if needs_extraction {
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
    
    let pkg_json_path = pkg_dir.join("package").join("package.json");
    if pkg_json_path.exists() {
        if let Ok(data) = fs::read_to_string(&pkg_json_path) {
            if let Ok(pkg_json) = serde_json::from_str::<serde_json::Value>(&data) {
                if let Some(deps) = pkg_json.get("dependencies").and_then(|d| d.as_object()) {
                    for (dep_name, dep_spec) in deps {
                        if let Some(spec_str) = dep_spec.as_str() {
                            let dep_path = if dep_name.contains('/') {
                                let parts: Vec<&str> = dep_name.splitn(2, '/').collect();
                                if parts.len() == 2 {
                                    modules.join(parts[0]).join(parts[1])
                                } else {
                                    modules.join(dep_name)
                                }
                            } else {
                                modules.join(dep_name)
                            };
                            
                            let dep_exists = dep_path.exists();
                            if !dep_exists {
                                if let Err(e) = install_with_deps(dir, dep_name, spec_str, depth + 1) {
                                    eprintln!("{}✗ Failed to install dependency {}: {}", 
                                             "  ".repeat(depth + 1), dep_name, e);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    Ok(())
}

fn install_one(dir: &Path, name: &str, spec: &str) -> Result<()> {
    install_with_deps(dir, name, spec, 0)
}

pub fn install_dependencies(dir: &Path) -> Result<()> {
    let manifest = read_manifest(dir)?;
    
    println!("Installing dependencies...");
    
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
    
    let pkg_dir = if name.contains('/') {
        let parts: Vec<&str> = name.splitn(2, '/').collect();
        if parts.len() == 2 {
            modules.join(parts[0]).join(parts[1])
        } else {
            modules.join(name)
        }
    } else {
        modules.join(name)
    };
    
    if pkg_dir.exists() {
        fs::remove_dir_all(&pkg_dir)?;
    }
    
    Ok(())
}
