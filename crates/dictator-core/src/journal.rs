use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

type Redactor = Arc<dyn Fn(&str) -> String + Send + Sync>;

pub struct Journal {
    path: Option<PathBuf>,
    lines: Mutex<VecDeque<String>>,
    redactor: Mutex<Option<Redactor>>,
}

impl Journal {
    const MAX_LINES: usize = 256;

    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            lines: Mutex::new(VecDeque::with_capacity(Self::MAX_LINES)),
            redactor: Mutex::new(None),
        }
    }

    pub fn set_redactor(&self, f: Redactor) {
        *self.redactor.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    pub fn log(&self, scope: &str, message: &str) {
        let scrubbed = match self.redactor.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(f) => f(message),
            None => message.to_string(),
        };
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let entry = format!("{ts} [{scope}] {scrubbed}");
        {
            let mut ring = self.lines.lock().unwrap_or_else(|e| e.into_inner());
            if ring.len() >= Self::MAX_LINES {
                ring.pop_front();
            }
            ring.push_back(entry.clone());
        }
        if let Some(path) = &self.path {
            append_private(path, &entry);
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.lines.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
    }

    pub fn clear(&self) {
        self.lines.lock().unwrap_or_else(|e| e.into_inner()).clear();
        if let Some(path) = &self.path {
            let _ = std::fs::write(path, b"");
        }
    }
}

fn append_private(path: &PathBuf, line: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        let _ = writeln!(file, "{line}");
    }
}
