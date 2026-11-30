use crossbeam_channel::Receiver;

use super::Server;

use crate::protocol::*;

///////////// Server

impl Server {
  pub(crate) fn housekeeping(&mut self, server: &Receiver<ServerRequest>) {
    log::debug!("-----------HOUSEKEEPING-----------");
    log::debug!("---HOUSEKEEPING-SERVER-REQUESTS---");
    for request in server.try_iter() {
      match request.command.as_str() {
        "server_info" => {
          let response: ServerResponse = ServerResponse::ChatFrame(self.store.server_info());
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "message" => {
          let response: ServerResponse = match request.args {
            ServerArgs::ChatFrame((id,frame)) => match id {
              Some(id) => {
                match self.store.append_to_room(&id,&frame) {
                  Ok(reply) => ServerResponse::ChatResult(reply),
                  Err(err)  => ServerResponse::ChatError(err),
                }
              },
              _ => ServerResponse::Error("Request ID required for message requests to server.".to_string()),
            }
            _ => ServerResponse::Error("Invalid server arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "auth" => {
          let response: ServerResponse = match request.args {
            ServerArgs::ChatFrame((id,frame)) => match id {
              Some(id) => {
                match self.store.auth(&id,&frame) {
                  Ok(user) => ServerResponse::ChatUser(user),
                  Err(err) => ServerResponse::ChatError(err),
                }
              },
              _ => ServerResponse::Error("Request ID required for auth requests to server.".to_string()),
            }
            _ => ServerResponse::Error("Invalid server arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "new_user" => {
          let response: ServerResponse = match request.args {
            ServerArgs::Text(scheme) => match self.store.new_user(&scheme) {
              Ok(user) => ServerResponse::ChatUser(user),
              Err(err) => ServerResponse::Error(err),
            }
            _ => ServerResponse::Error("Invalid arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "update_user" => {
          let response: ServerResponse = match request.args {
            ServerArgs::ChatUser((id,user)) => match id {
              Some(id) => match self.store.update_user(&id,&user) {
                Ok(user) => ServerResponse::ChatUser(user),
                Err(err) => ServerResponse::ChatError(err),
              },
              _ => ServerResponse::Error("Request ID required for update_user requests to server.".to_string()),
            }
            _ => ServerResponse::Error("Invalid arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "create_room" => {
          let response: ServerResponse = match request.args {
            ServerArgs::None => ServerResponse::ChatId(self.store.create_room(None,None)),
            _                => ServerResponse::Error("Invalid arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "get_room" => {
          let response: ServerResponse = match request.args {
            ServerArgs::ChatId(room) => {
              match self.store.get_room(&room) {
                Some(room) => ServerResponse::ChatRoom(room),
                None       => ServerResponse::None,
              }
            },
            _ => ServerResponse::Error("Invalid arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        "poll"  => {
          let response: ServerResponse = match request.args {
            ServerArgs::Text(last) => ServerResponse::ChatLogs(self.store.poll(&last)),
            _                      => ServerResponse::Error("Invalid arguments.".to_string()),
          };
          if request.sender.send(response).is_err() {
            log::error!("Server handler disconnected.");
          }
        },
        _ => log::error!("Received invalid server command: {}",request.command),
      }
    }
    log::debug!("---------HOUSEKEEPING-END---------");
  }
}
