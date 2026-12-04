use crossbeam_channel::{Receiver,Sender};
use std::{
  io::Read,
  str::FromStr,
  thread,
};
use tiny_http::{Header,Request,Response,StatusCode};
use tungstenite::{
  protocol::Role,
  WebSocket,
};
use url::Url;

use super::*;

use crate::protocol::*;
use crate::defaults::*;

///////////// Server

impl Server {
  pub(crate) fn respond<R: Read>(request: Request, mut response: Response<R>) -> Result<(),std::io::Error>{
    if let Ok(server_header) = Header::from_str(&format!("Server: {}/{}",APP_NAME,VERSION_ID)) {
      response = response.with_header(server_header);
    } else {
      log::error!("Failed to parse server header, using default.");
    }
    request.respond(response)
  }

  pub(crate) fn process(incoming: &Receiver<Request>, server: Sender<ProcessRequest>, tenants: &Tenants) {
    let mut ws_id: u64 = 0;
    for request in incoming.iter() {
      if let Some(remote) = request.remote_addr() {
        log::debug!("Received connection from {}:{}",remote.ip(),remote.port());
        let base_url = Url::parse("http://localhost").unwrap();
        if let Ok(parsed_url) = base_url.join(request.url()) {
          let path = parsed_url.path().to_string();
          log::info!("Request {} received for on {}",ws_id,path);
          let tenant = match tenants.by_request(&request) {
            Some(tenant) => tenant,
            None => {
              log::error!("Tenant not found and no default!");
              let _ = Self::respond(request,Response::from_string("Internal error").with_status_code(500));
              continue;
            },
          };
          ws_id += 1;
          thread::spawn({
            let server = server.clone();
            let chat = tenant.clone();
            let ws_id  = ws_id;
            move || {
              let is_ws_upgrade = request.method() == &tiny_http::Method::Get && request.headers().iter().any(|header| header.field.equiv("Upgrade") && header.value.as_str().eq_ignore_ascii_case("websocket"));
              if is_ws_upgrade {
                let is_valid_version = request.headers().iter().any(|header| { header.field.equiv("Sec-WebSocket-Version") && header.value.as_str().trim() == "13" });
                if !is_valid_version {
                  let _ = Self::respond(request,Response::empty(StatusCode(426)).with_header(Header::from_str("Sec-WebSocket-Version: 13").unwrap()));
                  return;
                }
                if let Some(key) = request.headers().iter().find(|header| header.field.equiv("Sec-WebSocket-Key")).map(|header| header.value.as_str().to_string()) {
                  let accept_key = tungstenite::handshake::derive_accept_key(key.as_bytes());
                  let response = Response::empty(StatusCode(101))
                    .with_header(Header::from_str("Upgrade: websocket").unwrap())
                    .with_header(Header::from_str("Connection: Upgrade").unwrap())
                    .with_header(Header::from_str(&format!("Sec-WebSocket-Accept: {}", accept_key)).unwrap())
                    .with_header(Header::from_str(&format!("Server: {}/{}",APP_NAME,VERSION_ID)).unwrap());
                  let stream = request.upgrade("websocket", response);
                  let mut ws = WebSocket::from_raw_socket(stream, Role::Server, None);
                  Self::websocket(ws_id, &mut ws,&path,&server,&chat);
                  return;
                }
              } else {
                let _ = Self::respond(request,Response::from_string("Not Found").with_status_code(404));
              }
            }
          });
        }
      }
    }
  }
}
