use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use rusteze_http::{FrozenBuf, HttpBuffer, Request, HttpReader};
use crate::Router;
use crate::server::client::Client;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Connection<S: Read + Write> {
    client: Client,
    sliding_buf: HttpBuffer<S>,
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

impl<S: Read + Write> Connection<S> {
    pub fn handle_client(&mut self, router: &Router) -> Result<(), String> {
        loop {
            // 1. Lire et parser la requête suivante
            let mut request = match self.handle_next_request() {
                Ok(req) => req,
                Err(e) if e == "Connection closed" => return Ok(()),
                Err(e) => {
                    // TODO renvoyer une réponse si ce n'est pas une erreur réseau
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
            return Err("Connection closed".to_string())
        }

        Ok(Request::parse(&mut self.sliding_buf, &mut self.frozen_buf)?)
    }
}