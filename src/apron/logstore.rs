use chrono::Utc;
use serde::{Deserialize,Serialize};
use std::{
  collections::HashMap,
  fs::{self,File},
  io::{BufReader,BufWriter,Write},
};

use crate::collections::{Config,Sequence};

use crate::defaults::*;

use super::*;

///////////// ApronLogStore

#[derive(Clone,Debug)]
pub struct ApronLogStore {
  pub sequence: Sequence,
  pub config:   Config,
  pub path:     String,
  pub logs:     Vec<ApronLog>,
}

impl ApronLogStore {
  pub fn new(config: &Config) -> Option<Self> {
    log::info!("Initializing Apron Log Store...");
    let mut cache_dir: String = config.get("cache_dir");
    if !cache_dir.is_empty() {
      cache_dir = format!("{}/{}",cache_dir,DEFAULT_APRON_LOG_DIR);
      match fs::create_dir_all(&cache_dir) {
        Ok(()) => log::info!("Created cache directory {} if absent.",cache_dir),
        Err(_) => {
          log::error!("Failed to create cache directory {}.",cache_dir);
          return None;
        },
      }
      Self::load_logs(&config,&cache_dir)
    } else {
      log::error!("Cache directory not defined in config, Apron Store cannot be initialized.");
      None
    }
  }

  pub fn poll(&self, last: &String) -> Vec<ApronLog> {
    let last = match last.parse::<u64>() {
      Ok(last) => last,
      Err(_) => return Vec::new(),
    };
    let mut frames = Vec::new();
    for entry in &self.logs {
      if let (Ok(id),ApronLogPayload::Frame(_frame)) = (entry.log_id.parse::<u64>(), &entry.payload) {
        if id >= last {
          frames.push(entry.clone());
        }
      }
    }
    let oldest = frames.first().map_or("none",|entry| &entry.log_id);
    let newest = frames.last().map_or("none",|entry| &entry.log_id);
    log::debug!("Poll request, returning {} messages newer than {}, oldest: {}, newest: {}.",frames.len(),last,oldest,newest);
    frames
  }

  pub fn guests(&mut self) -> ApronGuests {
    log::info!("Restoring guests from Log Store.");
    let mut guests: ApronGuests = Default::default();
    for entry in &self.logs {
      if let ApronLogPayload::User(user) = &entry.payload && user.scheme == "guest".to_string() {
        guests.add_guest(user.clone());
      }
    }
    log::info!("Restored {} guests from Log Store.",guests.len());
    guests
  }

  pub fn users(&mut self) -> ApronUsers {
    log::info!("Restoring users from Log Store.");
    let mut users: ApronUsers = Default::default();
    for entry in &self.logs {
      if let ApronLogPayload::User(user) = &entry.payload && user.scheme != "guest".to_string() {
        users.add_user(user.clone());
      }
    }
    log::info!("Restored {} users from Log Store.",users.len());
    users
  }

  pub fn rooms(&mut self) -> Option<ApronRooms> {
    log::info!("Restoring rooms from Log Store.");
    let mut rooms: HashMap<ApronId,(ApronRoom,Vec<ApronFrame>)> = HashMap::new();
    for entry in &self.logs {
      if let ApronLogPayload::Room(room) = &entry.payload {
        rooms.insert(room.room_id.clone(),(room.clone(),Vec::new()));
      }
    }
    let default_room: ApronId = match rooms.keys().filter_map(|id| match id.parse::<u64>() { Ok(timestamp) => Some((timestamp,id)), Err(_) => None }).min_by_key(|(timestamp,_)| *timestamp).map(|(_,id)| id.clone()) {
      Some(default_room) => default_room,
      None => {
        let room_title:       String = self.config.get("default_room_title");
        let room_description: String = self.config.get("default_room_description");
        let id: ApronId = self.next();
        let default_room: ApronRoom = ApronRoom {
          room_id:     id.clone(),
          title:       if !room_title.is_empty()       { Some(room_title)       } else { None },
          description: if !room_description.is_empty() { Some(room_description) } else { None },
        };
        rooms.insert(default_room.room_id.clone(),(default_room.clone(),Vec::new()));
        if self.store(&default_room.to_log(&id)).is_err() { return None }
        default_room.room_id
      },
    };
    for entry in &self.logs {
      if let ApronLogPayload::Frame(frame) = &entry.payload {
        if let ApronFrame::Message { room_id, .. } = frame {
          let target_room = room_id.as_ref().unwrap_or(&default_room);
          if let Some((_,history)) = rooms.get_mut(target_room) {
            history.push(frame.clone());
          }
        }
      }
    }
    log::info!("Restored {} rooms from Log Store.",rooms.len());
    Some(ApronRooms {
      default_room: default_room,
      rooms:        rooms,
    })
  }

  pub fn next(&mut self) -> ApronId {
    let id: u64 = Utc::now().timestamp_millis() as u64;
    ApronId::new((if id <= *self.sequence { self.sequence.next() } else { self.sequence.sequence = id; id }).to_string())
  }

  pub fn store(&mut self, entry: &ApronLog) -> Result<(),String> {
    let id = entry.log_id.parse::<u64>().unwrap_or(0);
    let idx = match self.logs.binary_search_by_key(&id, |entry| entry.log_id.parse::<u64>().unwrap_or(0)) {
      Ok(pos)  => pos + 1,
      Err(pos) => pos,
    };
    self.logs.insert(idx, entry.clone());
    match File::create(format!("{}/{}.log",self.path,entry.log_id)) {
      Ok(file) => {
        let mut writer = BufWriter::new(file);
        match serde_json::to_vec(entry) {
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

  pub fn load_logs(config: &Config, path: &String) -> Option<ApronLogStore> {
    let mut sequence: Sequence = Default::default();
    let files = match fs::read_dir(path) {
      Ok(files) => files,
      Err(err)  => {
        log::error!("Failed to read directory {}: {}",path,err);
        return None;
      },
    };
    let mut logs: Vec<ApronLog> = Vec::new();
    for file_path in files {
      let file_path = match file_path {
        Ok(file_path) => file_path,
        Err(err)      => {
          log::warn!("Failed to read directory entry: {}",err);
          continue;
        }
      };
      let file_path = file_path.path();
      if file_path.extension().and_then(|ext| ext.to_str()) != Some("log") { continue; }
      let file = match File::open(&file_path) {
        Ok(f)    => f,
        Err(err) => {
          log::warn!("Failed to open {:?}: {}",file_path,err);
          continue;
        }
      };
      let reader = BufReader::new(file);
      match serde_json::from_reader::<_,ApronLog>(reader) {
        Ok(entry) => {
          if let Ok(id) = entry.log_id.parse::<u64>() && id > *sequence { sequence.sequence = id }
          logs.push(entry);
        },
        Err(err)  => log::warn!("Failed to parse {:?}: {}",file_path,err),
      }
    }
    logs.sort_by_key(|entry| entry.log_id.parse::<u64>().unwrap_or(0));
    Some(Self { sequence: sequence, config: config.clone(), path: path.clone(), logs: logs })
  }
}

///////////// ApronLog

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ApronLog {
  pub log_id:  ApronId,
  pub payload: ApronLogPayload,
}

///////////// ApronLogPayload

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ApronLogPayload {
  Frame(ApronFrame),
  Room(ApronRoom),
  User(ApronUser),
}
