use ellis_std::{
  collections::{Config,ConfigFlag,Configurator,HashMap},
  util,
};

use crate::defaults::*;

///////////// Config

pub(crate) fn init() -> Config {
  let configurator = Configurator {
    defaults: HashMap::from([
      ("ranas".to_string(),util::bin_name(BUILD_NAME)),
      ("cache_dir".to_string(),DEFAULT_CACHE_DIR.to_string()),
      ("vault_path".to_string(),format!("{}/{}",DEFAULT_CACHE_DIR,DEFAULT_VAULT_FILE)),
      ("listen_addr".to_string(),DEFAULT_LISTEN_ADDR.to_string()),
      ("secure".to_string(),DEFAULT_LISTEN_SECURE.to_string()),
      ("cert".to_string(),DEFAULT_LISTEN_CERT.to_string()),
      ("key".to_string(),DEFAULT_LISTEN_KEY.to_string()),
      ("server_title".to_string(),DEFAULT_APRON_SERVER_TITLE.to_string()),
      ("server_description".to_string(),DEFAULT_APRON_SERVER_DESCRIPTION.to_string()),
      ("server_welcome".to_string(),DEFAULT_APRON_SERVER_WELCOME.to_string()),
      ("default_room_title".to_string(),DEFAULT_APRON_ROOM_TITLE.to_string()),
      ("default_room_description".to_string(),DEFAULT_APRON_ROOM_DESCRIPTION.to_string()),
    ]),
    file: Some((DEFAULT_CONFIG_DIR.to_string(),DEFAULT_CONFIG_FILE.to_string())),
    ignore: vec![
      "--server".to_string(),
      "--help".to_string(),
      "-h".to_string(),
      "--version".to_string(),
      "-V".to_string(),
    ],
    arguments: Vec::new(),
    switches: HashMap::from([
      ("--clean-cache".to_string(),ConfigFlag::new("clean_cache",false,Some("true"))),
      ("--insecure".to_string(),ConfigFlag::new("secure",false,Some("false"))),
      ("--secure".to_string(),ConfigFlag::new("secure",false,Some("true"))),
    ]),
    flags: HashMap::new(),
  };
  configurator.to_config()
}
