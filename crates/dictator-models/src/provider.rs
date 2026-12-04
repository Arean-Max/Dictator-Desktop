use dictator_guard::ssrf::is_local_ai_endpoint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProvider {
    pub id: String,
    pub title: String,
    pub base_url: String,
    pub default_model: String,
    pub is_local: bool,
    pub is_custom: bool,
    #[serde(default)]
    pub public_model_list: bool,
    #[serde(skip)]
    pub chat_model_type: Option<&'static str>,
}

impl ModelProvider {
    pub fn builtin() -> Vec<Self> {
        vec![
            entry("ollama", "Ollama (Local)", "http://127.0.0.1:11434/v1", true),
            entry("lmstudio", "LM Studio (Local)", "http://127.0.0.1:1234/v1", true),
            entry("llamacpp", "llama.cpp Server", "http://127.0.0.1:8080/v1", true),
            entry("hf-local", "Hugging Face (Local GGUF)", "http://127.0.0.1:8080/v1", true),
            entry("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", false),
            ModelProvider {
                id: "aimlapi".into(),
                title: "AI/ML API".into(),
                base_url: "https://api.aimlapi.com/v1".into(),
                default_model: "anthropic/claude-sonnet-5.5".into(),
                is_local: false,
                is_custom: false,
                public_model_list: true,
                chat_model_type: Some("openai/chat-completions"),
            },
            entry("anthropic", "Claude (Anthropic)", "https://api.anthropic.com/v1", false),
            entry("openai", "OpenAI", "https://api.openai.com/v1", false),
            entry("xai", "Grok (xAI)", "https://api.x.ai/v1", false),
            ModelProvider {
                id: "custom".into(),
                title: "Custom Endpoint".into(),
                base_url: String::new(),
                default_model: String::new(),
                is_local: false,
                is_custom: true,
                public_model_list: false,
                chat_model_type: None,
            },
        ]
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::builtin().into_iter().find(|p| p.id == id)
    }

    pub fn normalize_custom_url(raw: &str) -> Option<String> {
        let mut s = raw.trim().trim_end_matches('/').to_string();
        for suffix in ["/chat/completions", "/completions", "/responses", "/models"] {
            if s.to_ascii_lowercase().ends_with(suffix) {
                s.truncate(s.len() - suffix.len());
            }
        }
        let s = s.trim_end_matches('/').to_string();
        is_local_ai_endpoint(&s).then_some(s)
    }

    pub fn filter_chat_models(&self, json: &Value) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        let Some(rows) = json["data"].as_array() else {
            return out;
        };
        for row in rows {
            if let Some(expected_type) = self.chat_model_type {
                if row["type"].as_str() != Some(expected_type) {
                    continue;
                }
            }
            if let Some(id) = row["id"].as_str().filter(|s| !s.is_empty())
                && seen.insert(id.to_string())
            {
                out.push(id.to_string());
            }
        }
        out
    }

    pub fn auth_headers(&self, key: &str) -> Vec<(String, String)> {
        if (self.is_local || self.is_custom) && (key.is_empty() || key == "local") {
            return Vec::new();
        }
        let mut headers = vec![("Authorization".into(), format!("Bearer {key}"))];
        if self.id == "anthropic" {
            headers.push(("x-api-key".into(), key.to_string()));
            headers.push(("anthropic-version".into(), "2023-06-01".into()));
        }
        headers
    }

    pub fn pick_best_model(&self, available: &[String]) -> Option<String> {
        if !self.default_model.is_empty() && available.iter().any(|m| m == &self.default_model) {
            return Some(self.default_model.clone());
        }
        available
            .iter()
            .find(|m| !m.to_ascii_lowercase().contains("embed"))
            .or_else(|| available.first())
            .cloned()
    }
}

fn entry(id: &str, title: &str, base_url: &str, is_local: bool) -> ModelProvider {
    ModelProvider {
        id: id.into(),
        title: title.into(),
        base_url: base_url.into(),
        default_model: String::new(),
        is_local,
        is_custom: false,
        public_model_list: id == "ollama",
        chat_model_type: None,
    }
}
