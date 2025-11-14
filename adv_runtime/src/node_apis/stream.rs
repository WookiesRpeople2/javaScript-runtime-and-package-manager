use deno_core::{extension, op2};
use crate::ext;

ext!(
    runtime,
    ops = [op_stream_nop],
    esm_entry_point = "ext:runtime/stream.js",
    esm_source = r#"
        class Readable {}
        class Writable {}
        class PassThrough {}
        export { Readable, Writable, PassThrough };
        export default { Readable, Writable, PassThrough };
    "#
);

#[op2(fast)]
fn op_stream_nop() {}


