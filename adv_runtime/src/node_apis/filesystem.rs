use deno_core::extension;
use deno_core::op2;
use deno_core::error::AnyError;
use crate::ext;

ext!(
    runtime,
    ops = [op_read_file, op_write_file, op_remove_file],
    esm_entry_point = "ext:runtime/filesystem.js",
    esm_source = r#"
        const core = Deno.core;

        const fs = {
          readFile: (path) => core.ops.op_read_file(path),
          writeFile: (path, contents) => core.ops.op_write_file(path, contents),
          removeFile: (path) => core.ops.op_remove_file(path)
        };
        export default fs
    "#
);

#[op2(async)]
#[string]
pub async fn op_read_file(#[string] path: String) -> Result<String, AnyError> {
  let contents = tokio::fs::read_to_string(path).await?;
  Ok(contents)
}
 
#[op2(async)]
pub async fn op_write_file(#[string] path: String, #[string] contents: String) -> Result<(), AnyError> {
  tokio::fs::write(path, contents).await?;
  Ok(())
}
 
#[op2(fast)]
pub fn op_remove_file(#[string] path: String) -> Result<(), AnyError> {
  std::fs::remove_file(path)?;
  Ok(())
}
