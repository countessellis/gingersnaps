use crossbeam_channel::{bounded,unbounded};
use std::{
  thread,
  time::Duration,
};

use ellis_std::{
  collections::Config,
  net::{HttpRequest,IoStream,TlsAcceptor,TcpListener,TcpStream},
  sync::{Arc,lock::Lock},
  protocol::Tenants,
};

use crate::config;

use crate::defaults::*;

use ellis_std::{
  databases::secretsdb::*,
  subsystems::apron::ApronStore,
};

///////////// Server

pub(crate) struct Server {
  pub(crate) config:     Config,
  pub(crate) tenants:    Tenants,
  pub(crate) subsystems: Subsystems,
  pub(crate) _lock:      Option<Lock>,
}

impl Server {
  pub(crate) fn new() -> Result<Server,String> {
    log::info!("Initializing Chat Engine...");
    let config: Config = config::init();
    log::debug!("{}",config);
    let lock: Option<Lock> = if !config.get("cache_dir").is_empty() {
      match Lock::acquire_lock(&format!("{}/{}",config.get("cache_dir"),DEFAULT_LOCK_FILE)) {
        Ok(lock) => Some(lock),
        Err(err) => {
          log::error!("Failed to get lock, proceeding without: {}",err);
          None
        },
      }
    } else { None };
    let mut tenants: Tenants = ApronStore::gen_tenants(&config);
    tenants.finalize();
    let mut subsystems: Subsystems = Default::default();
    let passphrase: PassphraseSecret = match PassphraseSecret::prompt("Please provide the passphrase to unlock or create the bier:") {
      Ok(passphrase) => passphrase,
      Err(err) => return Err(format!("{}",err)),
    };
    let hostname: String = config.get("hostnames").split(',').next().unwrap_or("").to_string();
    let bier_config: SecretsDBConfig = SecretsDBConfig { path: config.get("vault_path"), hostname: hostname, passphrase: passphrase };
    match SecretsDB::init(&bier_config,subsystems.add("secrets")) {
      Ok(()) => (),
      Err(err)  => return Err(format!("Failed to initialize vault: {}",err)),
    }
    subsystems.finalize();
    if config.get_as_bool("secure").unwrap_or(DEFAULT_LISTEN_SECURE) {
      match tenants.certs_from_db(&subsystems.channel("secrets")) {
        Ok(()) => {},
        Err(err) => log::error!("Failed to load certs from database: {}",err),
      }
    }
    Ok(Self {
      config:     config.clone(),
      tenants:    tenants,
      subsystems: subsystems,
      _lock:      lock,
    })
  }

  pub(crate) fn listen(&mut self) {
    let (tcp_tx, tcp_rx) = bounded::<TcpStream>(MAX_PENDING_CONNS);
    let (incoming_tx,incoming_rx) = unbounded::<HttpRequest>();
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
    let tls_acceptor: Option<Arc<TlsAcceptor>> = match TlsAcceptor::new(&self.tenants.certs) {
      Ok(tls_acceptor) => Some(Arc::new(tls_acceptor)),
      Err(_) => None,
    };
    for _ in 0..PARSER_WORKERS {
      let tcp_rx       = tcp_rx.clone();
      let incoming_tx  = incoming_tx.clone();
      let tls_acceptor = tls_acceptor.clone();
      thread::spawn(move || {
        for stream in tcp_rx.iter() {
          if stream.set_read_timeout(Some(Duration::from_secs(5))).is_err() || stream.set_write_timeout(Some(Duration::from_secs(5))).is_err() { continue; }
          let io_stream: Box<dyn IoStream> = match &tls_acceptor {
            Some(acceptor) => match acceptor.accept(stream) {
              Ok(tls_stream) => tls_stream,
              Err(err) => {
                log::debug!("TLS handshake failed: {}", err);
                continue;
              },
            },
            None => Box::new(stream),
          };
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
        Self::process(&incoming_rx,&tenants);
      }
    });
    ellis_std::protocol::wait_for_shutdown();
    log::info!("Shutting down server...");
    std::thread::sleep(Duration::from_millis(250));
  }
}
