//! Opaque local WebSocket transport for native CLIs that accept only host:port.
use anyhow::Result;
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message as FrontMessage, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use std::{net::SocketAddr, sync::Arc};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

struct Bridge {
    endpoint: String,
    token: String,
}

/// Keep the native client's ephemeral loopback transport out of ambient proxies.
/// This is passed only to the TUI subprocess; Node model/provider settings are unchanged.
pub fn loopback_no_proxy(existing: Option<&str>) -> String {
    let mut entries: Vec<&str> = existing
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect();
    if entries.contains(&"*") {
        return existing.unwrap_or("*").to_owned();
    }
    for host in ["127.0.0.1", "localhost", "::1"] {
        if !entries.contains(&host) {
            entries.push(host);
        }
    }
    entries.join(",")
}

pub async fn listen(
    endpoint: String,
    token: String,
) -> Result<(SocketAddr, tokio::task::JoinHandle<std::io::Result<()>>)> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = Router::new()
        .route("/", get(connect))
        .with_state(Arc::new(Bridge { endpoint, token }));
    let task = tokio::spawn(async move { axum::serve(listener, router).await });
    Ok((address, task))
}

async fn connect(
    State(state): State<Arc<Bridge>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let supplied = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if supplied.len() != state.token.len()
        || supplied
            .bytes()
            .zip(state.token.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            != 0
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut request = match state.endpoint.clone().into_client_request() {
        Ok(r) => r,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };
    let authorization = match format!("Bearer {}", state.token).parse() {
        Ok(v) => v,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };
    request.headers_mut().insert("Authorization", authorization);
    let upstream = match tokio::time::timeout(
        std::time::Duration::from_secs(15),
        tokio_tungstenite::connect_async(request),
    )
    .await
    {
        Ok(Ok((socket, _))) => socket,
        _ => {
            return (
                StatusCode::BAD_GATEWAY,
                "Mesh Hub unavailable or native controller already attached",
            )
                .into_response();
        }
    };
    ws.max_message_size(512 * 1024)
        .max_frame_size(512 * 1024)
        .on_upgrade(move |socket| relay(socket, upstream))
        .into_response()
}

async fn relay(
    front: WebSocket,
    back: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) {
    let (mut front_tx, mut front_rx) = front.split();
    let (mut back_tx, mut back_rx) = back.split();
    loop {
        tokio::select! {
            incoming=front_rx.next()=>{
                let Some(Ok(message))=incoming else{break};
                let outgoing=match message {
                    FrontMessage::Text(t)=>Message::Text(t.to_string().into()),
                    FrontMessage::Ping(b)=>Message::Ping(b),FrontMessage::Pong(b)=>Message::Pong(b),
                    FrontMessage::Close(_)|FrontMessage::Binary(_)=>break,
                };
                if back_tx.send(outgoing).await.is_err(){break;}
            }
            incoming=back_rx.next()=>{
                let Some(Ok(message))=incoming else{break};
                let outgoing=match message {
                    Message::Text(t)=>FrontMessage::Text(t.to_string().into()),
                    Message::Ping(b)=>FrontMessage::Ping(b),Message::Pong(b)=>FrontMessage::Pong(b),
                    Message::Close(_)|Message::Binary(_)=>break,Message::Frame(_)=>continue,
                };
                if front_tx.send(outgoing).await.is_err(){break;}
            }
        }
    }
    let _ = front_tx.close().await;
    let _ = back_tx.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_loopback_bypasses_preserve_existing_proxy_exceptions() {
        assert_eq!(loopback_no_proxy(None), "127.0.0.1,localhost,::1");
        assert_eq!(
            loopback_no_proxy(Some("internal.example,127.0.0.1")),
            "internal.example,127.0.0.1,localhost,::1"
        );
        assert_eq!(loopback_no_proxy(Some("*")), "*");
    }
    #[tokio::test]
    async fn unauthenticated_native_clients_cannot_reach_the_hub() {
        let (address, server) = listen(
            "ws://127.0.0.1:9/v1/app?node_id=test".into(),
            "test-operator-token-with-enough-entropy".into(),
        )
        .await
        .unwrap();
        let result = tokio_tungstenite::connect_async(format!("ws://{address}")).await;
        match result {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED)
            }
            _ => panic!("local native bridge accepted an unauthenticated client"),
        }
        server.abort();
    }
}
