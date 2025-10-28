use deno_core::extension;
use deno_core::op2;
use crate::ext;

ext!(
    runtime,
    ops = [op_console_log, op_console_error],
    esm_entry_point = "ext:runtime/console.js",
    esm_source = r#"
        const core = Deno.core;
        
        function argsToMessage(...args) {
          return args.map((arg) => JSON.stringify(arg)).join(' ');
        }
        
        globalThis.console = {
          log: (...args) => core.ops.op_console_log(argsToMessage(...args)),
          error: (...args) => core.ops.op_console_error(argsToMessage(...args)),
        };
    "#
);

#[op2(fast)]
fn op_console_log(#[string] message: String) {
    let message = message.replace('"', "");
    println!("{}", message);
}

#[op2(fast)]
fn op_console_error(#[string] message: String) {
    let message = message.replace('"', "");
    eprintln!("{}", message);
}
