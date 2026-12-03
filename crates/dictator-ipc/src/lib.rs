pub mod mcp;
pub mod protocol;

pub use mcp::{handle_mcp_request, LineFramer};
pub use protocol::{encode_line, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES};
