use std::net::{IpAddr, TcpListener, TcpStream};

use rusteze_http::{Body, Headers, HttpVersion, Method, Request, RequestLine, Response};
use crate::router::Router;
use rusteze_http::{HttpBuffer, FrozenBuf};

use std::time::Duration;
use crate::stream;

pub struct StreamListener;

impl StreamListener {
    pub fn listen(listener: TcpListener, router: &Router) {
        for stream in listener.incoming() {
            Self::handle_connection(stream, router);
        }
    }
    fn handle_connection(stream: Result<TcpStream, std::io::Error>, router: &Router) {
        match stream {
            Ok(stream) => {
                let mut connection = match Connection::new(stream) {
                    Ok(conn) => conn,
                    Err(e) => {
                        eprintln!("Erreur lors de l'initialisation de la connexion: {}", e);
                        return;
                    }
                };

                match connection.handle_client(router) {
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!("Erreur lors de la reception du client: {}", e);
                    }
                }
            }
            Err(e) => {
                eprintln!("Connection failed : {}", e);
            }
        }
    }
}

#[derive(Debug)]
pub struct Client {
    pub addr: IpAddr,
    pub port: u16,
}

impl Client {
    pub fn from_stream(stream: &TcpStream) -> Result<Self, String> {
        let socket_addr = stream.peer_addr()
            .map_err(|e| e.to_string())?;

        let port = socket_addr.port();
        let addr = socket_addr.ip();

        Ok(Client{
            addr,
            port
        })
    }
}

pub struct Connection {
    stream: TcpStream,
    client: Client,
    sliding_buf: HttpBuffer,
    frozen_buf: FrozenBuf,
}

impl Connection {
    fn initialize(stream: TcpStream) -> Result<TcpStream, String> {
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
        stream.set_write_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
        Ok(stream)
    }

    pub fn new(stream: TcpStream) -> Result<Self, String> {
        let stream = Self::initialize(stream)?;
        let client = Client::from_stream(&stream)?;
        let sliding_buf = HttpBuffer::new(stream.try_clone().map_err(|e| e.to_string())?);
        let frozen_buf = FrozenBuf::new();
        Ok(Self {
            stream,
            client,
            sliding_buf,
            frozen_buf,
        })
    }

    fn send(&mut self, response: Response) -> ()  {
        if let Err(e) = response.send(&mut self.stream) {
            eprintln!("Failed to send response: {}", e);
        }
    }

    pub fn handle_client(&mut self, router: &Router) -> Result<(), String> {
        loop {
            // 1. Lire et parser la requête suivante
            let request = match self.handle_next_request() {
                Ok(req) => req,
                Err(e) => {
                    return Err(e);
                }
            };

            let keep_alive = request.should_keep_alive();

            let response = router.handle_request(request);
            self.send(response);

            // let keep_alive = request.should_keep_alive() && request.body.drain().is_ok();

            if !keep_alive {
                break;
            }
        }
        Ok(())
    }

    pub fn handle_next_request(&mut self) -> Result<Request<'_>, String> {
        self.sliding_buf.consume();

        let end = self.sliding_buf.fill_until(b"\r\n\r\n")?;
        self.frozen_buf.reload(self.sliding_buf.as_bytes(end)?);
        let raw_headers = self.frozen_buf.as_str()?;
        self.sliding_buf.consume();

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