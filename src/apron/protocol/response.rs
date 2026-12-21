use serde_json::Value;

use crate::apron::*;

///////////// ApronResponse

#[derive(Debug, Clone)]
pub enum ApronResponse {
  Bytes(Vec<u8>),
  ChatError(ApronError),
  ChatFrame(ApronFrame),
  ChatHistory(ApronHistory),
  ChatId(ApronId),
  ChatLogs(Vec<ApronLog>),
  ChatRoom((ApronRoom,ApronMessages)),
  ChatResult(ApronResult<Value>),
  ChatUser((ApronUser,Option<ApronToken>)),
  Id(u64),
  Text(String),
  Error(String),
  Exit,
  None,
}
