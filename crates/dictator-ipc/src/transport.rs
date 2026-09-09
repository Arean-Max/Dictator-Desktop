use std::sync::Arc;

use dictator_core::CoreError;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

use crate::protocol::{encode_line, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES};

async fn handle_stream<S, F>(stream: S, handler: Arc<F>)
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
{
    let (r, mut w) = tokio::io::split(stream);
    let mut reader = BufReader::new(r);
    let mut line = String::new();
    while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
        if line.len() <= MAX_IPC_LINE_BYTES
            && let Ok(req) = serde_json::from_str::<IpcRequest>(line.trim())
            && let Ok(resp) = encode_line(&handler(req))
        {
            let _ = w.write_all(resp.as_bytes()).await;
        }
        line.clear();
    }
}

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
                handle_stream(stream, h).await;
            });
        }
    }))
}

#[cfg(unix)]
pub async fn send_ipc(endpoint: &str, req: &IpcRequest) -> Result<IpcResponse, CoreError> {
    let stream = tokio::net::UnixStream::connect(endpoint).await?;
    exchange_ipc(stream, req).await
}

#[cfg(windows)]
pub async fn serve_ipc<F>(endpoint: &str, handler: F) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
{
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = endpoint.to_string();
    let mut server = ServerOptions::new().first_pipe_instance(true).create(&name)?;
    let handler = Arc::new(handler);
    Ok(tokio::spawn(async move {
        loop {
            if server.connect().await.is_err() {
                break;
            }
            let connected = server;
            let h = Arc::clone(&handler);
            tokio::spawn(async move {
                handle_stream(connected, h).await;
            });
            server = match ServerOptions::new().create(&name) {
                Ok(next) => next,
                Err(_) => break,
            };
        }
    }))
}

#[cfg(windows)]
pub async fn send_ipc(endpoint: &str, req: &IpcRequest) -> Result<IpcResponse, CoreError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    const ERROR_PIPE_BUSY: i32 = 231;
    let mut attempts = 0u8;
    let client = loop {
        match ClientOptions::new().open(endpoint) {
            Ok(pipe) => break pipe,
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempts < 40 => {
                attempts += 1;
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            Err(err) => return Err(err.into()),
        }
    };
    exchange_ipc(client, req).await
}

async fn exchange_ipc<S>(mut stream: S, req: &IpcRequest) -> Result<IpcResponse, CoreError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let payload = encode_line(req)?;
    stream.write_all(payload.as_bytes()).await?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    serde_json::from_str(line.trim()).map_err(|e| CoreError::Config(e.to_string()))
}
