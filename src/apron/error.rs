use serde::{Deserialize,Serialize,};
use tiny_http::ReadWrite;
use tungstenite::{Message,WebSocket};

use super::*;

///////////// ApronError

#[derive(Serialize,Deserialize,Clone,Debug)]
#[serde(rename_all = "snake_case")]
pub struct ApronError {
  pub id:    ApronId,
  pub error: ApronErrorBody,
}

#[derive(Serialize,Deserialize,Clone,Debug)]
pub struct ApronErrorBody {
  pub code:    ApronErrorCode,
  pub message: String,
}

#[derive(Serialize,Deserialize,Clone,Copy,Debug)]
#[serde(into = "i32",try_from = "i32")]
#[repr(i32)]
pub enum ApronErrorCode {
  ParseError     = -32700,
  InvalidRequest = -32600,
  Unsupported    = -32601,
  InvalidParams  = -32602,
  InternalError  = -32603,
  Denied         = -32001,
  RetryAfter     = -32002,
  TooLarge       = -32003,
}

impl From<ApronErrorCode> for i32 {
  fn from(code: ApronErrorCode) -> Self {
    code as i32
  }
}

impl TryFrom<i32> for ApronErrorCode {
  type Error = String;
  fn try_from(value: i32) -> Result<Self, Self::Error> {
    match value {
      -32700 => Ok(Self::ParseError),
      -32600 => Ok(Self::InvalidRequest),
      -32601 => Ok(Self::Unsupported),
      -32602 => Ok(Self::InvalidParams),
      -32603 => Ok(Self::InternalError),
      -32001 => Ok(Self::Denied),
      -32002 => Ok(Self::RetryAfter),
      -32003 => Ok(Self::TooLarge),
      _ => Err(format!("unknown ApronErrorCode: {}", value)),
    }
  }
}

impl ApronError {
  pub fn new(req_id: &ApronId, code: &ApronErrorCode, message: &String) -> Self {
    Self {
      id: req_id.clone(),
      error: ApronErrorBody {
        code: code.clone(),
        message: message.clone(),
      }
    }
  }

  pub(crate) fn send(&self, ws: &mut WebSocket<Box<dyn ReadWrite + Send>>) -> Result<(),tungstenite::Error> {
    let json = serde_json::to_string(self).unwrap_or_else(|e| {
      log::error!("Failed to serialize ApronError: {}", e);
      r#"{"id":"","error":{"code":-32603,"message":"Internal error"}}"#.to_string()
    });
    log::debug!("Sending Error: {}",json);
    ws.send(Message::Text(json.into()))
  }
}
