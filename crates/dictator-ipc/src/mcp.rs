use serde_json::{json, Value};

pub struct LineFramer {
    buf: Vec<u8>,
    max_line: usize,
}

impl LineFramer {
    pub fn new(max_line: usize) -> Self {
        Self { buf: Vec::new(), max_line }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<Result<Value, String>> {
        self.buf.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line = self.buf.drain(..=pos).collect::<Vec<u8>>();
            if line.len() > self.max_line {
                out.push(Err("line exceeds maximum size".into()));
                continue;
            }
            let text = String::from_utf8_lossy(&line);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            out.push(serde_json::from_str::<Value>(trimmed).map_err(|e| e.to_string()));
        }
        if self.buf.len() > self.max_line {
            self.buf.clear();
            out.push(Err("unterminated line exceeds buffer limit".into()));
        }
        out
    }
}

pub fn handle_mcp_request(req: &Value, status_summary: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "dictator", "version": env!("CARGO_PKG_VERSION") }
        }),
        "tools/list" => json!({
            "tools": [
                { "name": "dictator_doctor", "description": "Inspect local setup and privacy state", "inputSchema": { "type": "object", "properties": {} } },
                { "name": "dictator_status", "description": "Read active model and daemon status", "inputSchema": { "type": "object", "properties": {} } }
            ]
        }),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            match name {
                "dictator_doctor" | "dictator_status" => json!({
                    "content": [{ "type": "text", "text": status_summary.to_string() }]
                }),
                _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "tool not allowed in setup scope" } })),
            }
        }
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "method not found" } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}
