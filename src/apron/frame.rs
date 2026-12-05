use serde::{Deserialize,Serialize};
use std::{
  fmt,
};
use tiny_http::ReadWrite;
use tungstenite::{Message,WebSocket};

use super::*;


///////////// ApronFrame

#[derive(Serialize,Deserialize,Clone,Debug)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum ApronFrame {
  Auth {
    scheme:    String,
  },
  AuthResult {
    you:       ApronUser,
  },
  History {
    room_id: Option<ApronId>,
    after:   Option<String>,
    before:  Option<String>,
    limit:   Option<u64>,
  },
  Me {
    #[serde(skip_serializing_if = "Option::is_none")]
    name:      Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    avatar:    Option<String>,
  },
  Message {
    #[serde(skip_serializing_if = "Option::is_none")]
    log_id:     Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from:       Option<ApronUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message_id: Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    room_id:    Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to:   Option<BareMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body:       Option<ApronBody>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format:     Option<String>,
  },
  Ping {},
  Pong,
  Send {
    body:      String,
  },
  Server {
    apron:       u64,
    auth:        Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title:       Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    welcome:     Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ping:        Option<u64>,
  },
  Status {
    text:     String,
  },
  #[serde(other)]
  Unknown,
}

impl fmt::Display for ApronFrame {
  fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    match self {
      Self::Auth        { .. } => write!(f,"auth"),
      Self::AuthResult  { .. } => write!(f,"auth result"),
      Self::Me          { .. } => write!(f,"me"),
      Self::History     { .. } => write!(f,"history"),
      Self::Message     { .. } => write!(f,"message"),
      Self::Ping        { .. } => write!(f,"ping"),
      Self::Pong        { .. } => write!(f,"pong"),
      Self::Send        { .. } => write!(f,"send"),
      Self::Server      { .. } => write!(f,"server"),
      Self::Status      { .. } => write!(f,"status"),
      Self::Unknown     { .. } => write!(f,"unknown"),
    }
  }
}

impl ApronFrame {
  pub fn notify(&self, ws: &mut WebSocket<Box<dyn ReadWrite + Send>>) -> Result<(),tungstenite::Error> {
    let json = serde_json::to_string(self).unwrap_or_else(|e| {
      log::error!("Failed to serialize Apron Notification: {}", e);
      r#"{"id":"","error":{"code":-32603,"message":"Internal error"}}"#.to_string()
    });
    log::debug!("Sending Notification: {}",json);
    ws.send(Message::Text(json.into()))
  }

  pub fn to_notification(&self) -> String {
    serde_json::to_string(self).unwrap_or_else(|e| {
      log::error!("Failed to serialize Apron Notification: {}", e);
      r#"{"id":"","error":{"code":-32603,"message":"Internal error"}}"#.to_string()
    })
  }

  pub fn to_log(&mut self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::Frame(self.clone()),
    }
  }
}

///////////// WireFrame

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WireFrame {
  #[serde(default)]
  pub id:     Option<ApronId>,
  pub method: String,
  #[serde(default)]
  pub params:  serde_json::Value,
}

impl WireFrame {
  pub fn into_frame(self) -> ApronFrame {
    let params = if self.params.is_null() {
      serde_json::json!({})
    } else {
      self.params
    };
    serde_json::from_value(serde_json::json!({ "method": self.method, "params": params })).unwrap_or(ApronFrame::Unknown)
  }
}

///////////// BareMessage

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BareMessage {
  pub message_id: ApronId,
}
