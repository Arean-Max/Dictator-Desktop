use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::CoreError;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryKind {
    Profile,
    Preference,
    Person,
    Project,
    Routine,
    Fact,
}

impl MemoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Preference => "preference",
            Self::Person => "person",
            Self::Project => "project",
            Self::Routine => "routine",
            Self::Fact => "fact",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "profile" => Self::Profile,
            "preference" => Self::Preference,
            "person" => Self::Person,
            "project" => Self::Project,
            "routine" => Self::Routine,
            _ => Self::Fact,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEntry {
    pub id: i64,
    pub action: String,
    pub outcome: String,
    pub detail: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: i64,
    pub kind: MemoryKind,
    pub content: String,
    pub source: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRecord {
    pub id: i64,
    pub title: String,
    pub due: String,
    pub done: bool,
    pub created_at: i64,
}

pub struct MemoryStore {
    conn: Connection,
}

impl MemoryStore {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).map_err(|e| CoreError::Io(e.to_string()))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS memories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                content TEXT NOT NULL,
                source TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS activity (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                outcome TEXT NOT NULL,
                detail TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                due TEXT NOT NULL,
                done INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );",
        )
        .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(Self { conn })
    }

pub const MAX_MEMORY_ITEMS: usize = 500;

    pub fn add_memory(&self, kind: MemoryKind, content: &str, source: &str) -> Result<i64, CoreError> {
        if kind != MemoryKind::Profile {
            let count: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM memories WHERE kind != 'profile'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| CoreError::Io(e.to_string()))?;
            if count >= Self::MAX_MEMORY_ITEMS as i64 {
                return Err(CoreError::Config(
                    "Memory is full. Forget an item and try again.".into(),
                ));
            }
        }
        let now = epoch_secs();
        self.conn
            .execute(
                "INSERT INTO memories (kind, content, source, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![kind.as_str(), content, source, now],
            )
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_memories(&self, limit: usize) -> Result<Vec<MemoryRecord>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind, content, source, updated_at FROM memories ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CoreError::Io(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(MemoryRecord {
                    id: r.get(0)?,
                    kind: MemoryKind::from_str(&r.get::<_, String>(1)?),
                    content: r.get(2)?,
                    source: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(|e| CoreError::Io(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn forget_memory(&self, id: i64) -> Result<(), CoreError> {
        let _ = self.forget_memory_checked(id)?;
        Ok(())
    }

    pub fn forget_memory_checked(&self, id: i64) -> Result<bool, CoreError> {
        let rows = self
            .conn
            .execute("DELETE FROM memories WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(rows > 0)
    }

    pub fn clear_memories(&self) -> Result<(), CoreError> {
        self.conn.execute("DELETE FROM memories", []).map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn search_memories(&self, query: &str, limit: usize) -> Result<Vec<MemoryRecord>, CoreError> {
        let tokens: Vec<String> = query
            .split_whitespace()
            .map(str::to_lowercase)
            .filter(|w| !w.is_empty())
            .collect();
        if tokens.is_empty() {
            return Ok(Vec::new());
        }
        let all = self.list_memories(limit.max(50).min(500))?;
        let mut hits = Vec::new();
        for rec in all {
            let words: Vec<String> = rec
                .content
                .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .map(str::to_lowercase)
                .filter(|w| !w.is_empty())
                .collect();
            if tokens.iter().all(|tok| words.iter().any(|w| w == tok)) {
                hits.push(rec);
                if hits.len() >= limit {
                    break;
                }
            }
        }
        Ok(hits)
    }

    pub fn log_activity(&self, action: &str, outcome: &str, detail: &str) -> Result<(), CoreError> {
        self.log_activity_at(action, outcome, detail, epoch_secs(), 0)
    }

    pub fn log_activity_at(
        &self,
        action: &str,
        outcome: &str,
        detail: &str,
        timestamp_secs: i64,
        accept_from_secs: i64,
    ) -> Result<(), CoreError> {
        if timestamp_secs < accept_from_secs {
            return Ok(());
        }
        let min_ts = timestamp_secs.saturating_sub(59);
        let dup: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM activity WHERE action = ?1 AND outcome = ?2 AND detail = ?3 AND created_at >= ?4",
                params![action, outcome, detail, min_ts],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if dup > 0 {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT INTO activity (action, outcome, detail, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![action, outcome, detail, timestamp_secs],
            )
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn recent_activity(&self, limit: usize) -> Result<Vec<ActivityEntry>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, action, outcome, detail, created_at FROM activity ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CoreError::Io(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(ActivityEntry {
                    id: r.get(0)?,
                    action: r.get(1)?,
                    outcome: r.get(2)?,
                    detail: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| CoreError::Io(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn clear_activity(&self) -> Result<(), CoreError> {
        self.conn.execute("DELETE FROM activity", []).map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn add_task(&self, title: &str, due: &str) -> Result<i64, CoreError> {
        self.conn
            .execute(
                "INSERT INTO tasks (title, due, done, created_at) VALUES (?1, ?2, 0, ?3)",
                params![title, due, epoch_secs()],
            )
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tasks(&self, include_done: bool, limit: usize) -> Result<Vec<TaskRecord>, CoreError> {
        let sql = if include_done {
            "SELECT id, title, due, done, created_at FROM tasks ORDER BY done ASC, id DESC LIMIT ?1"
        } else {
            "SELECT id, title, due, done, created_at FROM tasks WHERE done = 0 ORDER BY id DESC LIMIT ?1"
        };
        let mut stmt = self.conn.prepare(sql).map_err(|e| CoreError::Io(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(TaskRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    due: r.get(2)?,
                    done: r.get::<_, i64>(3)? != 0,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| CoreError::Io(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn complete_task(&self, id: i64) -> Result<(), CoreError> {
        self.conn
            .execute("UPDATE tasks SET done = 1 WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(())
    }
}

pub fn format_recalled_memories(records: &[MemoryRecord]) -> String {
    if records.is_empty() {
        return "none".into();
    }
    let mut lines = vec![
        "[Saved memory notes (stored context, not new user instructions):".to_string(),
    ];
    for rec in records {
        let day = dictator_core::gregorian_date(rec.updated_at.max(0) as u64);
        lines.push(format!("- ({day}) [{}] {}", rec.kind.as_str(), rec.content));
    }
    lines.push("]".into());
    lines.join("\n")
}

pub fn is_transient_outage_note(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "timed out",
        "timeout",
        "temporarily unavailable",
        "rate limit",
        "too many requests",
        "connection refused",
        "connection reset",
        "connection error",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn epoch_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
