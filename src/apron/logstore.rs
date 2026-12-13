use chrono::Utc;
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::{
  fs::{self,File},
  io::{BufReader,BufWriter,Write},
};

use ellis_std::collections::{Config,HashMap,Sequence};

use crate::defaults::*;

use super::*;

///////////// ApronLogStore

#[derive(Clone,Debug)]
pub struct ApronLogStore {
  pub sequence:       Sequence,
  pub config:         Config,
  pub path:           String,
  pub rooms:          ApronRooms,
  pub users:          ApronUsers,
  pub logs:           Vec<ApronLog>,
  pub known_messages: HashMap<ApronId,ApronId>,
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

  pub fn last(&self) -> ApronId {
    ApronId::new(self.sequence.sequence.saturating_sub(1).to_string())
  }

  pub fn poll(&self, last: &ApronId) -> Vec<ApronLog> {
    let Some(last) = last.to_time() else { return Vec::new(); };
    let mut frames = Vec::new();
    for entry in &self.logs {
      if let (Some(id),ApronLogPayload::Message(_)) = (entry.log_id.to_time(),&entry.payload) && id > last { frames.push(entry.clone()) };
      if let (Some(id),ApronLogPayload::User(_)) = (entry.log_id.to_time(),&entry.payload) && id > last { frames.push(entry.clone()) };
    }
    let oldest = frames.first().map_or("none",|entry| &entry.log_id);
    let newest = frames.last().map_or("none",|entry| &entry.log_id);
    if frames.len() > 0 { log::debug!("Poll request, returning {} messages newer than {}, oldest: {}, newest: {}.",frames.len(),last,oldest,newest); }
    frames
  }

  pub fn history(&self, room_id: &Option<ApronId>, after: &Option<ApronId>, before: &Option<ApronId>, limit: &Option<u64>) -> ApronHistory {
    log::debug!("Gathering logs.");
    let mut logs: Vec<ApronLog> = Vec::new();
    let mut rooms: Vec<ApronRoom> = Vec::new();
    for log in &self.logs {
      match log.payload {
        ApronLogPayload::Room(ref room) => {
          match room_id {
            Some(room_id) => if *room_id == room.room_id {
              rooms.push(room.clone());
            },
            None => rooms.push(room.clone()),
          }
        },
        ApronLogPayload::Message(ref message) => {
          match room_id {
            Some(room_id) => if let Some(ref message_room_id) = message.room_id && *room_id == *message_room_id {
              logs.push(log.clone());
            },
            None => logs.push(log.clone()),
          }
        },
        _ => {},
      }
    }
    let limit = limit.unwrap_or(DEFAULT_APRON_MAX_HISTORY).max(1) as usize;
    let history_log_id = self.logs.first().map(|l| l.log_id.clone());
    let after_num:  Option<u64> = if let Some(after)  = after  { after.to_time()  } else { None };
    let before_num: Option<u64> = if let Some(before) = before { before.to_time() } else { None };
    let start_idx = match after_num {
      Some(a) => logs.partition_point(|l| l.log_id.to_time().unwrap_or(0) < a),
      None => 0,
    };
    let end_idx = match before_num {
      Some(b) => logs.partition_point(|l| l.log_id.to_time().unwrap_or(0) <= b),
      None => logs.len(),
    };
    let bounded = if start_idx < end_idx { &logs[start_idx..end_idx] } else { &[] };
    let (slice, more) = if bounded.is_empty() {
      (&[][..], false)
    } else if after.is_some() {
      let take = limit.min(bounded.len());
      (&bounded[..take], bounded.len() > take)
    } else {
      let take = limit.min(bounded.len());
      let offset = bounded.len() - take;
      (&bounded[offset..], bounded.len() > take)
    };
    let first_log_id = slice.first().map(|l| l.log_id.clone());
    let last_log_id = slice.last().map(|l| l.log_id.clone());
    let mut messages = Vec::new();
    for entry in slice {
      match &entry.payload {
        ApronLogPayload::Message(message) => messages.push(message.clone()),
        _ => {}
      }
    }
    log::debug!("Gathered {} total logs, after filter, {} rooms and {} messages.",logs.len(),rooms.len(),messages.len());
    ApronHistory {
      rooms:          rooms,
      messages:       messages,
      first_log_id:   first_log_id,
      last_log_id:    last_log_id,
      more:           Some(more),
      latest_log_id:  ApronId::new(self.sequence.to_string()),
      history_log_id: history_log_id,
    }
  }

  pub fn users(&mut self) -> ApronUsers {
    self.users.clone()
  }

  pub fn contains_message(&self, id: &ApronId) -> bool {
    self.known_messages.contains_key(id)
  }

  pub fn next(&mut self) -> ApronId {
    let id: u64 = Utc::now().timestamp_millis() as u64;
    let id: ApronId = ApronId::new((if id <= *self.sequence { self.sequence.next() } else { self.sequence.sequence = id; id }).to_string());
    log::debug!("New ApronId create, {}, sequence {}.",id,self.sequence);
    id
  }

