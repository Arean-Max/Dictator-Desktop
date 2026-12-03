use dictator_guard::ssrf::is_local_ai_endpoint;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProvider {
    pub id: String,
    pub title: String,
    pub base_url: String,
    pub default_model: String,
    pub is_local: bool,
    pub is_custom: bool,
}

impl ModelProvider {
    pub fn builtin() -> Vec<Self> {
        vec![
            entry("ollama", "Ollama (Local)", "http://127.0.0.1:11434/v1", true),
            entry("lmstudio", "LM Studio (Local)", "http://127.0.0.1:1234/v1", true),
            entry("llamacpp", "llama.cpp Server", "http://127.0.0.1:8080/v1", true),
            entry("hf-local", "Hugging Face (Local GGUF)", "http://127.0.0.1:8080/v1", true),
            entry("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", false),
            entry("anthropic", "Claude (Anthropic)", "https://api.anthropic.com/v1", false),
            entry("openai", "OpenAI", "https://api.openai.com/v1", false),
            entry("xai", "Grok (xAI)", "https://api.x.ai/v1", false),
        ]
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::builtin().into_iter().find(|p| p.id == id)
    }

    pub fn normalize_custom_url(raw: &str) -> Option<String> {
        let mut s = raw.trim().to_string();
        for suffix in ["/chat/completions", "/completions", "/models"] {
            if s.to_ascii_lowercase().ends_with(suffix) {
                s.truncate(s.len() - suffix.len());
            }
        }
        while s.ends_with('/') {
            s.pop();
        }
        is_local_ai_endpoint(&s).then_some(s)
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
    }
}
