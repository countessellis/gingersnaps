use std::{
  collections::HashMap,
  fs,
  fs::File,
  io::{BufWriter,Write},
};

use crate::collections::Config;

use crate::defaults::*;
use super::*;

///////////// ApronStore

pub struct ApronStore {
  pub path:         String,
  pub users:        ApronUsers,
  pub guests:       ApronGuests,
  pub default_room: ApronId,
  pub rooms:        HashMap<ApronId,(ApronRoom,Vec<ApronFrame>)>,
}

impl ApronStore {
  pub fn new(config: &Config) -> Option<Self> {
    log::info!("Initializing Apron Store...");
    let cache_dir: String = config.get("cache_dir");
    if !cache_dir.is_empty() {
      match fs::create_dir_all(&cache_dir) {
        Ok(()) => log::info!("Created cache directory {} if absent.",cache_dir),
        Err(_) => {
          log::error!("Failed to create cache directory {}.",cache_dir);
          return None;
        },
      }
      let mut rooms: HashMap<ApronId,(ApronRoom,Vec<ApronFrame>)> = HashMap::new();
      let room_id:          String = config.get("default_room");
      let room_title:       String = config.get("default_room_title");
      let room_description: String = config.get("default_room_description");
      if room_id.is_empty() {
        log::error!("Default room id not found.");
        return None;
      }
      let default_room: ApronRoom = ApronRoom {
        room_id:     ApronId::new(room_id),
        title:       if !room_title.is_empty()       { Some(room_title)       } else { None },
        description: if !room_description.is_empty() { Some(room_description) } else { None },
      };
      rooms.insert(default_room.room_id.clone(),(default_room.clone(),Vec::new()));
      Some(Self {
        path:         cache_dir.clone(),
        users:        Default::default(),
        guests:       Default::default(),
        default_room: default_room.room_id.clone(),
        rooms:        rooms,
      })
    } else {
      log::error!("Cache directory not defined in config, Apron Store cannot be initialized.");
      None
    }
  }

  pub fn server_info(&self) -> ApronFrame {
    ApronFrame::Server { apron: APRON_VERSION, auth: APRON_SUPPORTED_AUTH.iter().map(|auth| auth.to_string()).collect(), ping: 30 }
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

  pub fn update_user(&mut self, user: &ApronUser) -> Option<ApronUser> {
    match user.scheme.as_str() {
      "guest" => self.guests.update_guest(&user),
      _       => self.users.update_user(&user),
    }
  }

  pub fn get_room(&self, room_id: &ApronId) -> Option<(ApronRoom,Vec<ApronFrame>)> {
    self.rooms.get(room_id).cloned()
  }

  pub fn create_room(&mut self, title: Option<String>, description: Option<String>) -> ApronId {
    let id: ApronId = ApronId::from_now();
    let room: ApronRoom = ApronRoom {
      room_id:     id.clone(),
      title:       title.clone(),
      description: description.clone(),
    };
    self.rooms.insert(id.clone(),(room,Vec::new()));
    id
  }

  pub fn append_to_room(&mut self, message: &ApronFrame) -> Option<ApronFrame> {
    match message {
      ApronFrame::Message { log_id: _, from, message_id, room_id, reply_to, body, } => {
        if message_id.is_some() {
          log::warn!("Message editing not supported.");
          return None;
        }
        let id: ApronId = ApronId::from_now();
        let room_id: ApronId = match room_id {
          Some(room_id) => if self.rooms.contains_key(room_id) { room_id.clone() } else { return None },
          None => self.default_room.clone(),
        };
        let (_,room_history) = self.rooms.get_mut(&room_id)?;
        let message: ApronFrame = ApronFrame::Message {
          log_id:     Some(id.clone()),
          from:       from.clone(),
          message_id: Some(id.clone()),
          room_id:    Some(room_id.clone()),
          reply_to:   reply_to.clone(),
          body:       body.clone(),
        };
        room_history.push(message.clone());
        if let Err(err) = self.cache_msg(&message) {
          log::error!("Failed to cache message: {}", err);
        } else {
          log::debug!("Message cached successfully.");
        }
        Some(message.clone())
      },
      _ => None,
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
