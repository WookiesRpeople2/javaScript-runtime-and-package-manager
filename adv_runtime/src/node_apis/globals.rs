use deno_core::{extension, op2};
use crate::ext;

ext!(
    runtime,
    ops = [op_globals_nop],
    esm_entry_point = "ext:runtime/globals.js",
    esm_source = r#"
        if (!('global' in globalThis)) {
          // @ts-ignore
          globalThis.global = globalThis;
        }
        if (typeof globalThis.queueMicrotask !== 'function') {
          globalThis.queueMicrotask = (cb) => Promise.resolve().then(cb);
        }
        if (typeof globalThis.performance !== 'object') {
          globalThis.performance = {};
        }
        if (typeof globalThis.performance.now !== 'function') {
          globalThis.performance.now = () => Date.now();
        }
        if (typeof globalThis.TextEncoder !== 'function') {
          class TextEncoder {
            encode(str) {
              const s = unescape(encodeURIComponent(String(str)));
              const arr = new Uint8Array(s.length);
              for (let i = 0; i < s.length; i++) arr[i] = s.charCodeAt(i);
              return arr;
            }
          }
          // @ts-ignore
          globalThis.TextEncoder = TextEncoder;
        }
        if (typeof globalThis.TextDecoder !== 'function') {
          class TextDecoder {
            decode(buf) {
              let s = '';
              const u8 = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
              for (let i = 0; i < u8.length; i++) s += String.fromCharCode(u8[i]);
              try { return decodeURIComponent(escape(s)); } catch { return s; }
            }
          }
          // @ts-ignore
          globalThis.TextDecoder = TextDecoder;
        }
    "#
);

#[op2(fast)]
fn op_globals_nop() {}


