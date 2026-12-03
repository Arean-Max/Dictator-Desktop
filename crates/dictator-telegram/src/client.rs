use std::time::Duration;

use dictator_core::CoreError;
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::rules::BotMessageMeta;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotCallback {
    pub id: String,
    pub sender_id: i64,
    pub chat_id: i64,
    pub message_id: i64,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotUpdate {
    Message(BotMessageMeta),
    Callback(BotCallback),
}

#[derive(Deserialize)]
struct ApiResponse<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Deserialize)]
pub struct BotIdentity {
    pub id: i64,
    pub username: Option<String>,
    pub first_name: String,
}

pub struct TelegramBotClient {
    http: reqwest::Client,
    token: Zeroizing<String>,
}

impl TelegramBotClient {
    pub fn new(token: impl Into<String>) -> Result<Self, CoreError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(Self { http, token: Zeroizing::new(token.into()) })
    }

    fn endpoint(&self, method: &str) -> String {
        format!("https://api.telegram.org/bot{}/{method}", self.token.as_str())
    }

    pub async fn get_me(&self) -> Result<BotIdentity, CoreError> {
        let resp: ApiResponse<BotIdentity> = self
            .http
            .get(self.endpoint("getMe"))
            .send()
            .await
            .map_err(|_| CoreError::Io("telegram getMe request failed".into()))?
            .json()
            .await
            .map_err(|_| CoreError::Io("invalid telegram getMe response".into()))?;
        if !resp.ok {
            return Err(CoreError::Permission(resp.description.unwrap_or_else(|| "invalid bot token".into())));
        }
        resp.result.ok_or_else(|| CoreError::Io("missing bot identity".into()))
    }

    pub async fn get_updates(&self, offset: i64, timeout_secs: u64) -> Result<(i64, Vec<BotUpdate>), CoreError> {
        let raw: ApiResponse<Vec<serde_json::Value>> = self
            .http
            .get(self.endpoint("getUpdates"))
            .query(&[
                ("offset", offset.to_string()),
                ("timeout", timeout_secs.min(50).to_string()),
            ])
            .send()
            .await
            .map_err(|_| CoreError::Io("telegram getUpdates failed".into()))?
            .json()
            .await
            .map_err(|_| CoreError::Io("invalid telegram updates payload".into()))?;
        if !raw.ok {
            return Err(CoreError::Permission(raw.description.unwrap_or_else(|| "telegram polling rejected".into())));
        }
        let items = raw.result.unwrap_or_default();
        let mut next_offset = offset;
        let mut updates = Vec::new();
        for item in items {
            let uid = item["update_id"].as_i64().unwrap_or(0);
            if uid >= next_offset {
                next_offset = uid + 1;
            }
            if let Some(parsed) = parse_update(uid, &item) {
                updates.push(parsed);
            }
        }
        Ok((next_offset, updates))
    }

    pub async fn send_message(&self, chat_id: i64, text: &str) -> Result<i64, CoreError> {
        self.send_message_in_thread(chat_id, None, text).await
    }

    pub async fn send_message_in_thread(
        &self,
        chat_id: i64,
        thread_id: Option<i64>,
        text: &str,
    ) -> Result<i64, CoreError> {
        let mut payload = serde_json::json!({ "chat_id": chat_id, "text": text });
        if let Some(tid) = thread_id.filter(|&t| t != 0) {
            payload["message_thread_id"] = serde_json::json!(tid);
        }
        self.post_message_call("sendMessage", payload).await
    }

    pub async fn edit_message(&self, chat_id: i64, message_id: i64, text: &str) -> Result<i64, CoreError> {
        let payload = serde_json::json!({ "chat_id": chat_id, "message_id": message_id, "text": text });
        self.post_message_call("editMessageText", payload).await
    }

    pub async fn send_confirmation(&self, chat_id: i64, title: &str, token: &str) -> Result<i64, CoreError> {
        self.send_confirmation_with_options(chat_id, None, title, token, None, None).await
    }

    pub async fn send_confirmation_with_options(
        &self,
        chat_id: i64,
        thread_id: Option<i64>,
        title: &str,
        token: &str,
        always_label: Option<&str>,
        deny_label: Option<&str>,
    ) -> Result<i64, CoreError> {
        let mut rows = vec![vec![
            serde_json::json!({ "text": "Allow", "callback_data": format!("y:{token}") }),
            serde_json::json!({ "text": deny_label.unwrap_or("Deny"), "callback_data": format!("n:{token}") }),
        ]];
        if let Some(always) = always_label.filter(|s| !s.trim().is_empty()) {
            rows.push(vec![serde_json::json!({
                "text": always,
                "callback_data": format!("a:{token}")
            })]);
        }
        let mut payload = serde_json::json!({
            "chat_id": chat_id,
            "text": title,
            "reply_markup": { "inline_keyboard": rows }
        });
        if let Some(tid) = thread_id.filter(|&t| t != 0) {
            payload["message_thread_id"] = serde_json::json!(tid);
        }
        self.post_message_call("sendMessage", payload).await
    }

    pub async fn answer_callback(&self, callback_id: &str, text: &str) -> Result<(), CoreError> {
        let payload = serde_json::json!({ "callback_query_id": callback_id, "text": text });
        let _ = self.http.post(self.endpoint("answerCallbackQuery")).json(&payload).send().await;
        Ok(())
    }

    pub async fn send_chat_action(&self, chat_id: i64, action: &str) -> Result<(), CoreError> {
        let payload = serde_json::json!({ "chat_id": chat_id, "action": action });
        let _ = self.http.post(self.endpoint("sendChatAction")).json(&payload).send().await;
        Ok(())
    }

    pub async fn send_document(
        &self,
        chat_id: i64,
        filename: &str,
        bytes: Vec<u8>,
        caption: Option<&str>,
    ) -> Result<i64, CoreError> {
        let part = reqwest::multipart::Part::bytes(bytes).file_name(filename.to_string());
        let mut form = reqwest::multipart::Form::new()
            .text("chat_id", chat_id.to_string())
            .part("document", part);
        if let Some(cap) = caption
            && !cap.trim().is_empty()
        {
            form = form.text("caption", cap.to_string());
        }
        let raw: ApiResponse<serde_json::Value> = self
            .http
            .post(self.endpoint("sendDocument"))
            .multipart(form)
            .send()
            .await
            .map_err(|_| CoreError::Io("telegram sendDocument failed".into()))?
            .json()
            .await
            .map_err(|_| CoreError::Io("invalid telegram sendDocument response".into()))?;
        if !raw.ok {
            return Err(CoreError::Permission(raw.description.unwrap_or_else(|| "sendDocument rejected".into())));
        }
        Ok(raw.result.and_then(|v| v["message_id"].as_i64()).unwrap_or(0))
    }

    pub async fn download_file(&self, file_id: &str) -> Result<Vec<u8>, CoreError> {
        let raw: ApiResponse<serde_json::Value> = self
            .http
            .get(self.endpoint("getFile"))
            .query(&[("file_id", file_id)])
            .send()
            .await
            .map_err(|_| CoreError::Io("telegram getFile failed".into()))?
            .json()
            .await
            .map_err(|_| CoreError::Io("invalid getFile response".into()))?;
        if !raw.ok {
            return Err(CoreError::Permission(raw.description.unwrap_or_else(|| "getFile rejected".into())));
        }
        let path = raw
            .result
            .as_ref()
            .and_then(|r| r["file_path"].as_str())
            .ok_or_else(|| CoreError::Io("missing telegram file_path".into()))?;
        let url = format!("https://api.telegram.org/file/bot{}/{path}", self.token.as_str());
        let resp = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|_| CoreError::Io("telegram file download failed".into()))?;
        let bytes = resp.bytes().await.map_err(|_| CoreError::Io("telegram file read failed".into()))?;
        if bytes.len() as u64 > crate::rules::MAX_FILE_BYTES {
            return Err(CoreError::Permission("telegram file exceeds 20 MiB limit".into()));
        }
        Ok(bytes.to_vec())
    }

    async fn post_message_call(&self, method: &str, payload: serde_json::Value) -> Result<i64, CoreError> {
        let raw: ApiResponse<serde_json::Value> = self
            .http
            .post(self.endpoint(method))
            .json(&payload)
            .send()
            .await
            .map_err(|_| CoreError::Io(format!("telegram {method} failed")))?
            .json()
            .await
            .map_err(|_| CoreError::Io(format!("invalid telegram {method} response")))?;
        if !raw.ok {
            return Err(CoreError::Permission(raw.description.unwrap_or_else(|| "telegram call rejected".into())));
        }
        Ok(raw.result.and_then(|v| v["message_id"].as_i64()).unwrap_or(0))
    }
}

