use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use ::gingersnaps_server::init;
use ::gingersnaps_server::logger;

///////////// Main

fn main() {
  logger::init();
  init::run();
}
