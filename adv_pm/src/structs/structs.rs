use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub scripts: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub dependencies: serde_json::Map<String, serde_json::Value>,
    #[serde(default, rename = "devDependencies")]
    pub dev_dependencies: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Lockfile {
    pub packages: BTreeMap<String, LockedPackage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockedPackage {
    pub version: String,
    pub resolved: String,
    pub integrity: String,
}




#[derive(Debug, Clone, Deserialize)]
pub struct NpmDist {
    pub tarball: String,
    #[allow(dead_code)]
    pub shasum: Option<String>,
    #[serde(rename = "integrity")]
    pub _integrity: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NpmVersionMeta {
    pub name: String,
    pub version: String,
    pub dist: NpmDist,
    pub bin: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct NpmPackageMeta {
    #[serde(rename = "dist-tags")]
    pub dist_tags: HashMap<String, String>,
    pub versions: HashMap<String, NpmVersionMeta>,
}


#[derive(Debug)]
pub struct ResolvedBin {
    pub bin_path: PathBuf,
    pub package_dir: PathBuf,
    pub package_name: String,
    pub package_version: String,
}