fn is_service_message(msg: &serde_json::Value) -> bool {
    const SERVICE_KEYS: &[&str] = &[
        "forum_topic_created",
        "forum_topic_edited",
        "forum_topic_closed",
        "forum_topic_reopened",
        "general_forum_topic_hidden",
        "general_forum_topic_unhidden",
        "pinned_message",
        "new_chat_title",
        "new_chat_photo",
        "delete_chat_photo",
        "group_chat_created",
        "supergroup_chat_created",
        "message_auto_delete_timer_changed",
        "chat_background_set",
        "giveaway_created",
        "giveaway_completed",
        "gift",
    ];
    let has_content = msg.get("text").is_some()
        || msg.get("caption").is_some()
        || msg.get("voice").is_some()
        || msg.get("audio").is_some();
    !has_content && SERVICE_KEYS.iter().any(|k| msg.get(*k).is_some())
}

pub fn parse_update(update_id: i64, item: &serde_json::Value) -> Option<BotUpdate> {
    if let Some(cq) = item.get("callback_query") {
        let msg = cq.get("message");
        return Some(BotUpdate::Callback(BotCallback {
            id: cq["id"].as_str()?.to_string(),
            sender_id: cq["from"]["id"].as_i64()?,
            chat_id: msg.and_then(|m| m["chat"]["id"].as_i64()).unwrap_or(0),
            message_id: msg.and_then(|m| m["message_id"].as_i64()).unwrap_or(0),
            data: cq["data"].as_str().unwrap_or("").to_string(),
        }));
    }
    let is_edit = item.get("edited_message").is_some();
    let msg = item.get("message").or_else(|| item.get("edited_message"))?;
    if is_service_message(msg) {
        return None;
    }
    let from = msg.get("from")?;
    Some(BotUpdate::Message(BotMessageMeta {
        update_id,
        sender_id: from["id"].as_i64()?,
        chat_id: msg["chat"]["id"].as_i64()?,
        thread_id: msg.get("message_thread_id").and_then(|v| v.as_i64()),
        chat_type: msg["chat"]["type"].as_str().unwrap_or("").to_string(),
        is_bot: from["is_bot"].as_bool().unwrap_or(false),
        is_edit,
        is_forward: msg.get("forward_origin").is_some() || msg.get("forward_from").is_some(),
        is_via_bot: msg.get("via_bot").is_some(),
        is_business: msg.get("business_connection_id").is_some(),
        text: msg["text"].as_str().or_else(|| msg["caption"].as_str()).unwrap_or("").to_string(),
        voice_file_id: msg
            .get("voice")
            .or_else(|| msg.get("audio"))
            .and_then(|v| v["file_id"].as_str())
            .map(str::to_string),
        sender_name: from["first_name"].as_str().unwrap_or("").to_string(),
        username: from["username"].as_str().map(str::to_string),
    }))
}
