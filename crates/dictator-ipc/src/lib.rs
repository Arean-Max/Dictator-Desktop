pub mod mcp;
pub mod protocol;
pub mod transport;

pub use mcp::{handle_mcp_request, LineFramer};
pub use protocol::{encode_line, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES};
pub use transport::{send_ipc, serve_ipc};
