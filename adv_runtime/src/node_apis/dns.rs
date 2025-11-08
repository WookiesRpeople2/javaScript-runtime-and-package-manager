use deno_core::extension;
use deno_core::op2;
use deno_core::error::AnyError;
use deno_core::serde_json;
use crate::ext;

ext!(
    runtime_dns,
    ops = [op_dns_lookup, op_dns_resolve],
    esm_entry_point = "dns.js",
    esm_source = r#"
        const core = Deno.core;

        function lookup(hostname, options, callback) {
            if (typeof options === 'function') {
                callback = options;
                options = {};
            }

            core.ops.op_dns_lookup(hostname, options || {})
                .then(result => callback(null, result.address, result.family))
                .catch(err => callback(err));
        }

        function resolve(hostname, rrtype, callback) {
            if (typeof rrtype === 'function') {
                callback = rrtype;
                rrtype = 'A';
            }

            core.ops.op_dns_resolve(hostname, rrtype || 'A')
                .then(addresses => callback(null, addresses))
                .catch(err => callback(err));
        }

        function resolve4(hostname, callback) {
            return resolve(hostname, 'A', callback);
        }

        function resolve6(hostname, callback) {
            return resolve(hostname, 'AAAA', callback);
        }

        export const dns = { lookup, resolve, resolve4, resolve6 };
        globalThis.dns = { lookup, resolve, resolve4, resolve6 };
    "#
);

#[op2(async)]
#[serde]
pub async fn op_dns_lookup(
    #[string] hostname: String,
    #[serde] _options: serde_json::Value,
) -> Result<serde_json::Value, AnyError> {
    use tokio::net::lookup_host;
    
    let addr = lookup_host(format!("{}:0", hostname))
        .await?
        .next()
        .ok_or_else(|| anyhow::anyhow!("Could not resolve hostname"))?;

    let family = if addr.is_ipv4() { 4 } else { 6 };
    
    Ok(serde_json::json!({
        "address": addr.ip().to_string(),
        "family": family
    }))
}

#[op2(async)]
#[serde]
pub async fn op_dns_resolve(
    #[string] hostname: String,
    #[string] _rrtype: String,
) -> Result<Vec<String>, AnyError> {
    use tokio::net::lookup_host;
    
    let addrs: Vec<String> = lookup_host(format!("{}:0", hostname))
        .await?
        .map(|addr| addr.ip().to_string())
        .collect();

    Ok(addrs)
}
