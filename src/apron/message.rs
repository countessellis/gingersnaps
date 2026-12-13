use serde::{Deserialize,Serialize};

use ellis_std::collections::HashMap;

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
  #[serde(skip_serializing_if = "Option::is_none")]
  pub deleted:    Option<bool>,
}

impl ApronMessage {
  pub fn to_log(&self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::Message(self.clone()),
    }
  }
}

///////////// ApronMessages

#[derive(Clone,Debug)]
pub struct ApronMessages {
  pub messages: HashMap<ApronId,ApronMessage>,
}

impl Default for ApronMessages {
  fn default() -> Self {
     Self { messages: HashMap::new() }
  }
}

impl ApronMessages {
  pub fn push(&mut self, message: &ApronMessage) {
    if let Some(ref message_id) = message.message_id {
      self.messages.insert(message_id.clone(),message.clone());
    }
  }

  pub fn get(&self, message_id: &ApronId) -> Option<ApronMessage> {
    self.messages.get(message_id).cloned()
  }

  pub fn remove(&mut self, message_id: &ApronId) {
    self.messages.remove(message_id);
  }
}
