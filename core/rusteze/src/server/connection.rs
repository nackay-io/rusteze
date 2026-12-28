use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use rusteze_http::{FrozenBuf, HttpReader, Request, HttpRead, Response};
use crate::{respond_error, Router};
use crate::server::client::Client;
use crate::server::error::ServerError;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(4);

pub struct Connection<S: Read + Write> {
    client: Client,
    reader: HttpReader<S>,
    frozen_buf: FrozenBuf,
}

impl Connection<TcpStream> {
    fn configure_socket(stream: &TcpStream) -> Result<(), ServerError> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(DEFAULT_TIMEOUT))?;
        stream.set_write_timeout(Some(DEFAULT_TIMEOUT))?;
        Ok(())
    }

    pub fn new(stream: TcpStream) -> Result<Self, ServerError> {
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
    pub fn handle_client(&mut self, router: &Router) -> Result<(), ServerError> {
        loop {
            let mut request = match self.handle_next_request() {
                Ok(req) => req,
                Err(ServerError::ConnectionClosed) => break,
                Err(ServerError::Http(e)) => {
                    self.send_response(respond_error!(e.status_code(), msg: e), false)?;
                    break;
                }
                Err(e) => {
                    return Err(e);
                }
            };

            let response = router.catch(&mut request)
                .version(request.version());

            let keep_alive = request.should_keep_alive()
                && request.drain().is_ok()
                && response.should_keep_alive();

            self.send_response(response, keep_alive)?;

            if !keep_alive {
                break;
            }
        }
        Ok(())
    }

    pub fn handle_next_request(&mut self) -> Result<Request<'_>, ServerError> {
        self.reader.buf_mut().consume();
        if !self.reader.ensure_has_data()? {
            return Err(ServerError::ConnectionClosed)
        }

        Ok(Request::parse(&mut self.reader, &mut self.frozen_buf)?)
    }

    fn send_response(&mut self, response: Response, keep_alive: bool) -> std::io::Result<()> {
        response.keep_alive(keep_alive)
            .write_to(self.reader.get_mut())
    }
}