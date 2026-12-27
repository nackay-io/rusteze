use std::net::{IpAddr, TcpStream};
use crate::server::error::ServerError;

#[derive(Debug)]
pub struct Client {
    pub addr: IpAddr,
    pub port: u16,
}

impl Client {
    pub fn from_stream(stream: &TcpStream) -> Result<Self, ServerError> {
        let socket_addr = stream.peer_addr()?;

        let port = socket_addr.port();
        let addr = socket_addr.ip();

        Ok(Client{
            addr,
            port
        })
    }
}