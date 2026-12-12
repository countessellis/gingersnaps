use crossbeam_channel::{Receiver,Sender};
use std::{
  thread,
  time::Duration,
};
use url::Url;

use ellis_std::net::HttpRequest;

use super::*;

use crate::protocol::*;
use crate::defaults::*;

///////////// Server

impl Server {
  pub(crate) fn process(incoming: &Receiver<HttpRequest>, server: Sender<ProcessRequest>, tenants: &Tenants) {
    let mut ws_id: u64 = 0;
    for request in incoming.iter() {
      if let Some(remote) = request.remote_addr {
        log::debug!("Received connection from {}:{}",remote.ip(),remote.port());
        let base_url = Url::parse("http://localhost").unwrap();
        if let Ok(parsed_url) = base_url.join(&request.url) {
          let path = parsed_url.path().to_string();
          log::info!("Request {} received for on {}",ws_id,path);
          let tenant = match tenants.by_request(&request) {
            Some(tenant) => tenant,
            None => {
              log::error!("Tenant not found and no default!");
              let _ = request.respond(500,"Internal Server Error","text/plain",b"Internal error");
              continue;
            },
          };
          ws_id += 1;
          thread::spawn({
            let server = server.clone();
            let chat = tenant.clone();
            let ws_id  = ws_id;
            move || {
              let is_ws_upgrade = request.method.eq_ignore_ascii_case("GET") && request.header("Upgrade").map(|v| v.eq_ignore_ascii_case("websocket")).unwrap_or(false);
              if is_ws_upgrade {
                let is_valid_version = request.header("Sec-WebSocket-Version").map(|v| v == "13").unwrap_or(false);
                if !is_valid_version {
                   let _ = request.respond(426, "Upgrade Required", "text/plain", b"");
                   return;
                }
                if let Some(key) = request.header("Sec-WebSocket-Key") {
                  let accept_key = tungstenite::handshake::derive_accept_key(key.as_bytes());
                  let server_hdr = format!("{}/{}", APP_NAME, VERSION_ID);
                  match request.upgrade_websocket(&accept_key,&server_hdr,Duration::from_millis(10)) {
                    Ok(mut ws) => Self::websocket(ws_id,&mut ws,&path,&server,&chat),
                    Err(err) => log::warn!("WebSocket {} upgrade failed: {}", ws_id, err),
                  }
                }
              } else {
                let _ = request.respond(404, "Not Found", "text/plain", b"Not Found");
              }
            }
          });
        }
      }
    }
  }
}
