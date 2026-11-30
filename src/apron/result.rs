use serde::{Deserialize,Serialize,};
use tiny_http::ReadWrite;
use tungstenite::{Message,WebSocket};

use super::*;

///////////// ApronResult

#[derive(Serialize,Deserialize,Clone,Debug)]
#[serde(rename_all = "snake_case")]
pub struct ApronResult<T: serde::Serialize> {
  pub id:     ApronId,
  pub result: T,
}

impl<T: serde::Serialize + Clone> ApronResult<T> {
  pub fn new(req_id: &ApronId, result: &T) -> Self {
    Self {
      id:     req_id.clone(),
      result: result.clone(),
    }
  }

  pub(crate) fn send(&self, ws: &mut WebSocket<Box<dyn ReadWrite + Send>>) -> Result<(),tungstenite::Error> {
    let json = serde_json::to_string(self).unwrap_or_else(|e| {
      log::error!("Failed to serialize Apron Result: {}", e);
      r#"{"id":"","error":{"code":-32603,"message":"Internal error"}}"#.to_string()
    });
    log::debug!("Sending Result: {}",json);
    ws.send(Message::Text(json.into()))
  }
}
