use deno_core::error::AnyError;
use std::rc::Rc;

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
                node_apis::url::runtime::init_ops_and_esm()
            ],
            ..Default::default()
        });

        let mod_id = js_runtime.load_main_es_module(&main_module).await?;
        let result = js_runtime.mod_evaluate(mod_id);
        js_runtime.run_event_loop(Default::default()).await?;
        result.await
    }
}
