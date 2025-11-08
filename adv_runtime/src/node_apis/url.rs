use deno_core::error::AnyError;
use deno_core::extension;
use deno_core::op2;
use deno_core::serde_json;
use crate::ext;

ext!(
    runtime_url,
    ops = [op_url_parse, op_url_format],
    esm_entry_point = "ext:runtime/url.js",
    esm_source = r#"
        const core = Deno.core;

        function parse(urlString, parseQueryString) {
            return core.ops.op_url_parse(urlString, parseQueryString || false);
        }

        function format(urlObject) {
            return core.ops.op_url_format(urlObject);
        }

        export const url = { parse, format, URL: globalThis.URL };
        globalThis.url = { parse, format, URL: globalThis.URL };
    "#
);

#[op2]
#[serde]
pub fn op_url_parse(
    #[string] url_string: String,
    _parse_query: bool,
) -> Result<serde_json::Value, AnyError> {
    let parsed = url::Url::parse(&url_string)?;
    
    Ok(serde_json::json!({
        "protocol": format!("{}:", parsed.scheme()),
        "host": parsed.host_str().unwrap_or(""),
        "hostname": parsed.host_str().unwrap_or(""),
        "port": parsed.port().map(|p| p.to_string()).unwrap_or_default(),
        "pathname": parsed.path(),
        "search": parsed.query().map(|q| format!("?{}", q)).unwrap_or_default(),
        "hash": parsed.fragment().map(|f| format!("#{}", f)).unwrap_or_default(),
        "href": url_string
    }))
}

#[op2]
#[string]
pub fn op_url_format(#[serde] url_obj: serde_json::Value) -> String {
    let protocol = url_obj.get("protocol")
        .and_then(|v| v.as_str())
        .unwrap_or("http:");
    let host = url_obj.get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let pathname = url_obj.get("pathname")
        .and_then(|v| v.as_str())
        .unwrap_or("/");
    let search = url_obj.get("search")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let hash = url_obj.get("hash")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    
    format!("{}//{}{}{}{}", protocol, host, pathname, search, hash)
}
