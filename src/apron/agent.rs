use crossbeam_channel::Sender;

use super::protocol::*;
use super::*;

///////////// ApronAgent

pub struct ApronAgent {
  pub conn_id: u64,
  pub last:    ApronId,
  pub you:     Option<ApronUser>,
  pub chat:    Sender<SubsystemRequest>,
}

impl ApronAgent {
  pub fn new(conn_id: u64, chat: &Sender<SubsystemRequest>) -> Result<Self,String> {
    let last: ApronId = Self::sequence(chat).unwrap_or(ApronId::new(0.to_string()));
    Ok(Self {
      conn_id: conn_id,
      last:    last,
      you:     None,
      chat:    chat.clone(),
    })
  }

  pub fn process(&mut self, json: &String) -> Option<String> {
    let Ok(wire) = serde_json::from_str::<WireFrame>(&json) else {
      log::warn!("Invalid ApronFrame JSON: {}",json);
      return None;
    };
    let id = wire.id.clone();
    let mut frame = wire.into_frame();
    log::debug!("Received Frame: {:?}",frame);
    match frame {
      ApronFrame::Auth    { .. } => self.auth(&id,&frame),
      ApronFrame::History { .. } => self.history(&id,&frame),
      ApronFrame::Me      { .. } => self.me(&id,&frame),
      ApronFrame::Message { .. } => self.message(&id,&mut frame),
      ApronFrame::Ping    {}     => Some(ApronFrame::Pong.to_notification()),
      _ => {
        if let Some(id) = id {
          if self.you.is_none() {
            Some(ApronError::new(&id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string()).to_string())
          } else {
            Some(ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported method".to_string()).to_string())
          }
        } else { None }
      },
    }
  }

  pub fn server_info(&mut self) -> Result<String,String> {
    log::debug!("Requesting server info from Apron.");
    match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::ServerInfo) {
      Ok(response) => {
        match response {
          ApronResponse::ChatFrame(server_frame) => {
            log::debug!("Received server frame from Apron: {:?} (notice: {})",server_frame,server_frame.to_notification());
            Ok(server_frame.to_notification())
          },
          ApronResponse::Error(err) => Err(format!("Failed to get server frame: {}",err)),
          _ => Err(format!("Unexpected response from apron, wrong message type!")),
        }
      },
      Err(err) => Err(format!("Failed to receive response from apron: {}",err)),
    }
  }

  pub fn sequence(chat: &Sender<SubsystemRequest>) -> Option<ApronId> {
    log::debug!("Requesting sequence from Apron.");
    match SubsystemRequest::send::<ApronOperation,ApronResponse>(chat,ApronOperation::GetLast) {
      Ok(response) => {
        match response {
          ApronResponse::ChatId(sequence) => {
            log::debug!("Received sequence from Apron: {}.",sequence);
            Some(sequence)
          },
          _ => None
        }
      },
      Err(_) => None,
    }
  }

