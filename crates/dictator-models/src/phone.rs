use std::collections::BTreeMap;
use std::time::Duration;

use dictator_core::PhoneCallProviderId;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnlineMcpApp {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub command_hint: &'static str,
    pub summary_ru: &'static str,
    pub summary_en: &'static str,
}

pub fn online_mcp_apps() -> &'static [OnlineMcpApp] {
    &[
        OnlineMcpApp {
            id: "speko",
            name: "Speko",
            url: "https://dictator.speko.ai/mcp",
            command_hint: "https://dictator.speko.ai/mcp",
            summary_ru: "Озвучка текста естественными голосами на многих языках, расшифровка аудио, звонки с вашего номера и ИИ-секретарь.",
            summary_en: "Narration in natural voices and many languages, transcription, phone calls from your own number and an AI receptionist.",
        },
        OnlineMcpApp {
            id: "aimlapi",
            name: "AI/ML API",
            url: "https://mcp.aimlapi.com/mcp",
            command_hint: "https://mcp.aimlapi.com/mcp",
            summary_ru: "Веб-поиск, обход сайтов, разбор документов, SEO и модели чата, фото, видео и речи (инструменты оплачиваются с вашего аккаунта AI/ML API).",
            summary_en: "Web search, crawling, document parsing, social and SEO data, plus chat, image, video, and speech models (billed to your AI/ML API account).",
        },
        OnlineMcpApp {
            id: "notion",
            name: "Notion",
            url: "",
            command_hint: "npx -y @notionhq/notion-mcp-server",
            summary_ru: "Страницы и базы данных (MCP)",
            summary_en: "Pages and databases via MCP",
        },
        OnlineMcpApp {
            id: "linear",
            name: "Linear",
            url: "",
            command_hint: "npx -y @linear/mcp-server",
            summary_ru: "Задачи, проекты и циклы (MCP)",
            summary_en: "Issues, projects, and cycles via MCP",
        },
        OnlineMcpApp {
            id: "github",
            name: "GitHub",
            url: "",
            command_hint: "npx -y @modelcontextprotocol/server-github",
            summary_ru: "Репозитории, PR и issues (MCP)",
            summary_en: "Repositories, PRs, and issues via MCP",
        },
        OnlineMcpApp {
            id: "figma",
            name: "Figma",
            url: "http://127.0.0.1:3845/mcp",
            command_hint: "http://127.0.0.1:3845/mcp",
            summary_ru: "Макеты и компоненты Figma (MCP)",
            summary_en: "Figma design frames and components via MCP",
        },
        OnlineMcpApp {
            id: "discord",
            name: "Discord",
            url: "",
            command_hint: "npx -y mcp-discord",
            summary_ru: "Каналы и сообщения сервера",
            summary_en: "Channels and server messages",
        },
        OnlineMcpApp {
            id: "vercel",
            name: "Vercel",
            url: "",
            command_hint: "npx -y @vercel/mcp",
            summary_ru: "Деплои и проекты хостинга",
            summary_en: "Deployments and hosting logs",
        },
        OnlineMcpApp {
            id: "supabase",
            name: "Supabase",
            url: "",
            command_hint: "npx -y @supabase/mcp-server-supabase",
            summary_ru: "База данных, SQL и миграции",
            summary_en: "Postgres, SQL, and migrations",
        },
        OnlineMcpApp {
            id: "gmail",
            name: "Gmail",
            url: "",
            command_hint: "npx -y @gongrzhe/server-gmail-autoauth-mcp",
            summary_ru: "Почта и черновики писем",
            summary_en: "Inbox search and email drafts",
        },
        OnlineMcpApp {
            id: "cloudflare",
            name: "Cloudflare",
            url: "https://mcp.cloudflare.com/mcp",
            command_hint: "npx -y @cloudflare/mcp-server-cloudflare",
            summary_ru: "Workers, DNS и настройки аккаунта",
            summary_en: "Workers, DNS, and account settings",
        },
        OnlineMcpApp {
            id: "todoist",
            name: "Todoist",
            url: "",
            command_hint: "npx -y @abhiz123/todoist-mcp-server",
            summary_ru: "Списки задач и напоминания",
            summary_en: "Tasks, projects, and reminders",
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneCallRequest {
    pub to: String,
    pub task: String,
    pub first_sentence: String,
    pub language: Option<String>,
    pub voice: Option<String>,
    pub max_minutes: u32,
    pub from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneCallLine {
    pub speaker: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhoneCallState {
    pub id: String,
    pub status: String,
    pub completed: bool,
    pub minutes: Option<f64>,
    pub lines: Vec<PhoneCallLine>,
    pub transcript: String,
    pub summary: Option<String>,
    pub price: Option<f64>,
    pub answered_by: Option<String>,
    pub error: Option<String>,
}

impl PhoneCallState {
    pub fn is_final(&self) -> bool {
        self.completed
            || matches!(
                self.status.to_ascii_lowercase().as_str(),
                "completed"
                    | "failed"
                    | "busy"
                    | "no-answer"
                    | "canceled"
                    | "cancelled"
                    | "ended"
                    | "error"
            )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhoneCallsLedger {
    pub call_providers: BTreeMap<String, PhoneCallProviderId>,
    pub active_provider: Option<PhoneCallProviderId>,
}

impl PhoneCallsLedger {
    pub fn record_placed(&mut self, call_id: &str, provider: PhoneCallProviderId) {
        self.call_providers.insert(call_id.to_string(), provider);
    }

    pub fn placed_with(
        &self,
        call_id: &str,
        fallback: PhoneCallProviderId,
    ) -> PhoneCallProviderId {
        self.call_providers.get(call_id).copied().unwrap_or(fallback)
    }
}

pub struct SpekoProvider;

impl SpekoProvider {
    pub const DEFAULT_BASE: &'static str = "https://api.speko.dev/v1";
    pub const REPORT_WAIT_SECS: f64 = 45.0;

    pub fn normalize_language(raw: Option<&str>) -> String {
        let trimmed = raw.unwrap_or("").trim();
        if trimmed.is_empty() {
            return "en".into();
        }
        let parts: Vec<&str> = trimmed.split(['-', '_']).collect();
        if let Some(first) = parts.first()
            && first.len() == 2
            && first.chars().all(|c| c.is_ascii_alphabetic())
        {
            if parts.len() >= 2
                && parts[1].len() == 2
                && parts[1].chars().all(|c| c.is_ascii_alphabetic())
            {
                return format!(
                    "{}-{}",
                    first.to_ascii_lowercase(),
                    parts[1].to_ascii_uppercase()
                );
            }
            return first.to_ascii_lowercase();
        }
        trimmed.to_string()
    }

    pub fn build_start_body(req: &PhoneCallRequest) -> Value {
        let max_seconds = req.max_minutes.max(1).saturating_mul(60).saturating_add(60);
        let mut map = serde_json::Map::new();
        map.insert("to".into(), json!(req.to));
        map.insert("systemPrompt".into(), json!(req.task));
        map.insert("firstMessage".into(), json!(req.first_sentence));
        map.insert(
            "intent".into(),
            json!({ "language": Self::normalize_language(req.language.as_deref()) }),
        );
        map.insert("maxDurationSeconds".into(), json!(max_seconds));
        map.insert("metadata".into(), json!({ "source": "dictator" }));
        if let Some(voice) = req.voice.as_deref().filter(|s| !s.is_empty()) {
            map.insert("voice".into(), json!(voice));
        }
        if let Some(from) = req.from.as_deref().filter(|s| !s.is_empty()) {
            map.insert("from".into(), json!(from));
        }
        Value::Object(map)
    }

    pub fn error_text(object: &Value) -> String {
        let mut text = object["error"]
            .as_str()
            .or_else(|| object["error"]["message"].as_str())
            .or_else(|| object["message"].as_str())
            .unwrap_or("")
            .to_string();
        if text.is_empty() {
            text = "unknown error".into();
        }
        if let Some(code) = object["code"]
            .as_str()
            .or_else(|| object["error"]["code"].as_str())
            .filter(|s| !s.is_empty())
        {
            text.push_str(&format!(" ({code})"));
        }
        if let Some(link) = object["topUpUrl"].as_str().filter(|s| !s.is_empty()) {
            text.push(' ');
            text.push_str(link);
        }
        text
    }

    pub fn parse_status(raw: &str, reason: Option<&str>, report: Option<&Value>) -> String {
        match raw {
            "created" => "queued".into(),
            "connecting" => "ringing".into(),
            "active" => "in-progress".into(),
            "ended" | "failed" => {
                let code = report.and_then(|r| r["sip_code"].as_i64());
                if reason == Some("sip_busy") || matches!(code, Some(486) | Some(600)) {
                    return "busy".into();
                }
                if raw == "failed" {
                    return "failed".into();
                }
                let contact = report.and_then(|r| r["contact"].as_str()).unwrap_or("");
                if reason == Some("sip_no_answer")
                    || matches!(contact, "no_answer" | "not_connected" | "no_response")
                {
                    "no-answer".into()
                } else {
                    "completed".into()
                }
            }
            other => other.into(),
        }
    }

    pub fn settled(object: &Value, elapsed_since_end_secs: Option<f64>) -> bool {
        if object["report"].is_object() {
            return true;
        }
        if object["ended_at"].as_str().is_none() {
            return true;
        }
        match elapsed_since_end_secs {
            Some(secs) => secs >= Self::REPORT_WAIT_SECS,
            None => true,
        }
    }

    pub fn parse_state(
        object: &Value,
        call_id: &str,
        elapsed_since_end_secs: Option<f64>,
    ) -> PhoneCallState {
        let report = object.get("report").filter(|v| v.is_object());
        let entries = object["transcript"]["entries"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut lines = Vec::new();
        for entry in entries {
            let text = entry["text"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                continue;
            }
            let speaker = match entry["source"].as_str() {
                Some("agent") => "AI",
                Some("user") => "Caller",
                _ => continue,
            };
            lines.push(PhoneCallLine {
                speaker: speaker.into(),
                text: text.into(),
            });
        }
        let transcript = lines
            .iter()
            .map(|l| format!("{}: {}", l.speaker, l.text))
            .collect::<Vec<_>>()
            .join("\n");
        let raw = object["status"].as_str().unwrap_or("unknown");
        let reason = object["end_reason"].as_str().filter(|s| !s.is_empty());
        let settled = Self::settled(object, elapsed_since_end_secs);
        let outcome = Self::parse_status(raw, reason, report);
        let status = if outcome == "completed" && !settled {
            "in-progress".into()
        } else {
            outcome
        };
        let cost_micro = report.and_then(|r| {
            r["cost_micro_usd"]
                .as_f64()
                .or_else(|| r["cost_micro_usd"].as_str().and_then(|s| s.parse::<f64>().ok()))
        });
        let answered_by = report.and_then(|r| {
            let vm = r.get("voicemail")?;
            if vm["detected"].as_bool() == Some(true) {
                Some("voicemail".to_string())
            } else {
                vm["amd_verdict"].as_str().map(str::to_string)
            }
        });
        let summary = report
            .and_then(|r| r["summary"].as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        PhoneCallState {
            id: object["id"].as_str().unwrap_or(call_id).to_string(),
            completed: raw == "failed" || (raw == "ended" && settled),
            minutes: object["duration_seconds"].as_f64().map(|s| s / 60.0),
            lines,
            transcript,
            summary,
            price: cost_micro.map(|v| v / 1_000_000.0),
            answered_by,
            error: if status == "failed" {
                reason.map(str::to_string)
            } else {
                None
            },
            status,
        }
    }
}

pub struct BlandProvider;

impl BlandProvider {
    pub const DEFAULT_BASE: &'static str = "https://api.bland.ai/v1";

    pub fn build_start_body(req: &PhoneCallRequest) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("phone_number".into(), json!(req.to));
        map.insert("task".into(), json!(req.task));
        map.insert("first_sentence".into(), json!(req.first_sentence));
        map.insert("max_duration".into(), json!(req.max_minutes.max(1)));
        map.insert("wait_for_greeting".into(), json!(true));
        map.insert("record".into(), json!(false));
        if let Some(language) = req.language.as_deref().filter(|s| !s.is_empty()) {
            map.insert("language".into(), json!(language));
        }
        if let Some(voice) = req.voice.as_deref().filter(|s| !s.is_empty()) {
            map.insert("voice".into(), json!(voice));
        }
        if let Some(from) = req.from.as_deref().filter(|s| !s.is_empty()) {
            map.insert("from".into(), json!(from));
        }
        Value::Object(map)
    }

    pub fn parse_state(object: &Value, call_id: &str) -> PhoneCallState {
        let entries = object["transcripts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut lines = Vec::new();
        for entry in entries {
            let text = entry["text"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                continue;
            }
            let speaker = match entry["user"].as_str() {
                Some("assistant") => "AI",
                _ => "Caller",
            };
            lines.push(PhoneCallLine {
                speaker: speaker.into(),
                text: text.into(),
            });
        }
        let transcript = if lines.is_empty() {
            object["concatenated_transcript"]
                .as_str()
                .unwrap_or("")
                .to_string()
        } else {
            lines
                .iter()
                .map(|l| format!("{}: {}", l.speaker, l.text))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let status = object["status"].as_str().unwrap_or("unknown").to_string();
        let completed = object["completed"].as_bool().unwrap_or(false);
        PhoneCallState {
            id: object["call_id"].as_str().unwrap_or(call_id).to_string(),
            status,
            completed,
            minutes: object["call_length"].as_f64(),
            lines,
            transcript,
            summary: object["summary"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            price: object["price"].as_f64(),
            answered_by: object["answered_by"].as_str().map(str::to_string),
            error: object["error_message"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
        }
    }
}

fn phone_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())
}

pub async fn validate_phone_key(
    provider: PhoneCallProviderId,
    key: &str,
) -> Result<String, String> {
    let base = match provider {
        PhoneCallProviderId::Bland => BlandProvider::DEFAULT_BASE,
        PhoneCallProviderId::Speko => SpekoProvider::DEFAULT_BASE,
    };
    validate_phone_key_with_base(provider, base, key).await
}

pub async fn validate_phone_key_with_base(
    provider: PhoneCallProviderId,
    base_url: &str,
    key: &str,
) -> Result<String, String> {
    let client = phone_http_client()?;
    let base = base_url.trim_end_matches('/');
    match provider {
        PhoneCallProviderId::Bland => {
            let resp = client
                .get(format!("{base}/me"))
                .header("authorization", key)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            let json: Value = resp.json().await.unwrap_or(json!({}));
            if !status.is_success() {
                return Err(format!("Bland HTTP {}: {}", status.as_u16(), SpekoProvider::error_text(&json)));
            }
            if let Some(bal) = json["billing"]["current_balance"].as_f64() {
                Ok(format!("Bland AI · ${bal:.2}"))
            } else {
                Ok("Bland AI active".into())
            }
        }
        PhoneCallProviderId::Speko => {
            let resp = client
                .get(format!("{base}/credits/balance"))
                .bearer_auth(key)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            let json: Value = resp.json().await.unwrap_or(json!({}));
            if status.as_u16() == 401 {
                return Err("Speko API key rejected".into());
            }
            if !status.is_success() {
                return Err(format!("Speko HTTP {}: {}", status.as_u16(), SpekoProvider::error_text(&json)));
            }
            if let Some(bal) = json["balanceUsd"].as_f64() {
                Ok(format!("Speko · ${bal:.2}"))
            } else {
                Ok("Speko active".into())
            }
        }
    }
}

pub async fn start_phone_call_with_base(
    provider: PhoneCallProviderId,
    base_url: &str,
    key: &str,
    req: &PhoneCallRequest,
    idempotency_key: &str,
) -> Result<String, String> {
    let client = phone_http_client()?;
    let base = base_url.trim_end_matches('/');
    match provider {
        PhoneCallProviderId::Bland => {
            let body = BlandProvider::build_start_body(req);
            let resp = client
                .post(format!("{base}/calls"))
                .header("authorization", key)
                .json(&body)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            let json: Value = resp.json().await.unwrap_or(json!({}));
            if !status.is_success() {
                return Err(format!("Bland HTTP {}: {}", status.as_u16(), SpekoProvider::error_text(&json)));
            }
            json["call_id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .ok_or_else(|| "Bland did not return call_id".into())
        }
        PhoneCallProviderId::Speko => {
            let body = SpekoProvider::build_start_body(req);
            let url = format!("{base}/sessions/phone");
            let mut attempt = client
                .post(&url)
                .bearer_auth(key)
                .header("Idempotency-Key", idempotency_key)
                .json(&body)
                .send()
                .await;
            if attempt.is_err() {
                attempt = client
                    .post(&url)
                    .bearer_auth(key)
                    .header("Idempotency-Key", idempotency_key)
                    .json(&body)
                    .send()
                    .await;
            }
            let resp = attempt.map_err(|e| e.to_string())?;
            let status = resp.status();
            let json: Value = resp.json().await.unwrap_or(json!({}));
            if status.as_u16() == 401 {
                return Err("Speko API key rejected".into());
            }
            if !status.is_success() {
                return Err(format!("Speko HTTP {}: {}", status.as_u16(), SpekoProvider::error_text(&json)));
            }
            json["sessionId"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("Speko did not return sessionId: {}", SpekoProvider::error_text(&json)))
        }
    }
}

pub async fn get_phone_call_state_with_base(
    provider: PhoneCallProviderId,
    base_url: &str,
    key: &str,
    call_id: &str,
) -> Result<PhoneCallState, String> {
    let client = phone_http_client()?;
    let base = base_url.trim_end_matches('/');
    let encoded: String = call_id
        .bytes()
        .flat_map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                vec![b as char]
            } else {
                format!("%{b:02X}").chars().collect()
            }
        })
        .collect();
    let req = match provider {
        PhoneCallProviderId::Bland => client
            .get(format!("{base}/calls/{encoded}"))
            .header("authorization", key),
        PhoneCallProviderId::Speko => client
            .get(format!("{base}/calls/{encoded}"))
            .bearer_auth(key),
    };
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let json: Value = resp.json().await.unwrap_or(json!({}));
    if status.as_u16() == 401 {
        return Err(format!("{} API key rejected", provider.title()));
    }
    if !status.is_success() {
        return Err(format!("{} HTTP {}: {}", provider.title(), status.as_u16(), SpekoProvider::error_text(&json)));
    }
    Ok(match provider {
        PhoneCallProviderId::Bland => BlandProvider::parse_state(&json, call_id),
        PhoneCallProviderId::Speko => SpekoProvider::parse_state(&json, call_id, None),
    })
}

pub async fn stop_phone_call_with_base(
    provider: PhoneCallProviderId,
    base_url: &str,
    key: &str,
    call_id: &str,
) -> Result<(), String> {
    let client = phone_http_client()?;
    let base = base_url.trim_end_matches('/');
    let encoded: String = call_id
        .bytes()
        .flat_map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                vec![b as char]
            } else {
                format!("%{b:02X}").chars().collect()
            }
        })
        .collect();
    let req = match provider {
        PhoneCallProviderId::Bland => client
            .post(format!("{base}/calls/{encoded}/stop"))
            .header("authorization", key),
        PhoneCallProviderId::Speko => client
            .post(format!("{base}/calls/{encoded}/end"))
            .bearer_auth(key),
    };
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if status.is_success() {
        Ok(())
    } else {
        let json: Value = resp.json().await.unwrap_or(json!({}));
        Err(format!("{} HTTP {}: {}", provider.title(), status.as_u16(), SpekoProvider::error_text(&json)))
    }
}
