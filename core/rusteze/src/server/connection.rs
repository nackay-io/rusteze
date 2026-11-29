use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use rusteze_http::{Body, FrozenBuf, Headers, HttpBuffer, Request, RequestLine, HttpReader};
use crate::Router;
use crate::server::client::Client;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Connection<R: Read + Write> {
    client: Client,
    sliding_buf: HttpBuffer<R>,
    frozen_buf: FrozenBuf,
}

impl Connection<TcpStream> {
    fn configure_socket(stream: &TcpStream) -> Result<(), String> {
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(DEFAULT_TIMEOUT)).map_err(|e| e.to_string())?;
        stream.set_write_timeout(Some(DEFAULT_TIMEOUT)).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn new(stream: TcpStream) -> Result<Self, String> {
        Self::configure_socket(&stream)?;
        let client = Client::from_stream(&stream)?;

        Ok(Self {
            client,
            sliding_buf: HttpBuffer::new(stream),
            frozen_buf: FrozenBuf::new(),
        })
    }
}

impl<R: Read + Write> Connection<R> {
    pub fn handle_client(&mut self, router: &Router) -> Result<(), String> {
        loop {
            // 1. Lire et parser la requête suivante
            let mut request = match self.handle_next_request() {
                Ok(req) => req,
                Err(e) if e == "Connection closed" => return Ok(()),
                Err(e) => {
                    // renvoyer une réponse si ce n'est pas une erreur réseau
                    return Err(e);
                }
            };

            let response = router.handle_request(&mut request);

            let keep_alive = request.should_keep_alive() && request.body.drain().is_ok();

            if let Err(e) = response.send(self.sliding_buf.get_mut(), keep_alive) {
                eprintln!("Failed to send response: {}", e);
                break;
            }

            if !keep_alive {
                break;
            }
        }
        Ok(())
    }

    pub fn handle_next_request(&mut self) -> Result<Request<'_>, String> {
        self.sliding_buf.consume();
        if !self.sliding_buf.ensure_has_data()? {
            println!("fermé");
            return Err("Connection closed".to_string())
        }

        let end = self.sliding_buf.fill_until(b"\r\n\r\n")?;
        self.frozen_buf.reload(self.sliding_buf.as_bytes(end)?);
        self.sliding_buf.consume();
        let raw_headers = self.frozen_buf.as_str()?;

        let (rl_str, headers_str) = raw_headers
            .split_once("\r\n")
            .ok_or_else(|| "Request malformed".to_string())?;

        let request_line = RequestLine::parse(rl_str)?;
        let headers = Headers::parse(headers_str);

        let body = Request::has_body(&request_line.method, &headers)
            .map(|len| Body::parse(&mut self.sliding_buf, len, headers.get_content_type().unwrap_or_default()))
            .transpose()?
            .unwrap_or(Body::Empty);

        Ok(Request::new(request_line, headers, body))
    }
}