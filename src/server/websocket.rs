use chrono::Utc;
use crossbeam_channel::Sender;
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

use crate::apron::ApronAgent;

use crate::protocol::*;

///////////// Server

impl Server {
  pub(crate) fn websocket(ws_id: u64, ws: &mut WebSocket<Box<dyn ReadWrite + Send>>, path: &String, server: &Sender<ProcessRequest>, chat: &Sender<ProcessRequest>) {
    println!("WebSocket connected on path: {}", path);
    let mut agent: ApronAgent = ApronAgent::new(ws_id,Utc::now().timestamp_millis() as u64,chat);
    match agent.server_info() {
      Ok(server_info) => if ws.send(Message::Text(server_info.into())).is_err() { return; },
      Err(_) => { return; },
    }
    if let Some(tcp) = (ws.get_mut() as &mut dyn Any).downcast_mut::<TcpStream>() {
      let _ = tcp.set_read_timeout(Some(Duration::from_millis(50)));
    }
    loop {
      log::debug!("Polling for new messages.");
      for notification in agent.poll() {
        if ws.send(Message::Text(notification.into())).is_err() { return; }
      }
      match ws.read() {
        Ok(Message::Text(json)) => {
          log::debug!("Received: {}",json);
          if let Some(result) = agent.process(&json.to_string()) {
            if ws.send(Message::Text(result.into())).is_err() { return; }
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
