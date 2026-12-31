//! WebSocket connection and correlated evaluator requests.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::{
    sync::{Mutex, Semaphore, oneshot},
    time::{Duration, timeout},
};
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};

use crate::ple::protocol::{MAX_FRAME_BYTES, ResultFrame};

type Socket = WebSocketStream<TcpStream>;
type Pending = Arc<Mutex<HashMap<String, oneshot::Sender<Result<ResultFrame, String>>>>>;

#[derive(Clone)]
pub struct ProtocolClient {
    writer: Arc<Mutex<futures_util::stream::SplitSink<Socket, Message>>>,
    pending: Pending,
    next_id: Arc<AtomicU64>,
    slots: Arc<Semaphore>,
    cancelled: tokio::sync::watch::Receiver<Option<String>>,
}

impl ProtocolClient {
    pub fn start(socket: Socket) -> (Self, tokio::sync::watch::Receiver<Option<String>>) {
        let (writer, mut reader) = socket.split();
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(None);
        let reader_pending = pending.clone();
        tokio::spawn(async move {
            while let Some(message) = reader.next().await {
                let message = match message {
                    Ok(Message::Text(text)) => text.to_string(),
                    Ok(Message::Close(_)) => break,
                    Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => continue,
                    Ok(_) => continue,
                    Err(error) => {
                        fail_all(&reader_pending, error.to_string()).await;
                        break;
                    }
                };
                if message.len() > MAX_FRAME_BYTES {
                    fail_all(&reader_pending, "incoming frame exceeds 16 MiB".into()).await;
                    break;
                }
                let value: Value = match serde_json::from_str(&message) {
                    Ok(value) => value,
                    Err(error) => {
                        fail_all(&reader_pending, format!("invalid evaluator JSON: {error}")).await;
                        break;
                    }
                };
                match value.get("type").and_then(Value::as_str) {
                    Some("result") => {
                        if let Some(id) = value.get("id").and_then(Value::as_str).map(str::to_owned)
                        {
                            if let Some(tx) = reader_pending.lock().await.remove(&id) {
                                let parsed = serde_json::from_value::<ResultFrame>(value)
                                    .map_err(|error| format!("invalid result frame: {error}"));
                                let parsed = parsed.and_then(|result| {
                                    if result.kind == "result" && result.id == id {
                                        Ok(result)
                                    } else {
                                        Err("result frame type or ID mismatch".into())
                                    }
                                });
                                let truncated = parsed
                                    .as_ref()
                                    .ok()
                                    .and_then(|result| result.truncated)
                                    .unwrap_or(false);
                                eprintln!(
                                    "{}",
                                    json!({"event":"protocol_result_received", "id":id, "truncated":truncated})
                                );
                                let _ = tx.send(parsed);
                            }
                        }
                    }
                    Some("cancel") => {
                        let reason = value
                            .get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("cancelled")
                            .to_string();
                        let _ = cancel_tx.send(Some(reason.clone()));
                        eprintln!("{}", json!({"event":"task_cancelled"}));
                        fail_all(&reader_pending, format!("cancelled: {reason}")).await;
                    }
                    _ => {}
                }
            }
            fail_all(&reader_pending, "evaluator disconnected".into()).await;
        });
        let client = Self {
            writer: Arc::new(Mutex::new(writer)),
            pending,
            next_id: Arc::new(AtomicU64::new(1)),
            slots: Arc::new(Semaphore::new(8)),
            cancelled: cancel_rx.clone(),
        };
        (client, cancel_rx)
    }

