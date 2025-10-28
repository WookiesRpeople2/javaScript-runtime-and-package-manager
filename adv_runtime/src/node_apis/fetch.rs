use std::collections::HashMap;
use deno_core::{op2, error::AnyError, extension};
use reqwest::{Client};
use serde::{Deserialize, Serialize};
use crate::ext;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchOptions {
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub body: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchResponse {
    pub body: String,
    pub status: u16,
    pub ok: bool,
    pub headers: HashMap<String, String>,
}

ext!(
    runtime,
    ops = [op_fetch],
    esm_entry_point = "ext:runtime/fetch.js",
    esm_source = r#"
        const core = Deno.core;
        
        class Response {
            constructor(data) {
                this._body = data.body;
                this.status = data.status;
                this.ok = data.ok;
                this.headers = data.headers;
            }
            
            async text() {
                return this._body;
            }
            
            async json() {
                return JSON.parse(this._body);
            }
        }
        
        globalThis.fetch = async (url, options) => {
            const data = await core.ops.op_fetch(url, options);
            return new Response(data);
        };
    "#
);

#[op2(async)]
#[serde]
pub async fn op_fetch(
    #[string] url: String,
    #[serde] options: Option<FetchOptions>,
) -> Result<FetchResponse, AnyError> {
    let client = Client::new();
    let request = client.request(
        options.as_ref().and_then(|o| o.method.clone()).unwrap_or("GET".to_string()).parse()?,
        &url,
    );
    
    let request = if let Some(opts) = options {
        let mut req = request;
        if let Some(headers) = opts.headers {
            for (k, v) in headers {
                req = req.header(&k, &v);
            }
        }
        if let Some(body) = opts.body {
            req = req.body(body);
        }
        req
    } else {
        request
    };
    
    let response = request.send().await?;
    let status = response.status();
    let ok = status.is_success();
    
    let mut headers_map = HashMap::new();
    for (key, value) in response.headers() {
        if let Ok(val) = value.to_str() {
            headers_map.insert(key.to_string(), val.to_string());
        }
    }
    
    let text = response.text().await?;
    
    Ok(FetchResponse {
        body: text,
        status: status.as_u16(),
        ok,
        headers: headers_map,
    })
}