  pub fn update_message(&mut self, req_id: &ApronId, from: &ApronUser, message: &ApronMessage) -> Result<ApronMessage,ApronError> {
    let new_log_id: ApronId = self.next();
    match self.rooms.update_message(req_id,from,&new_log_id,message) {
      Ok(new_message) => {
        let new_log = new_message.to_log(&new_log_id);
        match self.store(&new_log) {
          Ok(())   => Ok(new_message),
          Err(err) => {
            log::error!("Failed to store message: {}",err);
            Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to commit delete".to_string()))
          },
        }
      },
      Err(err) => Err(err),
    }
  }

  pub fn store(&mut self, entry: &ApronLog) -> Result<(),String> {
    let id = entry.log_id.to_time().unwrap_or(0);
    let idx = match self.logs.binary_search_by_key(&id, |entry| entry.log_id.to_time().unwrap_or(0)) {
      Ok(pos)  => pos + 1,
      Err(pos) => pos,
    };
    self.logs.insert(idx, entry.clone());
    if let ApronLogPayload::Message(ref message) = entry.payload && let Some(ref message_id) = message.message_id && let Some(ref room_id) = message.room_id { self.known_messages.insert(message_id.clone(),room_id.clone()); }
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
    let mut rooms: HashMap<ApronId,(ApronRoom,ApronMessages)> = HashMap::new();
    let mut users: ApronUsers = Default::default();
    let mut known_messages: HashMap<ApronId,ApronId> = HashMap::new();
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
          if let Some(id) = entry.log_id.to_time() {
            if id > *sequence { sequence.sequence = id }
            logs.push(entry.clone());
            match entry.payload {
              ApronLogPayload::Room(room) => { rooms.insert(room.room_id.clone(),(room.clone(),Default::default())); },
              ApronLogPayload::User(user) => { users.add_user(&user); },
              ApronLogPayload::Token(token) => { users.add_token(&token); },
              ApronLogPayload::Message(ref message) => if let Some(target_room) = message.room_id.as_ref() && let Some((_,history)) = rooms.get_mut(target_room) {
                history.push(&message.clone());
                if let Some(ref message_id) = message.message_id { known_messages.insert(message_id.clone(),target_room.clone()); };
              },
              _=> {},
            }
          }
        },
        Err(err)  => log::warn!("Failed to parse {:?}: {}",file_path,err),
      }
    }
    logs.sort_by_key(|entry| entry.log_id.to_time().unwrap_or(0));
    let default_room: ApronId = match rooms.keys().filter_map(|id| match id.to_time() { Some(timestamp) => Some((timestamp,id)), None => None }).min_by_key(|(timestamp,_)| *timestamp).map(|(_,id)| id.clone()) {
      Some(default_room) => default_room,
      None => {
        let room_title:       String = config.get("default_room_title");
        let room_description: String = config.get("default_room_description");
        let id: ApronId = {
          let id: u64 = Utc::now().timestamp_millis() as u64;
          ApronId::new((if id <= *sequence { sequence.next() } else { sequence.sequence = id; id }).to_string())
        };
        let default_room: ApronRoom = ApronRoom {
          room_id:     id.clone(),
          log_id:      Some(id.clone()),
          title:       if !room_title.is_empty()       { Some(room_title)       } else { None },
          description: if !room_description.is_empty() { Some(room_description) } else { None },
        };
        rooms.insert(default_room.room_id.clone(),(default_room.clone(),Default::default()));
        let room = default_room.to_log(&id);
        logs.push(room.clone());
        match File::create(format!("{}/{}.log",path,id)) {
          Ok(file) => {
            let mut writer = BufWriter::new(file);
            match serde_json::to_vec(&room) {
              Ok(bytes) => {
                match writer.write_all(&bytes) {
                  Ok(()) => match writer.flush() {
                    Ok(()) => {},
                    Err(err) => {
                      log::error!("Failed to flush message to disk: {}", err);
                      return None;
                    },
                  },
                  Err(err) => {
                    log::error!("Failed to write message to disk: {}",err);
                    return None;
                  },
                }
              },
              Err(err) => {
                log::error!("Failed to serialize frame: {}",err);
                return None;
              },
            }
          },
          Err(err) => {
            log::error!("Failed to open file: {}",err);
            return None;
          },
        }
        default_room.room_id
      },
    };
    log::info!("Restored {} rooms from Log Store.",rooms.len());
    let rooms: ApronRooms = ApronRooms {
      default_room:   default_room,
      rooms:          rooms,
      known_messages: known_messages.clone(),
    };
    Some(Self {
      sequence:       sequence,
      config:         config.clone(),
      path:           path.clone(),
      rooms:          rooms,
      users:          users,
      logs:           logs,
      known_messages: known_messages,
    })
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
  Message(ApronMessage),
  Room(ApronRoom),
  User(ApronUser),
  Token(ApronToken),
}

///////////// ApronHistory

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ApronHistory {
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub rooms:          Vec<ApronRoom>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub messages:       Vec<ApronMessage>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub first_log_id:   Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub last_log_id:    Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub more:           Option<bool>,
  pub latest_log_id:  ApronId,
  pub history_log_id: Option<ApronId>,
}

impl ApronHistory {
  pub fn to_result(&self, req_id: &ApronId) -> ApronResult<Value> {
    let json = serde_json::to_value(self).unwrap_or_else(|e| {
      log::error!("Failed to serialize Apron History: {}", e);
      r#"{"id":"","error":{"code":-32603,"message":"Internal error"}}"#.into()
    });
    ApronResult::new(&req_id,&json)
  }
}
