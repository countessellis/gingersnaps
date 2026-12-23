use std::fmt;

use ellis_std::{
  collections::{Fields,HashMap},
  util,
};

use crate::defaults::*;

///////////// Help

#[derive(Debug,Clone)]
pub(crate) struct Help;

impl fmt::Display for Help {
  fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    let details: Vec<String> = vec![
      format!("  --mode <MODE>                            Mode to run in (default: {}, choices: {})",DEFAULT_MODE,MODE_LIST.join(", ")),
      format!(""),
      format!(" Server Settings"),
      format!(""),
      format!("  --cache_dir <DIR>                        Cache directory (default: {})",DEFAULT_CACHE_DIR),
      format!("  --cert <OPTION>                          Certificate handling (gen means generate if unknown, path means load the file as PEM (default: {})",DEFAULT_LISTEN_CERT),
      format!("  --clean-cache                            Clean out the cache on startup, for a clean server (default: false)"),
      format!("  --key <OPTION>                           Private key handling (gen means generate if unknown, path means load the file as PEM (default: {})",DEFAULT_LISTEN_KEY),
      format!("  --listen_addr <ADDR>                     IP address and port to listen on (default: {})",DEFAULT_LISTEN_ADDR),
      format!("  --secure or --insecure                   Enable or disable TLS on listener (default: {})",if DEFAULT_LISTEN_SECURE { "enabled" } else { "disabled" }),
      format!("  --tenants <TENANTS>                      A comma separated list of config files for individual tenants within the server (default: none)"),
      format!(""),
      format!("Apron Setting"),
      format!(""),
      format!("  --server_title <TITLE>                   Server's title, as a string (default: {})",DEFAULT_APRON_SERVER_TITLE),
      format!("  --server_description <DESCRIPTION>       Server's description, as a string (default: {})",DEFAULT_APRON_SERVER_DESCRIPTION),
      format!("  --server_welcome <WELCOME>               Server's welcome message, as a string (default: {})",DEFAULT_APRON_SERVER_WELCOME),
      format!("  --default_room_title <TITLE>             Default room's title, as a string (default: {})",DEFAULT_APRON_ROOM_TITLE),
      format!("  --default_room_description <DESCRIPTION> Default room's description, as a string (default: {})",DEFAULT_APRON_ROOM_DESCRIPTION),
      format!(""),
      format!(" General Application Settings"),
      format!(""),
      format!("  --help | -h                              Display this help message"),
      format!("  --version | -V                           Display version"),
    ];
    let fields: Fields = Fields::new(&HashMap::from([
      ("RUNAS",util::bin_name(BUILD_NAME)),
      ("DESCRIPTION",DESCRIPTION.to_string()),
      ("DETAILS",details.join("\n")),
      ("COPYRIGHT",COPYRIGHT.to_string()),
      ("AUTHORS",AUTHORS.to_string()),
    ]));
    let help: String = util::render(&HELP_TEMPLATE.to_string(),&fields);
    write!(f, "{}",help)
  }
}

impl Help {
  pub(crate) fn new() -> Self {
    Self 
  }
}

