use serde::{Deserialize,Serialize};

use super::*;

///////////// ApronEmbed

#[derive(Debug,Clone,Default,PartialEq,Eq,Serialize,Deserialize)]
pub struct ApronEmbed {
  pub kind:     String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub embed_id: Option<ApronId>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub title:    Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub url:      Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub og:       Option<ApronOpenGraph>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub height:   Option<u64>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub html:     Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub output:   Option<String>,
}
