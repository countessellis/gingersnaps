use crate::help::*;
use crate::mode::*;
use crate::server::*;
use crate::splash::*;
use crate::version::*;

///////////// Run

pub fn run() {
  log::info!("{}",version());
  let mode: Mode = Mode::mode();
  match mode {
    Mode::Server => {
      println!("{}",splash());
      println!("{}",version());
      match Server::new() {
        Ok(mut server) => {
          server.listen();
        },
        Err(err) => log::error!("Failed to create server: {}",err),
      }
    },
    Mode::Help => {
      let help: Help = Help::new();
      println!("{}",help);
    },
    Mode::Version => {
      println!("{}",version());
    },
  }
}
