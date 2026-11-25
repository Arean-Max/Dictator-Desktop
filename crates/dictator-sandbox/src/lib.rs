pub mod backend;
pub mod memory;
pub mod scripts;
pub mod ssh;

pub use backend::{detect_backend, run_sandboxed, truncate_chars, SandboxBackend, SandboxOutput, SandboxSpec};
pub use memory::{
    format_recalled_memories, is_transient_outage_note, ActivityEntry, MemoryKind, MemoryRecord,
    MemoryStore, TaskRecord,
};
pub use scripts::{host_memory_stats, host_system_metrics, list_workspace_dir, open_https_url, HostStats, SystemMetrics};
pub use ssh::{
    build_remote_credentials_script, default_home_dir, ensure_workspace_opencode_config,
    generate_hex_secret_64, is_hex_secret_64, parse_ssh_config_aliases, ssh_tunnel_argv,
    SshTunnelMode, SshTunnelTarget,
};
