use crossbeam_channel::{bounded,unbounded};
use std::{
  thread,
  time::Duration,
};

use ellis_std::{
  collections::Config,
  net::{HttpRequest,IoStream,TcpListener,TcpStream},
};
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
    let (tcp_tx, tcp_rx) = bounded::<TcpStream>(MAX_PENDING_CONNS);
    let (incoming_tx,incoming_rx) = unbounded::<HttpRequest>();
    let (server_tx,server_rx) = unbounded::<ProcessRequest>();
    let listen_addr = self.config.get("listen_addr").clone();
    let listener = match TcpListener::bind(&listen_addr) {
      Ok(listener) => listener,
      Err(err) => {
        log::error!("Failed to initialize listener on {}: {}", listen_addr, err);
        return;
      }
    };
    log::info!("Listening on {}.", listen_addr);
    thread::spawn(move || {
      for stream in listener.incoming() {
        match stream {
          Ok(stream) => {
            if let Err(err) = tcp_tx.try_send(stream) {
              log::warn!("Dropping connection (accept queue full or closed): {}", err);
            }
          },
          Err(err) => {
            log::warn!("TCP accept error: {}", err);
          }
        }
      }
    });
    for _ in 0..PARSER_WORKERS {
      let tcp_rx = tcp_rx.clone();
      let incoming_tx = incoming_tx.clone();
      thread::spawn(move || {
        for stream in tcp_rx.iter() {
          if stream.set_read_timeout(Some(Duration::from_secs(5))).is_err() || stream.set_write_timeout(Some(Duration::from_secs(5))).is_err() { continue; }
          let io_stream: Box<dyn IoStream> = Box::new(stream);
          match HttpRequest::from_stream(io_stream) {
            Ok(request) => if incoming_tx.send(request).is_err() { break; },
            Err(err) => log::debug!("Ignored invalid or timed-out HTTP request: {}", err),
          }
        }
      });
    }
    drop(incoming_tx);
    thread::spawn({
      let tenants = self.tenants.clone();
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
