use serde::{Deserialize,Serialize};

use super::*;

///////////// ApronBody

#[derive(Debug,Clone,Default,PartialEq,Eq,Serialize,Deserialize)]
pub struct ApronBody {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub text:     Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub format:   Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub mentions: Option<Vec<String>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub embeds:   Option<Vec<ApronEmbed>>,
}
