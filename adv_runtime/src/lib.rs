use anyhow::Result;
use deno_core::error::AnyError;
use std::{process::Command, rc::Rc};
use adv_pm::helpers::lockfile::read_manifest;

mod node_apis;
mod loaders;

pub struct JsRuntime;

impl JsRuntime {
    pub async fn run(file_path: &str) -> Result<(), AnyError> {
        let main_module = deno_core::resolve_url_or_path(file_path, &std::env::current_dir()?)?;

        let mut js_runtime = deno_core::JsRuntime::new(deno_core::RuntimeOptions {
            module_loader: Some(Rc::new(loaders::ts::TsLoader)),
            extensions: vec![
                node_apis::console::runtime::init_ops_and_esm(),
                node_apis::filesystem::runtime::init_ops_and_esm(),
                node_apis::fetch::runtime::init_ops_and_esm(),
                node_apis::process::runtime::init_ops_and_esm(),
                node_apis::https::runtime::init_ops_and_esm(),
                node_apis::dns::runtime::init_ops_and_esm(),
                node_apis::os::runtime::init_ops_and_esm(),
                node_apis::path::runtime::init_ops_and_esm(),
                node_apis::url::runtime::init_ops_and_esm(),
                node_apis::stream::runtime::init_ops_and_esm(),
                node_apis::util::runtime::init_ops_and_esm(),
                node_apis::globals::runtime::init_ops_and_esm()
            ],
            ..Default::default()
        });

        let mod_id = js_runtime.load_main_es_module(&main_module).await?;
        let result = js_runtime.mod_evaluate(mod_id);
        js_runtime.run_event_loop(Default::default()).await?;
        result.await
    }

    pub fn run_script_from_package_json(script_name: &str, args: &[String]) -> Result<()> {
        let dir = std::path::Path::new(".");
        let manifest = read_manifest(dir)?;
        
        let script = manifest
            .scripts
            .as_ref()
            .and_then(|scripts| scripts.get(script_name))
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Script '{}' not found in package.json", script_name))?;
        
        println!("Running script: {}", script_name);
        println!("> {}", script);
        
        let script_parts: Vec<&str> = script.split_whitespace().collect();
        if script_parts.is_empty() {
            anyhow::bail!("Empty script command");
        }
        
        let command = script_parts[0];
        let script_args: Vec<&str> = script_parts[1..].to_vec();
        
        let mut all_args = script_args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        all_args.extend_from_slice(args);
        
        let status = if command == "node" {
            let exe = std::env::current_exe()?;
            if script_args.is_empty() {
                anyhow::bail!("'node' script has no entry file");
            }
            let mut cmd = Command::new(exe);
            cmd.arg("run")
                .arg(script_args[0]);
            for a in &script_args[1..] {
                cmd.arg(a);
            }
            for a in &all_args[script_args.len()..] {
                cmd.arg(a);
            }
            cmd.status()?
        } else {
            let bin_path = dir.join("node_modules").join(".bin").join(command);
            
            if bin_path.exists() {
                let exe = std::env::current_exe()?;
                Command::new(exe)
                    .arg("run")
                    .arg(&bin_path)
                    .args(&all_args)
                    .status()?
            } else {
                Command::new(command)
                    .args(&all_args)
                    .status()?
            }
        };
        
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
        
        Ok(())
    }

    pub fn run_file(file_path: &str) -> Result<()> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        if let Err(error) = runtime.block_on(Self::run(file_path)) {
            eprintln!("error: {}", error);
            std::process::exit(1);
        }
        Ok(())
    }

}
