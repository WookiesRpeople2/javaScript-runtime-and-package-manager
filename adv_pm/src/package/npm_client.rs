use super::{error::{Error, Result}, semver::{Version, VersionMatcher}, types::{NpmPackageMeta, NpmVersionMeta}};
use base64::Engine;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use once_cell::sync::Lazy;

static CLIENT: Lazy<reqwest::blocking::Client> = Lazy::new(|| {
    reqwest::blocking::Client::builder()
        .pool_max_idle_per_host(10)
        .pool_idle_timeout(std::time::Duration::from_secs(90))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("Failed to create HTTP client")
});

static METADATA_CACHE: Lazy<Arc<Mutex<HashMap<String, Arc<NpmPackageMeta>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

pub struct NpmClient;

impl NpmClient {
    pub fn fetch_metadata(name: &str) -> Result<NpmPackageMeta> {
        {
            let cache = METADATA_CACHE.lock().unwrap();
            if let Some(cached) = cache.get(name) {
                return Ok((**cached).clone());
            }
        }
        
        let url = format!("https://registry.npmjs.org/{}", name);
        let res = CLIENT.get(&url).send()?.error_for_status()?;
        let meta: NpmPackageMeta = res.json()?;
        
        {
            let mut cache = METADATA_CACHE.lock().unwrap();
            cache.insert(name.to_string(), meta.clone().into());
        }
        
        Ok(meta)
    }
    
    pub fn select_version(meta: &NpmPackageMeta, spec: &str) -> Result<NpmVersionMeta> {
        let spec = Self::normalize_spec(spec);
        let spec = spec.trim();
        
        if spec == "latest" || spec.is_empty() || spec == "*" {
            return Self::get_latest_version(meta);
        }
        
        if Self::is_exact_version(spec) {
            if let Some(v) = meta.versions.get(spec) {
                return Ok(v.clone());
            }
        }
        
        Self::find_best_match(meta, spec)
    }
    
    pub fn download_tarball(url: &str) -> Result<(Vec<u8>, String)> {
        let res = CLIENT.get(url).send()?.error_for_status()?;
        let bytes = res.bytes()?.to_vec();
        
        let hash = Sha256::digest(&bytes);
        let integrity = format!(
            "sha256-{}",
            base64::engine::general_purpose::STANDARD.encode(hash)
        );
        Ok((bytes, integrity))
    }
    
    fn normalize_spec(spec: &str) -> String {
        let spec = spec.trim();
        if spec.is_empty() || spec == "latest" {
            return spec.to_string();
        }
        
        if spec.contains(' ') {
            let parts: Vec<&str> = spec.split_whitespace().collect();
            if parts.len() == 2 {
                let first = parts[0];
                let second = parts[1];
                
                if second.parse::<u32>().is_ok() && first.matches('.').count() == 1 {
                    if first.starts_with(">=") || first.starts_with(">") || 
                       first.starts_with("<=") || first.starts_with("<") ||
                       first.starts_with("^") || first.starts_with("~") {
                        return format!("{}.{}", first, second);
                    }
                }
            }
        }
        
        Self::expand_partial_version(spec)
    }
    
    fn expand_partial_version(spec: &str) -> String {
        if spec.contains('^') || spec.contains('~') || spec.contains('>') || 
           spec.contains('<') || spec.contains('=') || spec == "latest" {
            return spec.to_string();
        }
        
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
            _ => {}
        }
        
        spec.to_string()
    }
    
    fn is_exact_version(spec: &str) -> bool {
        !spec.contains('^') && !spec.contains('~') && 
        !spec.contains('>') && !spec.contains('<') && 
        !spec.contains('=') && !spec.contains(' ')
    }
    
    fn get_latest_version(meta: &NpmPackageMeta) -> Result<NpmVersionMeta> {
        let version = meta
            .dist_tags
            .get("latest")
            .ok_or_else(|| Error::Package("no latest dist-tag".to_string()))?;
        
        meta.versions
            .get(version)
            .cloned()
            .ok_or_else(|| Error::Package(format!("version not found: {}", version)))
    }
    
    fn find_best_match(meta: &NpmPackageMeta, spec: &str) -> Result<NpmVersionMeta> {
        let mut matching_versions: Vec<(&String, &NpmVersionMeta)> = meta
            .versions
            .iter()
            .filter(|(version, _)| {
                VersionMatcher::matches(version, spec).unwrap_or(false)
            })
            .collect();
        
        if matching_versions.is_empty() {
            return Err(Error::Package(format!(
                "No matching version found for spec: {}",
                spec
            )));
        }
        
        matching_versions.sort_by(|(a, _), (b, _)| {
            let a_parts = Version::parse(a).unwrap_or(Version { major: 0, minor: 0, patch: 0 });
            let b_parts = Version::parse(b).unwrap_or(Version { major: 0, minor: 0, patch: 0 });
            b_parts.cmp(&a_parts)
        });
        
        Ok(matching_versions[0].1.clone())
    }
}
