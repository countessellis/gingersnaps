use crossbeam_channel::unbounded;
use std::{
  thread,
  time::Duration,
};
use tiny_http::Request;

use crate::collections::Config;
use crate::config;

use super::*;

use crate::defaults::*;
use crate::protocol::*;

///////////// Server

pub(crate) struct Server {
  pub(crate) config:  Config,
  pub(crate) tenants: Tenants,
}

impl Server {
  pub(crate) fn new() -> Result<Server,String> {
    log::info!("Initializing Chat Engine...");
    let config: Config = config::init();
    log::debug!("{}",config);
    let tenants: Tenants = Tenants::new(&config);
    Ok(Self {
      config: config.clone(),
      tenants: tenants,
    })
  }

  pub(crate) fn listen(&mut self) {
    let (incoming_tx,incoming_rx) = unbounded::<Request>();
    let (server_tx,server_rx) = unbounded::<ProcessRequest>();
    let server = match tiny_http::Server::http(self.config.get("listen_addr").clone()) {
      Ok(server) => server,
      Err(err) => {
        log::error!("Failed to initialize listener: {}",err);
        return;
      },
    };
    log::info!("Listening on {}.",self.config.get("listen_addr"));
    thread::spawn(move || {
      for request in server.incoming_requests() {
        if incoming_tx.send(request).is_err() {
          log::error!("Server handler disconnected. Stopping listener.");
          break;
        }
      }
    });
    thread::spawn({
      let incoming_rx = incoming_rx.clone();
      let tenants     = self.tenants.clone();
      move || {
        Self::process(&incoming_rx,server_tx,&tenants);
      }
    });
    loop {
      self.housekeeping(&server_rx);
      if server_rx.is_empty() { thread::sleep(Duration::from_secs(DEFAULT_WAIT)); }
    }
  }
}
