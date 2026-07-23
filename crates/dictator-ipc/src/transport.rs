use std::sync::Arc;

use dictator_core::CoreError;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::protocol::{encode_line, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES};

#[cfg(unix)]
pub async fn serve_ipc<F>(endpoint: &str, handler: F) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
{
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::remove_file(endpoint);
    let listener = tokio::net::UnixListener::bind(endpoint)?;
    std::fs::set_permissions(endpoint, std::fs::Permissions::from_mode(0o600))?;
    let handler = Arc::new(handler);
    Ok(tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let h = Arc::clone(&handler);
            tokio::spawn(async move {
                let (r, mut w) = stream.into_split();
                let mut reader = BufReader::new(r);
                let mut line = String::new();
                while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                    if line.len() <= MAX_IPC_LINE_BYTES
                        && let Ok(req) = serde_json::from_str::<IpcRequest>(line.trim())
                        && let Ok(resp) = encode_line(&h(req))
                    {
                        let _ = w.write_all(resp.as_bytes()).await;
                    }
                    line.clear();
                }
            });
        }
    }))
}

#[cfg(unix)]
pub async fn send_ipc(endpoint: &str, req: &IpcRequest) -> Result<IpcResponse, CoreError> {
    let mut stream = tokio::net::UnixStream::connect(endpoint).await?;
    let payload = encode_line(req)?;
    stream.write_all(payload.as_bytes()).await?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    serde_json::from_str(line.trim()).map_err(|e| CoreError::Config(e.to_string()))
}

#[cfg(windows)]
pub async fn serve_ipc<F>(endpoint: &str, handler: F) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
{
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = endpoint.to_string();
    let handler = Arc::new(handler);
    Ok(tokio::spawn(async move {
        while let Ok(server) = ServerOptions::new().create(&name) {
            if server.connect().await.is_err() {
                continue;
            }
            let h = Arc::clone(&handler);
            tokio::spawn(async move {
                let (r, mut w) = tokio::io::split(server);
                let mut reader = BufReader::new(r);
                let mut line = String::new();
                while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                    if line.len() <= MAX_IPC_LINE_BYTES
                        && let Ok(req) = serde_json::from_str::<IpcRequest>(line.trim())
                        && let Ok(resp) = encode_line(&h(req))
                    {
                        let _ = w.write_all(resp.as_bytes()).await;
                    }
                    line.clear();
                }
            });
        }
    }))
}

#[cfg(windows)]
pub async fn send_ipc(endpoint: &str, req: &IpcRequest) -> Result<IpcResponse, CoreError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    let mut client = ClientOptions::new().open(endpoint)?;
    let payload = encode_line(req)?;
    client.write_all(payload.as_bytes()).await?;
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    serde_json::from_str(line.trim()).map_err(|e| CoreError::Config(e.to_string()))
}
