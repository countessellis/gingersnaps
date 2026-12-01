use crossbeam_channel::Receiver;

use super::Server;

use crate::protocol::*;

///////////// Server

impl Server {
  pub(crate) fn housekeeping(&mut self, server: &Receiver<ProcessRequest>) {
    log::debug!("-----------HOUSEKEEPING-----------");
    log::debug!("---------HOUSEKEEPING-END---------");
  }
}
