use crossbeam_channel::{unbounded,Sender};

use crate::protocol::*;
use super::*;

///////////// ApronAgent

pub struct ApronAgent {
  pub conn_id: u64,
  pub last:    ApronId,
  pub you:     Option<ApronUser>,
  pub chat:    Sender<ProcessRequest>,
}

impl ApronAgent {
  pub fn new(conn_id: u64, chat: &Sender<ProcessRequest>) -> Result<Self,String> {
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
    let (tx,rx) = unbounded::<ProcessResponse>();
    let server_info = ProcessRequest {
      command: "server_info".to_string(),
      args: ProcessArgs::None,
      sender: tx,
    };
    log::debug!("Requesting server info from Apron.");
    match self.chat.send(server_info) {
      Ok(_) => {},
      Err(err) =>  return Err(format!("Failed to send request to Apron: {}",err)),
    }
    match rx.recv() {
      Ok(ProcessResponse::ChatFrame(server_frame)) => {
        log::debug!("Received server frame from Apron: {:?} (notice: {})",server_frame,server_frame.to_notification());
        Ok(server_frame.to_notification())
      },
      Err(err) => Err(format!("Failed to receive response from Apron: {}",err)),
      _ => Err(format!("Receive unexpected response from Apron.")),
    }
  }

  pub fn sequence(chat: &Sender<ProcessRequest>) -> Option<ApronId> {
    let (tx,rx) = unbounded::<ProcessResponse>();
    let server_info = ProcessRequest {
      command: "last".to_string(),
      args: ProcessArgs::None,
      sender: tx,
    };
    log::debug!("Requesting sequence from Apron.");
    match chat.send(server_info) {
      Ok(_) => {},
      Err(_) =>  return None,
    }
    match rx.recv() {
      Ok(ProcessResponse::ChatId(sequence)) => {
        log::debug!("Received sequence from Apron: {}.",sequence);
        Some(sequence)
      },
      _ => None,
    }
  }

  pub fn poll(&mut self) -> Vec<String> {
    if self.you.is_none() { return Vec::new() }
    let last: u64 = self.last.to_time().unwrap_or(0);
    let (tx,rx) = unbounded::<ProcessResponse>();
    let poll = ProcessRequest {
      command: "poll".to_string(),
      args: ProcessArgs::ChatId(self.last.clone()),
      sender: tx,
    };
    if self.chat.send(poll).is_err() { return Vec::new(); }
    match rx.recv() {
      Ok(ProcessResponse::ChatLogs(logs)) => {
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
  }

  pub fn history(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      log::debug!("Processing history request.");
      let (tx,rx) = unbounded::<ProcessResponse>();
      let history = ProcessRequest {
        command: "history".to_string(),
        args: ProcessArgs::ChatFrame((Some(id.clone()),frame.clone())),
        sender: tx,
      };
      if self.chat.send(history).is_err() { return None; }
      match rx.recv() {
        Ok(ProcessResponse::ChatHistory(history)) => {
          log::debug!("History contains {} rooms and {} messages.",history.rooms.len(),history.messages.len());
          log::debug!("History: {}",history.to_result(&id).to_string());
          Some(history.to_result(&id).to_string())
        },
        _ => {
          log::error!("Failed to poll for new logs.");
          None
        }
      }
    } else { None }
  }

  pub fn auth(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      let (tx,rx) = unbounded::<ProcessResponse>();
      let auth = ProcessRequest {
        command: "auth".to_string(),
        args: ProcessArgs::ChatFrame((Some(id.clone()),frame.clone())),
        sender: tx,
      };
      if self.chat.send(auth).is_err() { return Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to process authentication request".to_string()).to_string()) }
      match rx.recv() {
        Ok(ProcessResponse::ChatUser((user,token))) => {
          self.you = Some(user.clone());
          Some(user.to_result(&id,&token).to_string())
        },
        Ok(ProcessResponse::ChatError(err)) => Some(err.to_string()),
        _ => Some(ApronError::new(&id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string()).to_string()),
      }
    } else { None }
  }

  pub fn me(&mut self, id: &Option<ApronId>, frame: &ApronFrame) -> Option<String> {
    if let Some(id) = id {
      match frame {
        ApronFrame::Me { name, avatar } => {
          if let Some(mut user) = self.you.clone() {
            if let Some(name)   = name { user.name = Some(name.clone()) }
            if let Some(avatar) = avatar { user.avatar = Some(avatar.clone()) }
            let (tx,rx) = unbounded::<ProcessResponse>();
            let update_user = ProcessRequest {
              command: "update_user".to_string(),
              args: ProcessArgs::ChatUser((Some(id.clone()),user)),
              sender: tx,
            };
            if self.chat.send(update_user).is_err() { return Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to process authentication request".to_string()).to_string()) }
            match rx.recv() {
              Ok(ProcessResponse::ChatUser((user,token))) => {
                self.you = Some(user.clone());
                Some(user.to_result(&id,&token).to_string())
              },
              Ok(ProcessResponse::ChatResult(reply)) => Some(reply.to_string()),
              Ok(ProcessResponse::ChatError(err)) => Some(err.to_string()),
              _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).to_string()),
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
          } else if message.message_id.is_some() {
            Some(ApronError::new(&id,&ApronErrorCode::Unsupported,&"Message editing unsupported".to_string()).to_string())
          } else {
            let (tx,rx) = unbounded::<ProcessResponse>();
            let message = ProcessRequest {
              command: "message".to_string(),
              args: ProcessArgs::ChatMessage((Some(id.clone()),you.clone(),message.clone())),
              sender: tx,
            };
            if self.chat.send(message).is_err() { return Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to process message".to_string()).to_string()) }
            match rx.recv() {
              Ok(ProcessResponse::ChatResult(reply)) => Some(reply.to_string()),
              Ok(ProcessResponse::ChatError(err)) => Some(err.to_string()),
              _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to store message".to_string()).to_string()),
            }
          }
        },
        _ => Some(ApronError::new(&id,&ApronErrorCode::InternalError,&"Failed to update you".to_string()).to_string()),
      }
    } else { None }
  }
}
