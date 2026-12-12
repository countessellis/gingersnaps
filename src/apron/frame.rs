use serde::{Deserialize,Serialize};
use std::{
  fmt,
};

use super::*;


///////////// ApronFrame

#[derive(Serialize,Deserialize,Clone,Debug)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum ApronFrame {
  Auth {
    scheme:    String,
    #[serde(skip_serializing_if = "Option::is_none")]
    token:     Option<String>,
  },
  History {
    #[serde(skip_serializing_if = "Option::is_none")]
    room_id: Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after:   Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    before:  Option<ApronId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit:   Option<u64>,
  },
  Me {
    #[serde(skip_serializing_if = "Option::is_none")]
    name:      Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    avatar:    Option<String>,
  },
  Message(ApronMessage),
  Ping {},
  Pong,
  Server {
    apron:        u64,
    auth:         Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signup:       Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title:        Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description:  Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capabilities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    welcome:      Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ping:         Option<u64>,
  },
  Status {
    text: String,
  },
  User {
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<ApronUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    you: Option<ApronUser>,
  },
  #[serde(other)]
  Unknown,
}

impl fmt::Display for ApronFrame {
  fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    match self {
      Self::Auth        { .. } => write!(f,"auth"),
      Self::Me          { .. } => write!(f,"me"),
      Self::History     { .. } => write!(f,"history"),
      Self::Message     { .. } => write!(f,"message"),
      Self::Ping        { .. } => write!(f,"ping"),
      Self::Pong        { .. } => write!(f,"pong"),
      Self::Server      { .. } => write!(f,"server"),
      Self::Status      { .. } => write!(f,"status"),
      Self::User        { .. } => write!(f,"user"),
      Self::Unknown     { .. } => write!(f,"unknown"),
    }
  }
}

impl ApronFrame {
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

#[derive(Serialize,Deserialize,Clone,Debug)]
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

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
pub struct BareMessage {
  pub message_id: ApronId,
}