  pub fn poll(&mut self) -> Vec<String> {
    if self.you.is_none() { return Vec::new() }
    let last: u64 = self.last.to_time().unwrap_or(0);
    match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::Poll { last: self.last.clone() } ) {
      Ok(response) => {
        match response {
          ApronResponse::ChatLogs(logs) => {
            let mut notifications: Vec<String> = Vec::new();
            for entry in logs {
              match entry.payload {
                ApronLogPayload::Message(message) => {
                  if let Some(ref log_id) = message.log_id && let Some(id) = log_id.to_time() && last < id { self.last = log_id.clone() }
                  notifications.push(ApronFrame::Message(message.clone()).to_notification());
                },
                ApronLogPayload::User(user) => {
                  if let Some(id) = entry.log_id.to_time() && last < id { self.last = entry.log_id.clone() }
                  if let Some(ref you) = self.you && user.user_id == you.user_id {
                    notifications.push(ApronFrame::User { new: None, you: Some(user.clone()) }.to_notification());
                  } else {
                    notifications.push(ApronFrame::User { new: Some(user.clone()), you: None }.to_notification());
                  }
                },
                _ => {},
              }
            }
            return notifications;
          },
          _ => {
            log::error!("Failed to poll for new logs.");
            return Vec::new();
          }
        }
      },
      Err(err) => {
        log::error!("Failed to receive response from apron: {}",err);
        Vec::new()
      },
    }
  }

  pub fn history(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      log::debug!("Processing history request.");
      match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::History { id: Some(id.clone()), history: frame.clone() } ) {
        Ok(response) => {
          match response {
            ApronResponse::ChatHistory(history) => {
              log::debug!("History contains {} rooms and {} messages.",history.rooms.len(),history.messages.len());
              log::debug!("History: {}",history.to_result(&id).to_string());
              Some(history.to_result(&id).to_string())
            },
            _ => {
              log::error!("Failed to get history.");
              None
            }
          }
        },
        Err(err) => {
          log::error!("Failed to receive response from apron: {}",err);
          None
        },
      }
    } else { None }
  }

  pub fn auth(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      log::debug!("Processing auth request.");
      match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::Auth { id: Some(id.clone()), auth: frame.clone() } ) {
        Ok(response) => {
          match response {
            ApronResponse::ChatUser((user,token)) => {
              self.you = Some(user.clone());
              Some(user.to_result(&id,&token).to_string())
            },
            ApronResponse::ChatError(err) => Some(err.to_string()),
            _ => Some(ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string()).to_string()),
          }
        },
        Err(err) => {
          log::error!("Failed to receive response from apron: {}",err);
          None
        },
      }
    } else { None }
  }

  pub fn me(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      log::debug!("Processing me request.");
      match frame {
        ApronFrame::Me { name, avatar } => {
          if let Some(mut user) = self.you.clone() {
            if let Some(name)   = name { user.name = Some(name.clone()) }
            if let Some(avatar) = avatar { user.avatar = Some(avatar.clone()) }
            match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::UpdateMe { id: Some(id.clone()), me: user.clone() } ) {
              Ok(response) => {
                match response {
                  ApronResponse::ChatUser((user,token)) => {
                    self.you = Some(user.clone());
                    Some(user.to_result(&id,&token).to_string())
                  },
                  ApronResponse::ChatResult(reply) => Some(reply.to_string()),
                  ApronResponse::ChatError(err) => Some(err.to_string()),
                  _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).to_string()),
                }
              },
              Err(err) => {
                log::error!("Failed to receive response from apron: {}",err);
                None
              },
            }
          } else {
            Some(ApronError::new(&id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string()).to_string())
          }
        },
        _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).to_string()),
      }
    } else { None }
  }

  pub fn message(&mut self, id: &Option<ApronId>, frame: &mut ApronFrame) -> Option<String> {
    if let Some(id) = id {
      match frame.clone() {
        ApronFrame::Message(message) => {
          let Some(ref you) = self.you else {
            return Some(ApronError::new(&id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string()).to_string());
          };
          if let Some(ref body) = message.body && body.text.is_none() && body.embeds.is_none() {
            Some(ApronError::new(&id,&ApronErrorCode::InvalidParams,&"Body or embeds required".to_string()).to_string())
          } else {
            match SubsystemRequest::send::<ApronOperation,ApronResponse>(&self.chat,ApronOperation::SendMessage { id: Some(id.clone()), from: you.clone(), message: message } ) {
              Ok(response) => {
                match response {
                  ApronResponse::ChatResult(reply) => Some(reply.to_string()),
                  ApronResponse::ChatError(err) => Some(err.to_string()),
                  _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to store message".to_string()).to_string()),
                }
              },
              Err(err) => {
                log::error!("Failed to receive response from apron: {}",err);
                None
              },
            }
          }
        },
        _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).to_string()),
      }
    } else { None }
  }
}
