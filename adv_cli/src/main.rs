use anyhow::Result;
use clap::{Parser, Subcommand};
use std::process::Command;
use adv_pm::helpers::lockfile::{init_project, add_dependency};

#[derive(Parser, Debug)]
#[command(author, version, about = "Adv: Rust runtime + Package manager", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(alias = "r")]
    Run { 
        target: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Init { name: String },
    #[command(alias = "i")]
    Install {
        package: Option<String>,
        #[arg(short, long)]
        version: Option<String>,
    },
    #[command(alias = "u")]
    Uninstall {
        name: String,
    },
    #[command(alias = "x")]
    Exec {
        package: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Run { target, args } => {
            let path = std::path::Path::new(&target);
            
            if path.exists() && path.is_file() {
                adv_runtime::JsRuntime::run_file(&target)?;
            } else {
                match adv_runtime::JsRuntime::run_script_from_package_json(&target, &args) {
                    Ok(_) => {},
                    Err(e) => {
                        eprintln!("Error: Could not find file '{}' or script in package.json", target);
                        eprintln!("Details: {}", e);
                        std::process::exit(1);
                    }
                }
            }        
        },
        Commands::Init { name } => {
            init_project(std::path::Path::new("."), &name)?;
            println!("Initialized adv project: {}", name);
        }
        Commands::Install { package, version } => {
            match package {
                Some(pkg_name) => {
                    let pkg_version = version.unwrap_or_else(|| "latest".to_string());
                    add_dependency(std::path::Path::new("."), &pkg_name, &pkg_version)?;
                    adv_pm::install_dependencies(std::path::Path::new("."))?;
                    println!("Installed: {}@{}", pkg_name, pkg_version);
                }
                None => {
                    adv_pm::install_dependencies(std::path::Path::new("."))?;
                    println!("Installed dependencies.");
                }
            }
        }
        Commands::Uninstall { name } => {
            adv_pm::remove_dependency(std::path::Path::new("."), &name)?;
            println!("Removed dependency: {}", name);
        },
        Commands::Exec { package, args } => {
            let dir = std::path::Path::new(".");
            
            println!("Ensuring {} is available...", package);
            adv_pm::ensure_package(dir, &package, "latest")?;
            
            let resolved = adv_pm::resolve_package_bin_full(dir, &package)?;
            
            println!("Installing dependencies for {}...", package);
            if let Err(e) = adv_pm::install_dependencies(&resolved.package_dir) {
                eprintln!("Warning: Could not install package dependencies: {}", e);
            }
            
            println!("Executing: {} (v{})", resolved.package_name, resolved.package_version);
            
            if !resolved.bin_path.exists() {
                eprintln!("Binary file not found: {}", resolved.bin_path.display());
                std::process::exit(1);
            }
            
            let exe = std::env::current_exe()?;
            let status = Command::new(exe)
                .arg("run")
                .arg(&resolved.bin_path)
                .args(&args)
                .env("NODE_PATH", resolved.package_dir.join("node_modules"))
                .status()?;
            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
        }
    }
    Ok(())
}
