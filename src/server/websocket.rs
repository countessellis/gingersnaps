use crossbeam_channel::Sender;
use std::{
  any::Any,
  time::Duration,
};
use tungstenite::{
  Error,
  Message,
  WebSocket,
};

use ellis_std::net::{IoStream,TcpStream};

use super::*;

use crate::apron::ApronAgent;

use crate::protocol::*;

///////////// Server

impl Server {
  pub(crate) fn websocket(ws_id: u64, ws: &mut WebSocket<Box<dyn IoStream>>, path: &String, server: &Sender<ProcessRequest>, chat: &Sender<ProcessRequest>) {
    println!("WebSocket connected on path: {}", path);
    let mut agent: ApronAgent = match ApronAgent::new(ws_id,chat) {
      Ok(agent) => agent,
      Err(err)  => {
        log::error!("{}",err);
        return;
      },
    };
    match agent.server_info() {
      Ok(server_info) => if ws.send(Message::Text(server_info.into())).is_err() { return; },
      Err(_) => { return; },
    }
    if let Some(tcp) = (ws.get_mut() as &mut dyn Any).downcast_mut::<TcpStream>() {
      let _ = tcp.set_read_timeout(Some(Duration::from_millis(10)));
    }
    loop {
      for notification in agent.poll() {
        if ws.send(Message::Text(notification.into())).is_err() { return; }
      }
      match ws.read() {
        Ok(Message::Text(json)) => {
          log::debug!("Received: {}",json);
          if let Some(result) = agent.process(&json.to_string()) {
            for notification in agent.poll() {
              if ws.send(Message::Text(notification.into())).is_err() { return; }
            }
            if ws.send(Message::Text(result.into())).is_err() { return; }
          }
        },
        Ok(Message::Close(_)) | Err(Error::ConnectionClosed) => {
          println!("WebSocket {} disconnected on path: {}",ws_id,path);
          break;
        },
        Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {},
        Err(error) => {
          log::warn!("WebSocket {} read error: {}",ws_id,error);
          break;
        }
        _ => {},
      }
    }
  }
}
