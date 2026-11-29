use crossbeam_channel::{unbounded,Sender};
use tiny_http::ReadWrite;
use tungstenite::{
  Error,
  Message,
  WebSocket,
};

use super::Server;

use crate::apron::*;
use crate::protocol::*;

///////////// Server

impl Server {
  pub(crate) fn websocket(ws: &mut WebSocket<Box<dyn ReadWrite + Send>>, path: &String, server: &Sender<ServerRequest>) {
    println!("WebSocket connected on path: {}", path);
    let (tx,rx) = unbounded::<ServerResponse>();
    let mut you: Option<ApronUser> = None;
    let server_info = ServerRequest {
      command: "server_info".to_string(),
      args: ServerArgs::None,
      sender: tx,
    };
    log::debug!("Requesting server info from main thread.");
    if server.send(server_info).is_err() { return; }
    if let Ok(ServerResponse::ChatFrame(server_frame)) = rx.recv() {
      log::debug!("Received server frame from main thread: {:?}",server_frame);
      if server_frame.notify(ws).is_err() { return; }
    }
    loop {
      match ws.read() {
        Ok(Message::Text(json)) => {
          log::debug!("Received: {}",json);
          let Ok(wire) = serde_json::from_str::<WireFrame>(&json) else {
            log::warn!("Invalid ApronFrame JSON: {}",json);
            continue;
          };
          let id = wire.id.clone();
          let mut frame = wire.into_frame();
          if let ApronFrame::Message { ref mut from, .. } = frame { *from = you.clone(); }
          log::debug!("Received Frame: {:?}",frame);
          match frame {
            ApronFrame::Auth { .. } => {
              if let Some(id) = id {
                let (tx,rx) = unbounded::<ServerResponse>();
                let auth = ServerRequest {
                  command: "auth".to_string(),
                  args: ServerArgs::ChatFrame((Some(id.clone()),frame)),
                  sender: tx,
                };
                if server.send(auth).is_err() { return; }
                match rx.recv() {
                  Ok(ServerResponse::ChatUser(user)) => {
                    you = Some(user.clone());
                    if user.to_result(&id).send(ws).is_err() { break; };
                  },
                  Ok(ServerResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
                  _ => if ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string()).send(ws).is_err() { break },
                }
              }
            },
            ApronFrame::Me { name, avatar } => {
              if let Some(id) = id {
                if let Some(mut user) = you.clone() {
                  if let Some(name)   = name { user.name = Some(name.clone()) }
                  if let Some(avatar) = avatar { user.avatar = Some(avatar.clone()) }
                  let (tx,rx) = unbounded::<ServerResponse>();
                  let update_user = ServerRequest {
                    command: "update_user".to_string(),
                    args: ServerArgs::ChatUser((Some(id.clone()),user)),
                    sender: tx,
                  };
                  if server.send(update_user).is_err() { return; }
                  match rx.recv() {
                    Ok(ServerResponse::ChatUser(user)) => {
                      you = Some(user.clone());
                      if user.to_result(&id).send(ws).is_err() { break; };
                    },
                    Ok(ServerResponse::ChatResult(reply)) => if reply.send(ws).is_err() { break; },
                    Ok(ServerResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
                    _ => if ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).send(ws).is_err() { break },
                  }
                } else {
                  if ApronError::new(&id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string()).send(ws).is_err() { break }
                }
              }

            },
            ApronFrame::Message { ref message_id, ref body, .. } => {
              if let Some(id) = id {
                if message_id.is_some() {
                  if ApronError::new(&id,&ApronErrorCode::Unsupported,&"Message editing unsupported".to_string()).send(ws).is_err() { break }
                } else if let Some(body) = body && body.text.is_none() && body.embeds.is_none() {
                  if ApronError::new(&id,&ApronErrorCode::InvalidParams,&"Body or embeds required".to_string()).send(ws).is_err() { break }
                } else {
                  let (tx,rx) = unbounded::<ServerResponse>();
                  let message = ServerRequest {
                    command: "message".to_string(),
                    args: ServerArgs::ChatFrame((Some(id.clone()),frame)),
                    sender: tx,
                  };
                  if server.send(message).is_err() { return; }
                  match rx.recv() {
                    Ok(ServerResponse::ChatResult(reply)) => if reply.send(ws).is_err() { break; },
                    Ok(ServerResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
                    _ => if ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to store message".to_string()).send(ws).is_err() { break },
                  }
                }
              }
            }, 
            ApronFrame::Ping {} => {
              if ApronFrame::Pong.notify(ws).is_err() { break; }
            },
            _ => {
              if let Some(id) = id {
                if you.is_none() {
                  if ApronError::new(&id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string()).send(ws).is_err() { break }
                } else {
                  if ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported method".to_string()).send(ws).is_err() { break }
                }
              }
            },
          }
        },
        Ok(Message::Close(_)) | Err(Error::ConnectionClosed) => {
          println!("WebSocket disconnected on path: {}", path);
          break;
        },
        Err(error) => {
          log::warn!("WebSocket read error: {}", error);
          break;
        }
        _ => {},
      }
    }
  }
}
