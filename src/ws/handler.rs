use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::connection::WsConnection;
use super::hub::ConnectionHub;
use super::messages::{ClientMessage, ServerMessage};
use crate::auth::jwt;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct WsQuery {
    pub token: String,
}

pub async fn ws_upgrade(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<AppState>,
) -> Response {
    let claims = match jwt::validate_token(&query.token, &state.jwt_secret) {
        Ok(claims) => claims,
        Err(_) => {
            return Response::builder()
                .status(401)
                .body("Unauthorized".into())
                .unwrap();
        }
    };

    let user_id = claims
        .sub
        .parse::<Uuid>()
        .unwrap_or_else(|_| Uuid::nil());

    ws.on_upgrade(move |socket| handle_socket(socket, user_id, claims.stellar_address, state))
}

async fn handle_socket(
    socket: WebSocket,
    user_id: Uuid,
    stellar_address: String,
    state: AppState,
) {
    let (mut ws_sink, mut ws_stream) = socket.split();

    let conn = WsConnection::new(user_id, stellar_address);
    let connection_id = conn.id;

    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMessage>();

    let hub = state.ws_hub();
    if hub.register(conn, tx).await.is_err() {
        let _ = ws_sink
            .send(Message::Close(None))
            .await;
        return;
    }

    let send_hub = hub.clone();
    let send_connection_id = connection_id;
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let text = match serde_json::to_string(&msg) {
                Ok(t) => t,
                Err(_) => continue,
            };
            if ws_sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
        send_hub.unregister(&send_connection_id).await;
    });

    let recv_hub = hub.clone();
    let recv_connection_id = connection_id;
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_stream.next().await {
            match msg {
                Message::Text(text) => {
                    handle_client_message(
                        &recv_hub,
                        &recv_connection_id,
                        &text,
                    )
                    .await;
                }
                Message::Ping(_) => {}
                Message::Pong(_) => {}
                Message::Close(_) => break,
                _ => {}
            }
        }
        recv_hub.unregister(&recv_connection_id).await;
    });

    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }
}

async fn handle_client_message(hub: &ConnectionHub, connection_id: &Uuid, text: &str) {
    let msg: ClientMessage = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(_) => {
            let error = ServerMessage::Error {
                message: "Invalid message format".to_string(),
            };
            hub.send_to_connection(connection_id, error).await;
            return;
        }
    };

    match msg {
        ClientMessage::Ping => {
            hub.send_to_connection(connection_id, ServerMessage::Pong)
                .await;
        }
        ClientMessage::Subscribe(payload) => {
            let channel = payload.channel.clone();
            match hub.subscribe(connection_id, payload.channel).await {
                Ok(()) => {
                    hub.send_to_connection(
                        connection_id,
                        ServerMessage::Subscribed { channel },
                    )
                    .await;
                }
                Err(e) => {
                    hub.send_to_connection(
                        connection_id,
                        ServerMessage::Error {
                            message: e.to_string(),
                        },
                    )
                    .await;
                }
            }
        }
        ClientMessage::Unsubscribe(payload) => {
            let channel = payload.channel.clone();
            let _ = hub.unsubscribe(connection_id, &payload.channel).await;
            hub.send_to_connection(
                connection_id,
                ServerMessage::Unsubscribed { channel },
            )
            .await;
        }
    }
}
