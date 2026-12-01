use crossbeam_channel::{unbounded,Sender};
use std::{
  collections::HashMap,
  thread,
  time::Duration,
};
use tiny_http::Request;

use crate::collections::Config;
use crate::config;

use crate::apron::*;
use crate::defaults::*;
use crate::protocol::*;

///////////// Server

pub(crate) struct Server {
  pub(crate) config: Config,
  pub(crate) stores: HashMap<String,Sender<ProcessRequest>>,
}

impl Server {
  pub(crate) fn new() -> Result<Server,String> {
    log::info!("Initializing Chat Engine...");
    let config: Config = config::init();
    log::debug!("{}",config);
    let tenants: String = config.get("tenants");
    let mut stores: HashMap<String,Sender<ProcessRequest>> = HashMap::new();
    let (tx,rx) = unbounded::<ProcessRequest>();
    match ApronStore::init(&config,rx) {
      Ok(()) => {
        log::info!("Initialized Apron Store for default tenant.");
        stores.insert("default".to_string(),tx);
      },
      Err(err) => {
        log::error!("Failed to initialized Apron Store for default tenant: {}",err);
      },
    }
    for tenant in tenants.split(",") {
      let parts: Vec<&str> = tenant.split(".").collect();
      let mut tenant_config: Config = config.clone();
      tenant_config.from_file(&tenant_config.get("config_dir"),&tenant.to_string());
      let name = match tenant_config.get("tenant_name") {
        name if name.is_empty() => parts[0].to_string(),
        name => name,
      };
      tenant_config.set(&"cache_dir".to_string(),&format!("{}/{}",config.get("cache_dir"),name));
      log::debug!("{}",tenant_config);
      let (tx,rx) = unbounded::<ProcessRequest>();
      match ApronStore::init(&tenant_config,rx) {
        Ok(()) => {
          log::info!("Initialized Apron Store for tenant '{}'.",name);
          stores.insert(name,tx);
        },
        Err(err) => {
          log::error!("Failed to initialized Apron Store for tenant '{}': {}",name,err);
        },
      }
    }
    Ok(Self {
      config: config.clone(),
      stores: stores,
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
      let stores      = self.stores.clone();
      move || {
        Self::process(&incoming_rx,server_tx,&stores);
      }
    });
    loop {
      self.housekeeping(&server_rx);
      if server_rx.is_empty() { thread::sleep(Duration::from_secs(DEFAULT_WAIT)); }
    }
  }
}
