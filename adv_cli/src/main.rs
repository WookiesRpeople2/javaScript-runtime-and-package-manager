use anyhow::Result;
use clap::{Parser, Subcommand};
use std::io::{self, Write};
use std::path::PathBuf;
use adv_pm::helpers::lockfile::{init_project, add_dependency};

#[derive(Parser, Debug)]
#[command(author, version, about = "Adv: Rust JS runtime + PM", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Run { file: PathBuf },
    Repl,
    Init { name: String },
    Add { name: String, version: String },
    Install {
        package: Option<String>,
        #[arg(short, long)]
        version: Option<String>,
    },
    Uninstall {
        name: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Run { file } => {
            let src = std::fs::read_to_string(&file)?;
            let rt = adv_runtime::JsRuntime::new()?;
            rt.with_context(|ctx| {
                adv_std::install_std(ctx)?;
                ctx.with(|ctx| {
                    ctx.eval::<(), _>(src.as_str())?;
                    Ok(())
                })
            })?;
        }
        Commands::Repl => {
            let rt = adv_runtime::JsRuntime::new()?;
            let stdin = io::stdin();
            let mut stdout = io::stdout();
            loop {
                write!(stdout, "adv> ")?;
                stdout.flush()?;
                let mut src = String::new();
                if stdin.read_line(&mut src)? == 0 {
                    break;
                }
                let _ = rt.with_context(|ctx| {
                    adv_std::install_std(ctx)?;
                    ctx.with(|ctx| {
                        let _ = ctx.eval::<(), _>(src.as_str());
                        Ok(())
                    })
                });
            }
        }
        Commands::Init { name } => {
            init_project(std::path::Path::new("."), &name)?;
            println!("Initialized adv project: {}", name);
        }
        Commands::Add { name, version } => {
            add_dependency(std::path::Path::new("."), &name, &version)?;
            println!("Added dependency: {}@{}", name, version);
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
        }
    }

    Ok(())
}