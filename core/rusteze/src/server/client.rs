use std::net::{IpAddr, TcpStream};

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