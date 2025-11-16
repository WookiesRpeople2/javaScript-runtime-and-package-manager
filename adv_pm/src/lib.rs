mod package;


pub use package::error::Result;
pub use package::filesystem::{add_dependency, init_project, project_dirs, read_manifest, remove_dependency};
pub use package::manager::{ensure_package, install_dependencies, resolve_package_bin, resolve_package_bin_full};
pub use package::types::{Lockfile, LockedPackage, Manifest, ResolvedBin};
