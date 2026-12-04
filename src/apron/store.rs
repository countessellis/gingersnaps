use crossbeam_channel::Receiver;
use serde_json::Value;
use std::{
  fs,
  fs::File,
  io::{BufWriter,Write},
  thread,
};

use crate::collections::Config;

use crate::defaults::*;
use crate::protocol::*;
use super::*;

///////////// ApronStore

pub struct ApronStore {
  pub path:         String,
  pub server:       ApronFrame,
  pub users:        ApronUsers,
  pub guests:       ApronGuests,
  pub rooms:        ApronRooms,
  pub logstore:     ApronLogStore,
}

impl ApronStore {
  pub fn init(config: &Config, requests: Receiver<ProcessRequest>) -> Result<(),String>{
    log::info!("Initializing Apron Store...");
    let cache_dir: String = config.get("cache_dir");
    if cache_dir.is_empty() {
      log::error!("Cache directory not defined in config, Apron Store cannot be initialized.");
      return Err(format!("Cache directory not defined in config, Apron Store cannot be initialized"));
    }
    match fs::create_dir_all(&cache_dir) {
      Ok(()) => log::info!("Created cache directory {} if absent.",cache_dir),
      Err(_) => {
        log::error!("Failed to create cache directory {}.",cache_dir);
        return Err(format!("Failed to create cache directory {}.",cache_dir));
      },
    }
   let server_frame: ApronFrame = ApronFrame::Server {
      apron:       APRON_VERSION,
      auth:        APRON_SUPPORTED_AUTH.iter().map(|auth| auth.to_string()).collect(),
      title:       { let title: String = config.get("server_title"); if title.is_empty() { None } else { Some(title) } },
      description: { let description: String = config.get("server_description"); if description.is_empty() { None } else { Some(description) } },
      welcome:     { let welcome: String = config.get("server_welcome"); if welcome.is_empty() { None } else { Some(welcome) } },
      ping:        Some(30),
    };
    let mut logstore: ApronLogStore = match ApronLogStore::new(config) {
      Some(logstore) => logstore,
      None => {
        log::error!("Failed to create Log Store, aborting initialization of Apron Store.");
        return Err(format!("Failed to create Log Store, aborting initialization of Apron Store."));
      },
    };
    let rooms: ApronRooms = match logstore.rooms() {
      Some(rooms) => rooms,
      None => {
        log::error!("Failed to discover rooms, aborting initialization of Apron Store.");
        return Err(format!("Failed to discover rooms, aborting initialization of Apron Store."));
      },
    };
    let mut store: Self = Self {
      path:         cache_dir.clone(),
      server:       server_frame,
      users:        logstore.users(),
      guests:       logstore.guests(),
      rooms:        rooms,
      logstore:     logstore,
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
              ProcessArgs::ChatFrame((id,frame)) => match id {
                Some(id) => {
                  match self.append_to_room(&id,&frame) {
                    Ok(reply) => ProcessResponse::ChatResult(reply),
                    Err(err)  => ProcessResponse::ChatError(err),
                  }
                },
                _ => ProcessResponse::Error("Request ID required for message requests to server.".to_string()),
              }
              _ => ProcessResponse::Error("Invalid server arguments.".to_string()),
            }
          },
          "auth" => {
            match request.args {
              ProcessArgs::ChatFrame((id,frame)) => match id {
                Some(id) => {
                  match self.auth(&id,&frame) {
                    Ok(user) => ProcessResponse::ChatUser(user),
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
                Ok(user) => ProcessResponse::ChatUser(user),
                Err(err) => ProcessResponse::Error(err),
              }
              _ => ProcessResponse::Error("Invalid arguments.".to_string()),
            }
          },
          "update_user" => {
            match request.args {
              ProcessArgs::ChatUser((id,user)) => match id {
                Some(id) => match self.update_user(&id,&user) {
                  Ok(user) => ProcessResponse::ChatUser(user),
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
          "poll"  => {
            match request.args {
              ProcessArgs::Text(last) => ProcessResponse::ChatLogs(self.poll(&last)),
              _                       => ProcessResponse::Error("Invalid arguments.".to_string()),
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
  
  pub fn poll(&self, last: &String) -> Vec<ApronLog> {
    self.logstore.poll(last)
  }

  pub fn auth(&mut self, req_id: &ApronId, request: &ApronFrame) -> Result<ApronUser,ApronError> {
    match request {
      ApronFrame::Auth { scheme, .. } => {
        match scheme.as_str() {
          "guest" => {
             match self.guests.new_guest() {
               Some(guest) => {
                 let log_id: ApronId = self.logstore.next();
                 match self.logstore.store(&guest.to_log(&log_id)) {
                   Ok(()) => Ok(guest),
                   Err(_) => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to create user".to_string())),
                 }
               },
               None => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"New guest somehow already exists".to_string())),
             }
          },
          _ => Err(ApronError::new(&req_id,&ApronErrorCode::Unsupported,&"Unsupported auth scheme".to_string())),
        }
      },
      _ => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Something went wrong".to_string())),
    }
  }

  pub fn new_user(&mut self,scheme: &str) -> Result<ApronUser,String> {
    match scheme {
      "guest" => {
        match self.guests.new_guest() {
          Some(guest) => Ok(guest),
          None        => Err(format!("New guest somehow already exists")),
        }
      },
      _ => Err(format!("Unsupported auth scheme {}",scheme)),
    }
  }

  pub fn update_user(&mut self, req_id: &ApronId, user: &ApronUser) -> Result<ApronUser,ApronError> {
    match user.scheme.as_str() {
      "guest" => self.guests.update_guest(req_id,user),
      _       => self.users.update_user(req_id,user),
    }
  }

  pub fn get_room(&self, room_id: &ApronId) -> Option<(ApronRoom,Vec<ApronFrame>)> {
    self.rooms.rooms.get(room_id).cloned()
  }

  pub fn create_room(&mut self, title: Option<String>, description: Option<String>) -> ApronId {
    let id: ApronId = self.logstore.next();
    let room: ApronRoom = ApronRoom {
      room_id:     id.clone(),
      title:       title.clone(),
      description: description.clone(),
    };
    self.rooms.rooms.insert(id.clone(),(room,Vec::new()));
    id
  }

  pub fn append_to_room(&mut self, req_id: &ApronId, message: &ApronFrame) -> Result<ApronResult<Value>,ApronError> {
    match message {
      ApronFrame::Message { log_id: _, from, message_id, room_id, reply_to, body, format, } => {
        if message_id.is_some() {
          return Err(ApronError::new(&req_id,&ApronErrorCode::Unsupported,&"Message editing unsupported".to_string()));
        } else if let Some(body) = body && body.text.is_none() && body.embeds.is_none() {
          return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Body or embeds required".to_string()));
        } else {
          let id: ApronId = self.logstore.next();
          let room_id = room_id.clone().unwrap_or_else(|| self.rooms.default_room.clone());
          let mut message: ApronFrame = ApronFrame::Message {
            log_id:     Some(id.clone()),
            from:       from.clone(),
            message_id: Some(id.clone()),
            room_id:    Some(room_id.clone()),
            reply_to:   reply_to.clone(),
            body:       body.clone(),
            format:     format.clone(),
          };
          match self.logstore.store(&message.to_log(&id)) {
            Ok(()) => {},
            Err(_) => return Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to create user".to_string())),
          }
          match self.rooms.rooms.get_mut(&room_id) {
            Some((_,room_history)) => room_history.push(message.clone()),
            None                 => return Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Room not found".to_string())),
          }
          if let Err(err) = self.cache_msg(&message) {
            log::warn!("Failed to cache message: {}", err);
          } else {
            log::debug!("Message cached successfully.");
          }
          Ok(ApronResult::new(&req_id,&serde_json::json!({ "message_id": id })))
        }
      },
      _ => Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Something went wrong".to_string())),
    }
  }

  pub fn cache_msg(&self, frame: &ApronFrame) -> Result<(),String> {
    match frame {
      ApronFrame::Message { message_id: Some(id), .. } => {
        match File::create(format!("{}/{}.msg",self.path,id)) {
          Ok(file) => {
            let mut writer = BufWriter::new(file);
            match serde_json::to_vec(frame) {
              Ok(bytes) => {
                match writer.write_all(&bytes) {
                  Ok(()) => match writer.flush() {
                    Ok(()) => Ok(()),
                    Err(err) => Err(format!("Failed to flush message to disk: {}", err)),
                  },
                  Err(err) => Err(format!("Failed to write message to disk: {}",err)),
                }
              },
              Err(err) => Err(format!("Failed to serialize frame: {}",err)),
            }
          },
          Err(err) => Err(format!("Failed to open file: {}",err)),
        }
      }
      _ => Err(format!("Only messages can be cached.")),
    }
  }
}
