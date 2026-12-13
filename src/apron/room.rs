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
  pub default_room:   ApronId,
  pub rooms:          HashMap<ApronId,(ApronRoom,ApronMessages)>,
  pub known_messages: HashMap<ApronId,ApronId>,
}

impl ApronRooms {
  pub fn create_room(&mut self, id: &ApronId, log_id: &Option<ApronId>, title: Option<String>, description: Option<String>) -> ApronRoom {
    let room: ApronRoom = ApronRoom::new(id,log_id,title,description);
    self.rooms.insert(id.clone(),(room.clone(),Default::default()));
    room
  }

  pub fn append_message(&mut self, req_id: &ApronId, room_id: &ApronId, message: &ApronMessage) -> Result<(),ApronError> {
    match self.rooms.get_mut(&*room_id) {
      Some((_,room_history)) => {
        if let Some(ref message_id) = message.message_id { self.known_messages.insert(message_id.clone(),room_id.clone()); }
        room_history.push(&message.clone());
        Ok(())
      },
      None => Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Room not found".to_string())),
    }
  }

  pub fn rooms(&self) -> Vec<ApronRoom> {
    self.rooms.values().map(|(room,_)| room.clone()).collect()
  }

  pub fn update_message(&mut self, req_id: &ApronId, from: &ApronUser, new_log_id: &ApronId, message: &ApronMessage) -> Result<ApronMessage,ApronError> {
    if let Some(ref message_id) = message.message_id {
      if let Some(old_room_id) = self.known_messages.get(message_id).cloned() && let Some((_,room_history)) = self.rooms.get(&old_room_id) && let Some(old_message) = room_history.get(message_id) {
        if let Some(old_from) = old_message.from && from.user_id == old_from.user_id {
          if let Some(deleted) = message.deleted && deleted {
            let new_message: ApronMessage = ApronMessage {
              log_id:     Some(new_log_id.clone()),
              from:       Some(old_from.clone()),
              message_id: Some(message_id.clone()),
              room_id:    None,
              reply_to:   None,
              body:       None,
              format:     None,
              deleted:    Some(true),
            };
            if let Some((_,room_history)) = self.rooms.get_mut(&old_room_id) {
              room_history.messages.remove(message_id);
            }
            self.known_messages.remove(message_id);
            Ok(new_message)
          } else {
            let mut new_message: ApronMessage = message.clone();
            new_message.log_id = Some(new_log_id.clone());
            new_message.from   = Some(old_from.clone());
            if let Some(new_room_id) = message.room_id.clone() {
              if new_room_id != old_room_id && let Some((_,old_room_history)) = self.rooms.get_mut(&old_room_id) {
                old_room_history.remove(message_id);
                self.known_messages.insert(message_id.clone(),new_room_id.clone());
              }
              if let Some((_,new_room_history)) = self.rooms.get_mut(&new_room_id) {
                new_room_history.push(&new_message);
              }
            }
            Ok(new_message)
          }
        } else {
          Err(ApronError::new(&req_id,&ApronErrorCode::Denied,&"Can't edit message from someone else".to_string()))
        }
      } else {
        Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"Message not found".to_string()))
      }
    } else {
      Err(ApronError::new(&req_id,&ApronErrorCode::InternalError,&"Failed to read message id".to_string()))
    }
  }
}
