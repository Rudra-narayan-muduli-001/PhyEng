//! PLE WebSocket listener and model-free protocol smoke agent.

use std::{env, net::SocketAddr};

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::{
    net::TcpListener,
    time::{Duration, timeout},
};
use tokio_tungstenite::{
    accept_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

use crate::ple::{
    protocol::{MAX_FRAME_BYTES, TaskFrame},
    transport::ProtocolClient,
};

pub async fn serve() -> Result<(), String> {
    let port = env::var("PORT")
        .map_err(|_| "PORT environment variable is required")?
        .parse::<u16>()
        .map_err(|_| "PORT must be a valid TCP port")?;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind failed: {e}"))?;
    eprintln!(
        "{}",
        json!({"event":"server_listening", "address":addr.to_string()})
    );
    loop {
        let (stream, peer) = listener
            .accept()
            .await
            .map_err(|e| format!("accept failed: {e}"))?;
        tokio::spawn(async move {
            if let Err(_error) = handle(stream).await {
                eprintln!(
                    "{}",
                    json!({"event":"session_failed", "peer":peer.to_string(), "category":"protocol_or_transport"})
                );
            }
        });
    }
}

async fn handle(stream: tokio::net::TcpStream) -> Result<(), String> {
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(MAX_FRAME_BYTES);
    config.max_frame_size = Some(MAX_FRAME_BYTES);
    let mut socket = accept_async_with_config(stream, Some(config))
        .await
        .map_err(|e| format!("websocket handshake failed: {e}"))?;
    let first = timeout(Duration::from_secs(30), socket.next())
        .await
        .map_err(|_| "timed out waiting for task frame")?
        .ok_or("evaluator closed before task frame")?
        .map_err(|e| format!("failed reading task frame: {e}"))?;
    let text = match first {
        Message::Text(text) => text.to_string(),
        _ => return Err("task frame must be UTF-8 text JSON".into()),
    };
    if text.len() > MAX_FRAME_BYTES {
        return Err("task frame exceeds 16 MiB".into());
    }
    let task: TaskFrame = match serde_json::from_str(&text) {
        Ok(task) => task,
        Err(_) => {
            send_error(&mut socket, "invalid task frame").await;
            return Err("invalid task frame".into());
        }
    };
    if let Err(reason) = task.validate() {
        send_error(&mut socket, &reason).await;
        return Err(reason);
    }
    eprintln!(
        "{}",
        json!({"event":"task_started", "session":task.session, "protocol":task.protocol})
    );

    let (client, _) = ProtocolClient::start(socket);
    let seconds = task.limits.agent_timeout_sec.unwrap_or(21_600).max(1);
    let exec_timeout = task
        .limits
        .exec_timeout_sec
        .unwrap_or(600)
        .min(seconds)
        .max(1);
    let result = client
        .request(
            json!({"type":"exec", "command":"pwd", "timeout_sec":exec_timeout}),
            Duration::from_secs(exec_timeout + 5),
        )
        .await;
    let summary = match result {
        Ok(reply) => match reply.exit_code {
            Some(0) => format!(
                "Protocol smoke complete. Evaluator exec succeeded in work directory {}.",
                task.workdir
            ),
            Some(code) => format!(
                "Protocol smoke ran evaluator exec (exit code {code}); no task agent is configured yet."
            ),
            None => "Protocol smoke received an evaluator result; no task agent is configured yet."
                .into(),
        },
        Err(error) => format!("Protocol smoke failed: {error}"),
    };
    client.finish(summary).await?;
    eprintln!(
        "{}",
        json!({"event":"task_finished", "session":task.session, "outcome":"done"})
    );
    Ok(())
}

async fn send_error(
    socket: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    message: &str,
) {
    let frame = json!({"type":"error", "message":message});
    let _ = socket.send(Message::Text(frame.to_string().into())).await;
}
