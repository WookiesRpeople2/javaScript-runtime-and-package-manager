use super::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}
pub struct VersionMatcher;

impl Version {
    pub fn parse(version: &str) -> Result<Self> {
        let parts: Vec<&str> = version.split('.').collect();
        if parts.len() != 3 {
            return Err(Error::Semver(format!("Invalid semver: {}", version)));
        }
        
        Ok(Self {
            major: parts[0].parse().map_err(|_| Error::Semver(format!("Invalid major version: {}", parts[0])))?,
            minor: parts[1].parse().map_err(|_| Error::Semver(format!("Invalid minor version: {}", parts[1])))?,
            patch: parts[2].parse().map_err(|_| Error::Semver(format!("Invalid patch version: {}", parts[2])))?,
        })
    }
    
    pub fn parse_flexible(version: &str) -> Result<Self> {
        let version = version.split('-').next().unwrap_or(version);
        let version = version.split('+').next().unwrap_or(version);
        
        let parts: Vec<&str> = version.split('.').collect();
        if parts.is_empty() || parts.len() > 3 {
            return Err(Error::Semver(format!("Invalid semver: {}", version)));
        }
        
        let major = parts.get(0).and_then(|s| s.parse().ok()).unwrap_or(0);
        let minor = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let patch = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        
        Ok(Self { major, minor, patch })
    }
}



impl VersionMatcher {
    pub fn matches(version: &str, spec: &str) -> Result<bool> {
        let spec = Self::normalize_spec(spec);
        let spec = spec.trim();
        
        if spec.contains(' ') && !spec.starts_with('^') && !spec.starts_with('~') {
            return Self::matches_range(version, spec);
        }
        
        Self::matches_single(version, spec)
    }
    
    fn normalize_spec(spec: &str) -> String {
        let spec = spec.trim();
        
        if spec.is_empty() || spec == "latest" {
            return spec.to_string();
        }
        
        let spec = Self::handle_space_separated(spec);
        Self::expand_partial_version(&spec)
    }
    
    fn handle_space_separated(spec: &str) -> String {
        if !spec.contains(' ') {
            return spec.to_string();
        }
        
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
        
        spec.to_string()
    }
    
    fn expand_partial_version(spec: &str) -> String {
        if spec.contains('^') || spec.contains('~') || spec.contains('>') || 
           spec.contains('<') || spec.contains('=') || spec == "latest" || spec.is_empty() {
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
    
    fn matches_range(version: &str, spec: &str) -> Result<bool> {
        for part in spec.split_whitespace() {
            if !Self::matches_single(version, part)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    
    fn matches_single(version: &str, spec: &str) -> Result<bool> {
        let spec = spec.trim();
        
        if let Some(base) = spec.strip_prefix(">=") {
            let v_parts = Version::parse(version)?;
            let s_parts = Version::parse_flexible(base.trim())?;
            return Ok(v_parts >= s_parts);
        }
        
        if let Some(base) = spec.strip_prefix('>') {
            let v_parts = Version::parse(version)?;
            let s_parts = Version::parse_flexible(base.trim())?;
            return Ok(v_parts > s_parts);
        }
        
        if let Some(base) = spec.strip_prefix("<=") {
            let v_parts = Version::parse(version)?;
            let s_parts = Version::parse_flexible(base.trim())?;
            return Ok(v_parts <= s_parts);
        }
        
        if let Some(base) = spec.strip_prefix('<') {
            let v_parts = Version::parse(version)?;
            let s_parts = Version::parse_flexible(base.trim())?;
            return Ok(v_parts < s_parts);
        }
        
        if let Some(base_version) = spec.strip_prefix('^') {
            return Self::matches_caret(version, base_version);
        }
        
        if let Some(base_version) = spec.strip_prefix('~') {
            return Self::matches_tilde(version, base_version);
        }
        
        Ok(version == spec)
    }
    
    fn matches_caret(version: &str, spec: &str) -> Result<bool> {
        let v = Version::parse(version)?;
        let s = Version::parse_flexible(spec)?;
        
        if v.major != s.major {
            return Ok(false);
        }
        
        if s.major > 0 {
            Ok(v.major == s.major && (v.minor > s.minor || (v.minor == s.minor && v.patch >= s.patch)))
        } else if s.minor > 0 {
            Ok(v.minor == s.minor && v.patch >= s.patch)
        } else {
            Ok(v.patch == s.patch)
        }
    }
    
    fn matches_tilde(version: &str, spec: &str) -> Result<bool> {
        let v = Version::parse(version)?;
        let s = Version::parse_flexible(spec)?;
        
        Ok(v.major == s.major && v.minor == s.minor && v.patch >= s.patch)
    }
}
