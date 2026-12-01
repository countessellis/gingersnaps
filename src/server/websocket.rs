use chrono::Utc;
use crossbeam_channel::{unbounded,Sender};
use std::{
  any::Any,
  net::TcpStream,
  time::Duration,
};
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
  pub(crate) fn websocket(ws_id: u64, ws: &mut WebSocket<Box<dyn ReadWrite + Send>>, path: &String, server: &Sender<ProcessRequest>, chat: &Sender<ProcessRequest>) {
    println!("WebSocket connected on path: {}", path);
    let mut you: Option<ApronUser> = None;
    let mut last: u64 = Utc::now().timestamp_millis() as u64;
    let (tx,rx) = unbounded::<ProcessResponse>();
    let server_info = ProcessRequest {
      command: "server_info".to_string(),
      args: ProcessArgs::None,
      sender: tx,
    };
    log::debug!("Requesting server info from main thread.");
    if chat.send(server_info).is_err() { return; }
    if let Ok(ProcessResponse::ChatFrame(server_frame)) = rx.recv() {
      log::debug!("Received server frame from main thread: {:?}",server_frame);
      if server_frame.notify(ws).is_err() { return; }
    }
    if let Some(tcp) = (ws.get_mut() as &mut dyn Any).downcast_mut::<TcpStream>() {
      let _ = tcp.set_read_timeout(Some(Duration::from_millis(50)));
    }
    loop {
      log::debug!("Polling for new messages.");
      let (tx,rx) = unbounded::<ProcessResponse>();
      let poll = ProcessRequest {
        command: "poll".to_string(),
        args: ProcessArgs::Text(last.to_string()),
        sender: tx,
      };
      if chat.send(poll).is_err() { break; }
      match rx.recv() {
        Ok(ProcessResponse::ChatLogs(logs)) => {
          log::debug!("Polling received {} log entries for connection {}.",logs.len(),ws_id);
          for entry in logs {
            match entry.payload {
              ApronLogPayload::Frame(frame) => {
                if let Ok(id) = entry.log_id.parse::<u64>() && last < id { last = id }
                if frame.notify(ws).is_err() { break; }
              },
              _ => {},
            }
          }
        },
        _ => log::error!("Failed to poll for new logs."),
      }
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
                let (tx,rx) = unbounded::<ProcessResponse>();
                let auth = ProcessRequest {
                  command: "auth".to_string(),
                  args: ProcessArgs::ChatFrame((Some(id.clone()),frame)),
                  sender: tx,
                };
                if chat.send(auth).is_err() { break; }
                match rx.recv() {
                  Ok(ProcessResponse::ChatUser(user)) => {
                    you = Some(user.clone());
                    if user.to_result(&id).send(ws).is_err() { break; };
                  },
                  Ok(ProcessResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
                  _ => if ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string()).send(ws).is_err() { break },
                }
              }
            },
            ApronFrame::Me { name, avatar } => {
              if let Some(id) = id {
                if let Some(mut user) = you.clone() {
                  if let Some(name)   = name { user.name = Some(name.clone()) }
                  if let Some(avatar) = avatar { user.avatar = Some(avatar.clone()) }
                  let (tx,rx) = unbounded::<ProcessResponse>();
                  let update_user = ProcessRequest {
                    command: "update_user".to_string(),
                    args: ProcessArgs::ChatUser((Some(id.clone()),user)),
                    sender: tx,
                  };
                  if chat.send(update_user).is_err() { break; }
                  match rx.recv() {
                    Ok(ProcessResponse::ChatUser(user)) => {
                      you = Some(user.clone());
                      if user.to_result(&id).send(ws).is_err() { break; };
                    },
                    Ok(ProcessResponse::ChatResult(reply)) => if reply.send(ws).is_err() { break; },
                    Ok(ProcessResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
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
                  let (tx,rx) = unbounded::<ProcessResponse>();
                  let message = ProcessRequest {
                    command: "message".to_string(),
                    args: ProcessArgs::ChatFrame((Some(id.clone()),frame)),
                    sender: tx,
                  };
                  if chat.send(message).is_err() { break; }
                  match rx.recv() {
                    Ok(ProcessResponse::ChatResult(reply)) => if reply.send(ws).is_err() { break; },
                    Ok(ProcessResponse::ChatError(err)) => if err.send(ws).is_err() { break; },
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
          println!("WebSocket {} disconnected on path: {}",ws_id,path);
          break;
        },
        Err(error) => {
          log::warn!("WebSocket {} read error: {}",ws_id,error);
          break;
        }
        _ => {},
      }
    }
  }
}
