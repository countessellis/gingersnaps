use serde::{Deserialize,Serialize};
use std::{
  fmt,
};

use super::*;


///////////// ApronMessage

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
#[serde(rename_all = "snake_case")]
pub struct ApronMessage {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub log_id:     Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub from:       Option<ApronUser>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub message_id: Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub room_id:    Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub reply_to:   Option<BareMessage>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub body:       Option<ApronBody>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub format:     Option<String>,
}

impl ApronMessage {
  pub fn to_log(&mut self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::Message(self.clone()),
    }
  }
}

