use std::io::{self,Cursor,Read,Write};
use std::net::{SocketAddr,TcpStream};
use std::time::Duration;
use tungstenite::{protocol::Role, WebSocket};

///////////// IoStream

pub(crate) trait IoStream: Read + Write + Send + 'static {
  fn set_read_timeout(&self, duration: Option<Duration>) -> io::Result<()>;

  fn set_write_timeout(&self, duration: Option<Duration>) -> io::Result<()>;

  fn peer_addr(&self) -> io::Result<SocketAddr>;
}

impl IoStream for TcpStream {
  fn set_read_timeout(&self, duration: Option<Duration>) -> io::Result<()> {
    TcpStream::set_read_timeout(self,duration)
  }

  fn set_write_timeout(&self, duration: Option<Duration>) -> io::Result<()> {
    TcpStream::set_write_timeout(self,duration)
  }

  fn peer_addr(&self) -> io::Result<SocketAddr> {
    TcpStream::peer_addr(self)
  }
}

pub(crate) struct HttpRequest {
  pub method: String,
  pub url: String,
  pub headers: Vec<(String, String)>,
  pub remote_addr: Option<SocketAddr>,
  stream: Box<dyn IoStream>,
  leftover: Vec<u8>,
}

impl HttpRequest {
  pub fn from_stream(mut stream: Box<dyn IoStream>) -> io::Result<Self> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let remote_addr = stream.peer_addr().ok();
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    let header_end = loop {
      let n = stream.read(&mut tmp)?;
      if n == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "EOF before headers"));
      }
      buf.extend_from_slice(&tmp[..n]);
      let mut headers = [httparse::EMPTY_HEADER; 64];
      let mut req = httparse::Request::new(&mut headers);
      match req.parse(&buf) {
        Ok(httparse::Status::Complete(len)) => break len,
        Ok(httparse::Status::Partial) => {
          if buf.len() > 8192 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Headers too large"));
          }
        }
        Err(_) => {
          return Err(io::Error::new(io::ErrorKind::InvalidData, "Malformed HTTP"));
        }
      }
    };
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    req.parse(&buf[..header_end]).unwrap();
    let method = req.method.unwrap_or("GET").to_string();
    let url = req.path.unwrap_or("/").to_string();
    let owned_headers = req.headers.iter().map(|h| { (h.name.to_string(),String::from_utf8_lossy(h.value).trim().to_string()) }).collect();
    let leftover = buf[header_end..].to_vec();
    Ok(Self {
      method:      method,
      url:         url,
      headers:     owned_headers,
      remote_addr: remote_addr,
      stream:      stream,
      leftover:    leftover,
    })
  }

  pub fn header(&self, name: &str) -> Option<&str> {
    self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
  }

  pub fn respond(mut self, status: u16, status_text: &str, content_type: &str, body: &[u8]) -> io::Result<()> {
    let header = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",status,status_text,content_type,body.len());
    self.stream.write_all(header.as_bytes())?;
    self.stream.write_all(body)?;
    self.stream.flush()
  }

  pub fn upgrade_websocket(mut self, accept_key: &str, server_header: &str, read_timeout: Duration) -> io::Result<WebSocket<Box<dyn IoStream>>> {
    let response = format!(
      "HTTP/1.1 101 Switching Protocols\r\n\
      Upgrade: websocket\r\n\
      Connection: Upgrade\r\n\
      Sec-WebSocket-Accept: {}\r\n\
      Server: {}\r\n\r\n",
      accept_key, server_header
    );
    self.stream.write_all(response.as_bytes())?;
    self.stream.flush()?;
    self.stream.set_read_timeout(Some(read_timeout))?;
    let combined: Box<dyn IoStream> = if self.leftover.is_empty() {
      self.stream
    } else {
      Box::new(LeftoverStream { leftover: Cursor::new(self.leftover), stream: self.stream })
    };
    Ok(WebSocket::from_raw_socket(combined,Role::Server,None))
  }
}

struct LeftoverStream {
  leftover: Cursor<Vec<u8>>,
  stream: Box<dyn IoStream>,
}

impl Read for LeftoverStream {
  fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
    let n = self.leftover.read(buf)?;
    if n > 0 { return Ok(n); }
    self.stream.read(buf)
  }
}

impl Write for LeftoverStream {
  fn write(&mut self, buf: &[u8]) -> io::Result<usize> { self.stream.write(buf) }

  fn flush(&mut self) -> io::Result<()> { self.stream.flush() }
}

impl IoStream for LeftoverStream {
  fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> { self.stream.set_read_timeout(dur) }

  fn set_write_timeout(&self, dur: Option<Duration>) -> io::Result<()> { self.stream.set_write_timeout(dur) }

  fn peer_addr(&self) -> io::Result<SocketAddr> { self.stream.peer_addr() }
}

