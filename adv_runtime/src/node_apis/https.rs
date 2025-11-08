use deno_core::extension;
use deno_core::op2;
use deno_core::error::AnyError;
use deno_core::serde_json;
use crate::ext;

ext!(
    runtime_https,
    ops = [op_https_request],
    esm_entry_point = "https.js",
    esm_source = r#"
        const core = Deno.core;

        class IncomingMessage {
            constructor(data) {
                this.statusCode = data.status;
                this.headers = data.headers;
                this._body = data.body;
            }

            setEncoding(encoding) {
                this._encoding = encoding;
            }

            on(event, callback) {
                if (event === 'data') {
                    callback(this._body);
                } else if (event === 'end') {
                    callback();
                }
                return this;
            }
        }

        function request(urlOrOptions, callback) {
            const options = typeof urlOrOptions === 'string' 
                ? { url: urlOrOptions }
                : urlOrOptions;

            const promise = core.ops.op_https_request(options);
            
            if (callback) {
                promise.then(data => {
                    const res = new IncomingMessage(data);
                    callback(res);
                }).catch(err => {
                    if (callback.length > 1) {
                        callback(null, err);
                    }
                });
            }

            return {
                on: (event, cb) => {
                    if (event === 'error') {
                        promise.catch(cb);
                    }
                    return this;
                },
                end: () => {}
            };
        }

        function get(urlOrOptions, callback) {
            const options = typeof urlOrOptions === 'string'
                ? { url: urlOrOptions, method: 'GET' }
                : { ...urlOrOptions, method: 'GET' };
            return request(options, callback);
        }

        export const https = { request, get };
        globalThis.https = { request, get };
    "#
);

#[op2(async)]
#[serde]
pub async fn op_https_request(
    #[serde] options: serde_json::Value,
) -> Result<serde_json::Value, AnyError> {
    let url = options.get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("URL is required"))?;
    
    let method = options.get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("GET");

    let client = reqwest::Client::new();
    let mut request = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        "PUT" => client.put(url),
        "DELETE" => client.delete(url),
        _ => client.get(url),
    };

    if let Some(headers) = options.get("headers").and_then(|h| h.as_object()) {
        for (key, value) in headers {
            if let Some(val_str) = value.as_str() {
                request = request.header(key, val_str);
            }
        }
    }

    let response = request.send().await?;
    let status = response.status().as_u16();
    let headers: std::collections::HashMap<String, String> = response.headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let body = response.text().await?;

    Ok(serde_json::json!({
        "status": status,
        "headers": headers,
        "body": body
    }))
}
