use data_encoding::BASE32_NOPAD;
use openssl::rand::rand_bytes;
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::{
  collections::HashMap,
};

use crate::collections::Sequence;

use super::*;

///////////// ApronUser

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
#[serde(rename_all = "snake_case")]
pub struct ApronUser {
  pub user_id: ApronId,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub name:    Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub avatar:  Option<String>,
}

impl ApronUser {
  pub fn new(id: impl Into<ApronId>) -> Self {
    Self {
      user_id: id.into(),
      name:    None,
      avatar:  None,
    }
  }

  pub fn to_result(&self, req_id: &ApronId, token: &Option<ApronToken>) -> ApronResult<Value> {
    match token {
      Some(token) => ApronResult::new(&req_id,&serde_json::json!({ "you": self, "token": token.token })),
      None        => ApronResult::new(&req_id,&serde_json::json!({ "you": self })),
    }
  }

  pub fn to_log(&self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::User(self.clone()),
    }
  }
}

///////////// ApronUsers

#[derive(Clone,Debug)]
pub struct ApronUsers {
  pub guests: Sequence,
  pub users:  HashMap<ApronId,ApronUser>,
  pub tokens: HashMap<String,ApronToken>,
}

impl Default for ApronUsers {
  fn default() -> Self {
    Self {
      users:  HashMap::new(),
      tokens: HashMap::new(),
      guests: Default::default(),
    }
  }
}

impl ApronUsers {
  pub fn len(&self) -> usize {
    self.users.len()
  }

  pub fn new_user(&mut self, id: &ApronId) -> Option<(ApronUser,ApronToken)> {
    log::debug!("Creating new user with id {}.",id);
    let user: ApronUser = ApronUser::new(id.clone());
    match self.create_token(&user.user_id) {
      Some(token) => {
        self.users.insert(id.clone(),ApronUser::new(id.clone()));
        Some((user,token))
      },
      None => {
        log::debug!("Failed to create token.");
        None
      },
    }
  }

  pub fn new_guest(&mut self) -> Option<(ApronUser,ApronToken)> {
    let id: u64 = self.guests.next();
    self.new_user(&ApronId::new(format!("guest_{}",id)))
  }

  pub fn add_user(&mut self, user: &ApronUser) -> Option<ApronUser> {
    if !self.users.contains_key(&user.user_id) {
      if user.user_id.starts_with("guest_") {
        let parts: Vec<&str> = user.user_id.split("_").collect();
        if parts.len() > 1 {
          match parts[1].parse::<u64>() {
            Ok(id) => if id > *self.guests { self.guests.sequence = id },
            Err(_) => {},
          }
        }
      }   
      self.users.insert(user.user_id.clone(),user.clone());
      Some(user.clone())
    } else { None }
  }

  pub fn update_user(&mut self, req_id: &ApronId, user: &ApronUser) -> Result<ApronUser,ApronError> {
    match self.users.get_mut(&user.user_id) {
      Some(existing) => {
        if user.name.is_some()   { existing.name = user.name.clone(); }
        if user.avatar.is_some() { existing.avatar = user.avatar.clone(); }
        Ok(existing.clone())
      },
      None => Err(ApronError::new(&req_id,&ApronErrorCode::InvalidParams,&"User not found".to_string())),
    }
  }

  pub fn get_user(&self, user_id: &str) -> Option<&ApronUser> {
    self.users.get(user_id)
  }

  pub fn get_user_mut(&mut self, user_id: &str) -> Option<&mut ApronUser> {
    self.users.get_mut(user_id)
  }

  pub fn remove_user(&mut self, user_id: &str) -> Option<ApronUser> {
    self.users.remove(user_id)
  }

  pub fn create_token(&mut self, user_id: &ApronId) -> Option<ApronToken> {
    loop {
      let mut bytes = [0u8;8];
      match rand_bytes(&mut bytes) {
        Ok(_) => {},
        Err(err) => {
          log::warn!("Failed to generate token: {}",err);
          return None;
        },
      }
      let encoded: String = BASE32_NOPAD.encode(&bytes);
      if !self.tokens.contains_key(&encoded) {
        log::debug!("Created new token for user {}.",user_id);
        let token: ApronToken = ApronToken { token: encoded, user: user_id.clone() };
        self.tokens.insert(token.token.clone(),token.clone());
        return Some(token);
      }
    }
  }

  pub fn add_token(&mut self, token: &ApronToken) -> Option<ApronToken> {
    if !self.tokens.contains_key(&token.token) {
      self.tokens.insert(token.token.clone(),token.clone());
      Some(token.clone())
    } else { None }
  }

  pub fn verify_token(&mut self, token: &Option<String>) -> Option<ApronUser> {
    if let Some(token) = token {
      match self.tokens.get(token) {
        Some(token) => {
          self.users.get(&token.user).cloned()
        },
        None => None,
      }
    } else { None }
  }
}

///////////// ApronToken

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]
pub struct ApronToken {
  pub token: String,
  pub user:  ApronId,
}

impl ApronToken {
  pub fn to_log(&self, id: &ApronId) -> ApronLog {
    ApronLog {
      log_id:  id.clone(),
      payload: ApronLogPayload::Token(self.clone()),
    }
  }
}