    pub async fn request(
        &self,
        mut request: Value,
        request_timeout: Duration,
    ) -> Result<ResultFrame, String> {
        let mut cancellation = self.cancelled.clone();
        if cancellation.borrow().is_some() {
            return Err("task cancelled".into());
        }
        let _slot = tokio::select! {
            slot = self.slots.clone().acquire_owned() => slot.map_err(|_| "request dispatcher closed")?,
            changed = cancellation.changed() => {
                let _ = changed;
                return Err("task cancelled".into());
            }
        };
        if cancellation.borrow().is_some() {
            return Err("task cancelled".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).to_string();
        let object = request
            .as_object_mut()
            .ok_or("request must be a JSON object")?;
        object.insert("id".into(), Value::String(id.clone()));
        let operation = object
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned();
        let encoded = serde_json::to_string(&request).map_err(|e| e.to_string())?;
        if encoded.len() > MAX_FRAME_BYTES {
            return Err("outbound request exceeds 16 MiB".into());
        }
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id.clone(), tx);
        let started = Instant::now();
        eprintln!(
            "{}",
            json!({"event":"protocol_request_sent", "id":id, "operation":operation})
        );
        if let Err(error) = self
            .writer
            .lock()
            .await
            .send(Message::Text(encoded.into()))
            .await
        {
            self.pending.lock().await.remove(&id);
            return Err(format!("WebSocket send failed: {error}"));
        }
        tokio::select! {
            result = timeout(request_timeout, rx) => match result {
                Ok(Ok(reply)) => reply,
                Ok(Err(_)) => Err("request receiver closed".into()),
                Err(_) => {
                    self.pending.lock().await.remove(&id);
                    eprintln!(
                        "{}",
                        json!({"event":"protocol_request_timed_out", "id":id, "elapsed_ms":started.elapsed().as_millis()})
                    );
                    Err("evaluator request timed out".into())
                }
            },
            changed = cancellation.changed() => {
                let _ = changed;
                self.pending.lock().await.remove(&id);
                Err("task cancelled".into())
            }
        }
    }

    pub async fn finish(&self, final_message: impl Into<String>) -> Result<(), String> {
        let frame = json!({"type":"done", "final_message": final_message.into()});
        let encoded = serde_json::to_string(&frame).map_err(|e| e.to_string())?;
        self.writer
            .lock()
            .await
            .send(Message::Text(encoded.into()))
            .await
            .map_err(|e| e.to_string())
    }
}

