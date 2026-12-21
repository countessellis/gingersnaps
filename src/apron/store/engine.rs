use crossbeam_channel::Receiver;
use serde_json::Value;

use super::*;

///////////// ApronStore

impl ApronStore {
  pub fn engine(&mut self, requests: Receiver<SubsystemRequest>) {
    loop {
      let mut exit: bool = false;
      for request in requests.try_iter() {
        match request.operation.downcast::<ApronOperation>() {
          Ok(operation) => {
            let response: ApronResponse = match *operation.clone() {
              ApronOperation::ServerInfo => ApronResponse::ChatFrame(self.server.clone()),
              ApronOperation::SendMessage { id, from, message } => match id {
                Some(id) => {
                  match self.append_to_room(&id,&from,&message) {
                    Ok(reply) => ApronResponse::ChatResult(reply),
                    Err(err)  => ApronResponse::ChatError(err),
                  }
                },
                _ => ApronResponse::Error("Request ID required for message requests to server.".to_string()),
              },
              ApronOperation::GetLast => ApronResponse::ChatId(ApronId::new(self.logstore.last())),
              ApronOperation::Auth { id, auth } => match id {
                Some(id) => {
                  match self.auth(&id,&auth) {
                    Ok((user,token)) => ApronResponse::ChatUser((user,token)),
                    Err(err)         => ApronResponse::ChatError(err),
                  }
                },
                _ => ApronResponse::Error("Request ID required for auth requests to server.".to_string()),
              },
              ApronOperation::UpdateMe { id, me } => match id {
                Some(id) => match self.update_user(&id,&me) {
                  Ok(user) => ApronResponse::ChatUser((user,None)),
                  Err(err) => ApronResponse::ChatError(err),
                },
                _ => ApronResponse::Error("Request ID required for update_user requests to server.".to_string()),
              },
              ApronOperation::History { history, .. } => {
                match history {
                  ApronFrame::History { room_id, after, before, limit } => ApronResponse::ChatHistory(self.logstore.history(&room_id,&after,&before,&limit)),
                  _ => ApronResponse::Error("Invalid arguments.".to_string()),
                }
              },
              ApronOperation::Poll { last } => ApronResponse::ChatLogs(self.poll(&last)),
              ApronOperation::Exit => {
                exit = true;
                ApronResponse::Exit
              },
              ApronOperation::None => ApronResponse::None,
            };
            if request.response.send(Box::new(response)).is_err() {
              log::error!("Failed to send response for {} operation.",operation);
            }
            if exit { return; }
          },
          Err(_) => {
            log::error!("Operation sent to Apron wasn't an Apron operation.");
            let response: ApronResponse = ApronResponse::Error(format!("Operation sent to Apron subsystem wasn't an Apron operation."));
            if request.response.send(Box::new(response)).is_err() {
              log::error!("Failed to send response for subsystem error.");
            }
          },
        }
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

  pub fn get_room(&self, room_id: &ApronId) -> Option<(ApronRoom,ApronMessages)> {
    self.logstore.rooms.rooms.get(room_id).cloned()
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
