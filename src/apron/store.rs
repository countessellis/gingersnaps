use crossbeam_channel::Receiver;
use serde_json::Value;
use std::{
  collections::HashMap,
  fs,
  thread,
};

use ellis_std::collections::Config;

use crate::defaults::*;
use crate::protocol::*;
use super::*;

///////////// ApronStore

pub struct ApronStore {
  pub path:         String,
  pub server:       ApronFrame,
  pub users:        ApronUsers,
  pub logstore:     ApronLogStore,
  pub requests:     HashMap<(ApronId,ApronId),(ApronId,ApronMessage)>,
}

impl ApronStore {
  pub fn init(config: &Config, requests: Receiver<ProcessRequest>) -> Result<(),String>{
    log::info!("Initializing Apron Store...");
    let cache_dir: String = config.get("cache_dir");
    if cache_dir.is_empty() {
      log::error!("Cache directory not defined in config, Apron Store cannot be initialized.");
      return Err(format!("Cache directory not defined in config, Apron Store cannot be initialized"));
    }
    if matches!(config.get("clean_cache").trim().to_ascii_lowercase().as_str(),"true"|"1"|"yes"|"on") {
      log::info!("Cleaning old cache.");
      if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
          let entry_path = entry.path();
          if let Ok(file_type) = entry.file_type() {
            if file_type.is_dir() {
              let _ = fs::remove_dir_all(&entry_path);
            } else {
              let _ = fs::remove_file(&entry_path);
            }
          }
        }
      }
    }
    match fs::create_dir_all(&cache_dir) {
      Ok(()) => log::info!("Created cache directory {} if absent.",cache_dir),
      Err(_) => {
        log::error!("Failed to create cache directory {}.",cache_dir);
        return Err(format!("Failed to create cache directory {}.",cache_dir));
      },
    }
    let server_frame: ApronFrame = ApronFrame::Server {
      apron:        APRON_VERSION,
      auth:         APRON_SUPPORTED_AUTH.iter().map(|auth| auth.to_string()).collect(),
      signup:       Some(APRON_SUPPORTED_SIGNUP.iter().map(|signup| signup.to_string()).collect()),
      title:        { let title: String = config.get("server_title"); if title.is_empty() { None } else { Some(title) } },
      description:  { let description: String = config.get("server_description"); if description.is_empty() { None } else { Some(description) } },
      capabilities: Some(DEFAULT_APRON_CAPABILITIES.iter().map(|capability| capability.to_string()).collect()),
      welcome:      { let welcome: String = config.get("server_welcome"); if welcome.is_empty() { None } else { Some(welcome) } },
      ping:         Some(30),
    };
    let mut logstore: ApronLogStore = match ApronLogStore::new(config) {
      Some(logstore) => logstore,
      None => {
        log::error!("Failed to create Log Store, aborting initialization of Apron Store.");
        return Err(format!("Failed to create Log Store, aborting initialization of Apron Store."));
      },
    };
    let mut store: Self = Self {
      path:         cache_dir.clone(),
      server:       server_frame,
      users:        logstore.users(),
      logstore:     logstore,
      requests:     HashMap::new(),
    };
    thread::spawn({
      let requests = requests.clone();
      move || {
        store.engine(requests);
      }
    });
    Ok(())
  }

  fn engine(&mut self, requests: Receiver<ProcessRequest>) {
    loop {
      let mut exit: bool = false;
      for request in requests.try_iter() {
        let response: ProcessResponse = match request.command.as_str() {
          "server_info" => ProcessResponse::ChatFrame(self.server.clone()),
          "message" => {
            match request.args {
              ProcessArgs::ChatMessage((id,user,message)) => match id {
                Some(id) => {
                  match self.append_to_room(&id,&user,&message) {
                    Ok(reply) => ProcessResponse::ChatResult(reply),
                    Err(err)  => ProcessResponse::ChatError(err),
                  }
                },
                _ => ProcessResponse::Error("Request ID required for message requests to server.".to_string()),
              }
              _ => ProcessResponse::Error("Invalid server arguments.".to_string()),
            }
          },
          "last" => ProcessResponse::ChatId(ApronId::new(self.logstore.last())),
          "auth" => {
            match request.args {
              ProcessArgs::ChatFrame((id,frame)) => match id {
                Some(id) => {
                  match self.auth(&id,&frame) {
                    Ok((user,token)) => ProcessResponse::ChatUser((user,token)),
                    Err(err) => ProcessResponse::ChatError(err),
                  }
                },
                _ => ProcessResponse::Error("Request ID required for auth requests to server.".to_string()),
              }
              _ => ProcessResponse::Error("Invalid server arguments.".to_string()),
            }
          },
          "new_user" => {
            match request.args {
              ProcessArgs::Text(scheme) => match self.new_user(&scheme) {
                Ok((user,token)) => ProcessResponse::ChatUser((user,token)),
                Err(err) => ProcessResponse::Error(err),
              }
              _ => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "update_user" => {
            match request.args {
              ProcessArgs::ChatUser((id,user)) => match id {
                Some(id) => match self.update_user(&id,&user) {
                  Ok(user) => ProcessResponse::ChatUser((user,None)),
                  Err(err) => ProcessResponse::ChatError(err),
                },
                _ => ProcessResponse::Error("Request ID required for update_user requests to server.".to_string()),
              }
              _ => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "create_room" => {
            match request.args {
              ProcessArgs::None => ProcessResponse::ChatId(self.create_room(None,None)),
              _                => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "get_room" => {
            match request.args {
              ProcessArgs::ChatId(room) => {
                match self.get_room(&room) {
                  Some(room) => ProcessResponse::ChatRoom(room),
                  None       => ProcessResponse::None,
                }
              },
              _ => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "history"|"poll"  => {
            match request.args {
              ProcessArgs::ChatId(last) => ProcessResponse::ChatLogs(self.poll(&last)),
              ProcessArgs::ChatFrame((_,ApronFrame::History { room_id, after, before, limit } )) => ProcessResponse::ChatHistory(self.logstore.history(&room_id,&after,&before,&limit)),
              _ => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "exit" => {
            exit = true;
            ProcessResponse::Exit
          },
          _ => {
            log::error!("Received invalid server command: {}",request.command);
            ProcessResponse::Error(format!("Received invalid server command: {}",request.command))
          },
        };
        if request.sender.send(response).is_err() {
          log::error!("Failed to send response for {} operation.",request.command);
        }
        if exit { return; }
      }
    }
  }
  
  pub fn poll(&self, last: &ApronId) -> Vec<ApronLog> {
    self.logstore.poll(last)
  }

  pub fn auth(&mut self, req_id: &ApronId, request: &ApronFrame) -> Result<(ApronUser,Option<ApronToken>),ApronError> {
    match request {
      ApronFrame::Auth { scheme, token, .. } => {
        match scheme.as_str() {
          "guest" => {
             match self.users.new_guest() {
               Some((guest,token)) => {
                 let user_log_id: ApronId = self.logstore.next();
                 let token_log_id: ApronId = self.logstore.next();
                 if self.logstore.store(&guest.to_log(&user_log_id)).is_ok() && self.logstore.store(&token.to_log(&token_log_id)).is_ok() {
                   log::debug!("Stored new user ({}) and new token ({}) to log.",user_log_id,token_log_id);
                   Ok((guest,Some(token)))
                 } else {
                   Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to create user".to_string()))
                 }
               },
               None => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"New guest somehow already exists".to_string())),
             }
          },
          "token" => match self.users.verify_token(&token) {
            Some(user) => Ok((user,None)),
            None => Err(ApronError::new(&req_id,&ApronErrorCode::Denied,&"Please authenticate before sending".to_string())),
          },
          _ => Err(ApronError::new(&req_id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string())),
        }
      },
      _ => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Something went wrong".to_string())),
    }
  }

  pub fn new_user(&mut self,scheme: &str) -> Result<(ApronUser,Option<ApronToken>),String> {
    match scheme {
      "guest" => {
        match self.users.new_guest() {
          Some((guest,token)) => Ok((guest,Some(token))),
          None        => Err(format!("New guest somehow already exists")),
        }
      },
      _ => Err(format!("Unsupported auth scheme {}",scheme)),
    }
  }

  pub fn update_user(&mut self, req_id: &ApronId, user: &ApronUser) -> Result<ApronUser,ApronError> {
    self.users.update_user(req_id,user)
  }

  pub fn get_room(&self, room_id: &ApronId) -> Option<(ApronRoom,ApronMessages)> {
    self.logstore.rooms.rooms.get(room_id).cloned()
  }

  pub fn create_room(&mut self, title: Option<String>, description: Option<String>) -> ApronId {
    let id: ApronId = self.logstore.next();
    let room: ApronRoom = self.logstore.rooms.create_room(&id.clone(),&Some(id.clone()),title,description);
    let _ = self.logstore.store(&room.to_log(&id));
    id
  }

  pub fn append_to_room(&mut self, req_id: &ApronId, from: &ApronUser, req_message: &ApronMessage) -> Result<ApronResult<Value>,ApronError> {
    if let Some((message_id,payload)) = self.requests.get(&(from.user_id.clone(),req_id.clone())) {
      if payload != req_message {
        return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Reused request id".to_string()));
      } else {
        Ok(ApronResult::new(&req_id,&serde_json::json!({ "message_id": message_id })))
      }
    } else if let Some(body) = &req_message.body && body.text.as_deref().unwrap_or("").is_empty() && body.embeds.as_deref().unwrap_or(&[]).is_empty() {
      return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Text or embeds required".to_string()));
    } else if req_message.message_id.is_none() && req_message.deleted.is_some() {
      return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Deleted can't be set on message creation".to_string()));
    } else if let Some(ref reply_to) = req_message.reply_to && !self.logstore.contains_message(&reply_to.message_id) {
      return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Reply to message that doesn't exist".to_string()));
    } else if let Some(message_id) = req_message.message_id.clone() {
      match self.logstore.update_message(req_id,from,req_message) {
        Ok(_) => Ok(ApronResult::new(&req_id,&serde_json::json!({ "message_id": message_id }))),
        Err(err)    => Err(err),
      }
    } else {
      let id: ApronId = self.logstore.next();
      let room_id = req_message.room_id.clone().unwrap_or_else(|| self.logstore.rooms.default_room.clone());
      let new_message: ApronMessage = ApronMessage {
        log_id:     Some(id.clone()),
        from:       Some(from.clone()),
        message_id: Some(id.clone()),
        room_id:    Some(room_id.clone()),
        reply_to:   req_message.reply_to.clone(),
        body:       req_message.body.clone(),
        format:     req_message.format.clone(),
        deleted:    None,
      };
      match self.logstore.rooms.append_message(&req_id,&room_id,&new_message) {
        Ok(())   => {},
        Err(err) => return Err(err),
      }
      match self.logstore.store(&new_message.to_log(&id)) {
        Ok(()) => {},
        Err(_) => return Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to create user".to_string())),
      }
      self.requests.insert((from.user_id.clone(),req_id.clone()),(id.clone(),req_message.clone()));
      Ok(ApronResult::new(&req_id,&serde_json::json!({ "message_id": id })))
    }
  }
}