async fn fail_all(pending: &Pending, reason: String) {
    let requests = std::mem::take(&mut *pending.lock().await);
    if reason == "evaluator disconnected" {
        eprintln!(
            "{}",
            json!({"event":"evaluator_disconnected", "pending_requests":requests.len()})
        );
    }
    for (_, tx) in requests {
        let _ = tx.send(Err(reason.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;
    use tokio::net::TcpListener;
    use tokio_tungstenite::{accept_async, client_async};

    async fn websocket_pair() -> (ProtocolClient, WebSocketStream<TcpStream>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let client_tcp = tokio::spawn(TcpStream::connect(addr));
        let (server_tcp, _) = listener.accept().await.unwrap();
        let client_tcp = client_tcp.await.unwrap().unwrap();
        let (client_result, server_result) = tokio::join!(
            client_async("ws://127.0.0.1/", client_tcp),
            accept_async(server_tcp)
        );
        let (client_ws, _) = client_result.unwrap();
        let server_ws = server_result.unwrap();
        (ProtocolClient::start(client_ws).0, server_ws)
    }

    #[tokio::test]
    async fn concurrent_requests_are_correlated_out_of_order() {
        let (client, mut evaluator) = websocket_pair().await;
        let first_client = client.clone();
        let second_client = client.clone();
        let first = tokio::spawn(async move {
            first_client
                .request(
                    json!({"type":"exec", "command":"first"}),
                    Duration::from_secs(2),
                )
                .await
                .unwrap()
        });
        let second = tokio::spawn(async move {
            second_client
                .request(
                    json!({"type":"read_file", "path":"second"}),
                    Duration::from_secs(2),
                )
                .await
                .unwrap()
        });
        let mut requests = Vec::new();
        while requests.len() < 2 {
            if let Some(Ok(Message::Text(text))) = evaluator.next().await {
                requests.push(serde_json::from_str::<Value>(&text).unwrap());
            }
        }
        assert_ne!(requests[0]["id"], requests[1]["id"]);
        let exec = requests.iter().find(|r| r["type"] == "exec").unwrap();
        let read = requests.iter().find(|r| r["type"] == "read_file").unwrap();
        evaluator.send(Message::Text(json!({"type":"result", "id":read["id"], "ok":true, "content_b64":"eA==", "size":1, "truncated":false}).to_string().into())).await.unwrap();
        evaluator.send(Message::Text(json!({"type":"result", "id":exec["id"], "exit_code":0, "output":"ok", "timed_out":false, "truncated":true}).to_string().into())).await.unwrap();
        assert_eq!(first.await.unwrap().output.as_deref(), Some("ok"));
        assert_eq!(second.await.unwrap().content_b64.as_deref(), Some("eA=="));
    }

    #[tokio::test]
    async fn timeout_and_cancel_clear_pending_requests() {
        let (client, mut evaluator) = websocket_pair().await;
        let timed_out_client = client.clone();
        let timed_out = tokio::spawn(async move {
            timed_out_client
                .request(
                    json!({"type":"exec", "command":"sleep"}),
                    Duration::from_millis(20),
                )
                .await
        });
        assert!(matches!(evaluator.next().await, Some(Ok(Message::Text(_)))));
        assert!(timed_out.await.unwrap().unwrap_err().contains("timed out"));
        assert!(client.pending.lock().await.is_empty());

        let request_client = client.clone();
        let request = tokio::spawn(async move {
            request_client
                .request(
                    json!({"type":"exec", "command":"cancel"}),
                    Duration::from_secs(2),
                )
                .await
        });
        assert!(matches!(evaluator.next().await, Some(Ok(Message::Text(_)))));
        evaluator
            .send(Message::Text(
                json!({"type":"cancel", "reason":"timeout"})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        assert!(request.await.unwrap().unwrap_err().contains("cancelled"));
        assert!(client.pending.lock().await.is_empty());
    }

    #[tokio::test]
    async fn cancellation_prevents_queued_request_from_being_sent() {
        let (client, mut evaluator) = websocket_pair().await;
        let mut active = Vec::new();
        for index in 0..8 {
            let active_client = client.clone();
            active.push(tokio::spawn(async move {
                active_client
                    .request(
                        json!({"type":"exec", "command":format!("active-{index}")}),
                        Duration::from_secs(2),
                    )
                    .await
            }));
        }
        for _ in 0..8 {
            assert!(matches!(evaluator.next().await, Some(Ok(Message::Text(_)))));
        }
        let queued_client = client.clone();
        let queued = tokio::spawn(async move {
            queued_client
                .request(
                    json!({"type":"exec", "command":"must-not-send"}),
                    Duration::from_secs(2),
                )
                .await
        });
        tokio::time::sleep(Duration::from_millis(10)).await;
        evaluator
            .send(Message::Text(
                json!({"type":"cancel", "reason":"timeout"})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();

        for request in active {
            assert!(request.await.unwrap().unwrap_err().contains("cancelled"));
        }
        assert!(queued.await.unwrap().unwrap_err().contains("cancelled"));
        assert!(client.pending.lock().await.is_empty());
        assert!(
            timeout(Duration::from_millis(30), evaluator.next())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn disconnect_fails_pending_request() {
        let (client, mut evaluator) = websocket_pair().await;
        let request_client = client.clone();
        let request = tokio::spawn(async move {
            request_client
                .request(
                    json!({"type":"exec", "command":"wait"}),
                    Duration::from_secs(2),
                )
                .await
        });
        assert!(matches!(evaluator.next().await, Some(Ok(Message::Text(_)))));
        evaluator.close(None).await.unwrap();
        assert!(request.await.unwrap().unwrap_err().contains("disconnected"));
    }
}
