use crossbeam_channel::Sender;
use serde_json::Value;

use crate::apron::*;

///////////// ProcessRequest

#[derive(Debug, Clone)]
pub struct ProcessRequest {
  pub command: String,
  pub args:    ProcessArgs,
  pub sender:  Sender<ProcessResponse>,
}

///////////// ProcessArgs

#[derive(Debug, Clone)]
pub enum ProcessArgs {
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

///////////// ProcessResponse

#[derive(Debug, Clone)]
pub enum ProcessResponse {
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
  Exit,
  None,
}
