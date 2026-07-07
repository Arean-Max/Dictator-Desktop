pub mod hf;
pub mod provider;
pub mod registry;

pub use hf::{curated_presets, estimate_ram_mb, validate_repo_id, HfClient, HfModelFile, HfModelPreset, HfRepoSummary};
pub use provider::ModelProvider;
pub use registry::{scan_local_models, LocalModelFile};
