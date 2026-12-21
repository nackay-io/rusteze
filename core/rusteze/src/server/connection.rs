use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use rusteze_http::{FrozenBuf, HttpReader, Request, HttpRead};
use crate::Router;
use crate::server::client::Client;

// Revoir le temps à la baisse
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Connection<S: Read + Write> {
    client: Client,
    reader: HttpReader<S>,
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
            reader: HttpReader::new(stream),
            frozen_buf: FrozenBuf::new(),
        })
    }
}

impl<S: Read + Write> Connection<S> {
    pub fn handle_client(&mut self, router: &Router) -> Result<(), String> {
        loop {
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

            if let Err(e) = response.send(self.reader.get_mut(), keep_alive) {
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
        self.reader.buf_mut().consume();
        if !self.reader.ensure_has_data().map_err(|_| "Erreur lors de la lecture")? {
            return Err("Connection closed".to_string())
        }

        Ok(Request::parse(&mut self.reader, &mut self.frozen_buf).map_err(|_| "Erreur durant le parsing de la request")?)
    }
}