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
  pub title:       Option<String>,
  pub description: Option<String>,
}

impl ApronRoom {
  pub fn new(id: &ApronId, title: Option<String>, description: Option<String>) -> Self {
    Self {
      room_id:     id.clone(),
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
