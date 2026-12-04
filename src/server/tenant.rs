use crossbeam_channel::{unbounded,Sender};
use std::{
  collections::HashMap,
};
use tiny_http::Request;

use crate::collections::Config;

use crate::apron::*;
use crate::protocol::*;

///////////// Tenants

#[derive(Clone,Debug)]
pub(crate) struct Tenants {
  pub(crate) hosts:  HashMap<String,String>,
  pub(crate) labels: HashMap<String,Sender<ProcessRequest>>,
}

impl Tenants {
  pub(crate) fn new(config: &Config) -> Self {
    let tenants: String = config.get("tenants");
    let mut hosts:  HashMap<String,String> = HashMap::new();
    let mut labels: HashMap<String,Sender<ProcessRequest>> = HashMap::new();
    let (tx,rx) = unbounded::<ProcessRequest>();
    match ApronStore::init(&config,rx) {
      Ok(()) => {
        log::info!("Initialized Apron Store for default tenant.");
        labels.insert("default".to_string(),tx);
        for host in config.get("hostnames").split(",") {
          if !host.is_empty() { hosts.insert(host.to_string(),"default".to_string()); }
        }
      },
      Err(err) => {
        log::error!("Failed to initialized Apron Store for default tenant: {}",err);
      },
    }
    for tenant in tenants.split(",") {
      let parts: Vec<&str> = tenant.split(".").collect();
      let mut tenant_config: Config = config.clone();
      tenant_config.from_file(&tenant_config.get("config_dir"),&tenant.to_string());
      let label = match tenant_config.get("tenant_name") {
        label if label.is_empty() => parts[0].to_string(),
        label => label,
      };
      tenant_config.set(&"cache_dir".to_string(),&format!("{}/{}",config.get("cache_dir"),label));
      log::debug!("{}",tenant_config);
      let (tx,rx) = unbounded::<ProcessRequest>();
      match ApronStore::init(&tenant_config,rx) {
        Ok(()) => {
          log::info!("Initialized Apron Store for tenant '{}'.",label);
          labels.insert(label.clone(),tx);
          for host in tenant_config.get("hostnames").split(",") {
            if !host.is_empty() { hosts.insert(host.to_string(),label.to_string()); }
          }
        },
        Err(err) => {
          log::error!("Failed to initialized Apron Store for tenant '{}': {}",label,err);
        },
      }
    }
    log::debug!("{:?}\n{:?}",hosts,labels.keys());
    Self {
      hosts: hosts,
      labels: labels,
    }
  }

  pub(crate) fn by_request(&self, request: &Request) -> Option<Sender<ProcessRequest>> {
    let host: Option<String> = request.headers().iter().find(|h| h.field.equiv("Host")).map(|h| {
      let parts: Vec<&str> = h.value.as_str().split(":").collect();
      parts[0].to_string()
    });
    log::debug!("{:?}",host);
    let label: Option<String> = {
      let url = request.url();
      let parts: Vec<&str> = url.split(['?','#']).collect();
      if parts.len() == 0 {
        None
      } else {
        let path: &str = parts[0].strip_prefix("http:/").unwrap_or(parts[0]).strip_prefix("https:/").unwrap_or(parts[0]);
        if path.starts_with('/') {
          let parts: Vec<&str> = path.split("/").collect();
          if parts.len() == 0 {
            None
          } else {
            if parts[1].trim().is_empty() {
              None
            } else {
              Some(parts[1].trim().to_string())
            }
          }
        } else {
          None
        }
      }
    };
    if let Some(host) = host && self.hosts.contains_key(&host) {
      log::debug!("Found hostname {}.",host);
      return self.by_hostname(&host);
    }
    if let Some(label) = label {
      log::debug!("Found label {}.",label);
      return self.by_label(&label);
    }
    self.by_label(&"default".to_string())
  }

  pub(crate) fn by_hostname(&self, host: &String) -> Option<Sender<ProcessRequest>> {
    log::debug!("Looking for tenant for hostname {}.",host);
    if let Some(label) = self.hosts.get(host) {
      self.by_label(&label)
    } else {
      self.by_label(&"default".to_string())
    }
  }

  pub(crate) fn by_label(&self, label: &String) -> Option<Sender<ProcessRequest>> {
    log::debug!("Looking for tenant for label {}.",label);
    if let Some(tenant) = self.labels.get(label) {
      Some(tenant.clone())
    } else {
      None
    }
  }
}

