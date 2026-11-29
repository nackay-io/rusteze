use std::net::{IpAddr, TcpListener, TcpStream};

use crate::router::Router;
use crate::server::connection::Connection;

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

