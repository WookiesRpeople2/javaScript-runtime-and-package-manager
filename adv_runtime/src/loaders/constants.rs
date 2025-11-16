pub const EXTENSIONS: &[&str] = &[".js", ".mjs", "cjs", ".ts", ".tsx", ".jsx", ".json"];


pub const BUILTIN_MAP: &[(&str, &str)] = &[
    ("https", "ext:runtime/https.js"),
    ("http", "ext:runtime/http.js"),
    ("dns", "ext:runtime/dns.js"),
    ("child_process", "ext:runtime/child_process.js"),
    ("url", "ext:runtime/url.js"),
    ("fs", "ext:runtime/filesystem.js"),
    ("path", "ext:runtime/path.js"),
    ("os", "ext:runtime/os.js"),
    ("stream", "ext:runtime/stream.js"),
    ("util", "ext:runtime/util.js"),
];


