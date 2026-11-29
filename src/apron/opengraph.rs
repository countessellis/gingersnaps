use serde::{Deserialize,Serialize};

///////////// ApronOpenGraph

#[derive(Debug,Clone,Default,PartialEq,Eq,Serialize,Deserialize)]
pub struct ApronOpenGraph {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub site_name: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub image: Option<ApronOgMedia>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub video: Option<ApronOgMedia>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub audio: Option<ApronOgMedia>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApronOgMedia {
  pub url: String,
  #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
  pub media_type: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub width: Option<u32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub height: Option<u32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub alt: Option<String>,
}

