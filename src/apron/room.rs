use serde::{Deserialize,Serialize};
use std::{
  collections::HashMap,
};

use super::*;

///////////// ApronRoom

#[derive(Serialize,Deserialize,Clone,Debug)]
#[serde(rename_all = "snake_case")]
pub struct ApronRoom {
  pub room_id:     ApronId,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub log_id:      Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub title:       Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
}

impl ApronRoom {
  pub fn new(id: &ApronId, log_id: &Option<ApronId>, title: Option<String>, description: Option<String>) -> Self {
    Self {
      room_id:     id.clone(),
      log_id:      log_id.clone(),
      title:       title.clone(),
      description: description.clone(),
    }
  }

  pub fn to_log(&self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::Room(self.clone()),
    }
  }
}

///////////// ApronRooms
#[derive(Clone,Debug)]
pub struct ApronRooms {
  pub default_room: ApronId,
  pub rooms: HashMap<ApronId,(ApronRoom,Vec<ApronFrame>)>,
}

impl ApronRooms {
  pub fn create_room(&mut self, id: &ApronId, log_id: &Option<ApronId>, title: Option<String>, description: Option<String>) -> ApronRoom {
    let room: ApronRoom = ApronRoom::new(id,log_id,title,description);
    self.rooms.insert(id.clone(),(room.clone(),Vec::new()));
    room
  }

  pub fn append(&mut self, req_id: &ApronId, room_id: &ApronId, frame: &ApronFrame) -> Result<(),ApronError> {
    match self.rooms.get_mut(&*room_id) {
      Some((_,room_history)) => {
        room_history.push(frame.clone());
        Ok(())
      },
      None => Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Room not found".to_string())),
    }
  }

  pub fn rooms(&self) -> Vec<ApronRoom> {
    self.rooms.values().map(|(room,_)| room.clone()).collect()
  }
}
