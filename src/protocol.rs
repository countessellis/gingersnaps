use crossbeam_channel::Sender;
use serde_json::Value;

use crate::apron::*;

///////////// ServerRequest

#[derive(Debug, Clone)]
pub struct ServerRequest {
  pub command: String,
  pub args:    ServerArgs,
  pub sender:  Sender<ServerResponse>,
}

///////////// ServerArgs

#[derive(Debug, Clone)]
pub enum ServerArgs {
  Bytes(Vec<u8>),
  ChatHistory(Vec<ApronFrame>),
  ChatFrame((Option<ApronId>,ApronFrame)),
  ChatRoom((ApronRoom,Vec<ApronFrame>)),
  ChatUser((Option<ApronId>,ApronUser)),
  ChatId(ApronId),
  Id(u64),
  Text(String),
  None,
}

///////////// ServerResponse

#[derive(Debug, Clone)]
pub enum ServerResponse {
  Bytes(Vec<u8>),
  ChatError(ApronError),
  ChatFrame(ApronFrame),
  ChatHistory(Vec<ApronFrame>),
  ChatId(ApronId),
  ChatLogs(Vec<ApronLog>),
  ChatRoom((ApronRoom,Vec<ApronFrame>)),
  ChatResult(ApronResult<Value>),
  ChatUser(ApronUser),
  Id(u64),
  Text(String),
  Error(String),
  None,
}
