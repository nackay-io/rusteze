use std::net::{TcpListener, TcpStream};

use rusteze_http::{Request, RequestBuffer};
use crate::router::Router;
use rusteze_http::DynBuf;

pub struct StreamListener;

impl StreamListener {
    pub fn listen(listener: TcpListener, router: &Router) {
        for stream in listener.incoming() {
            Self::handle(stream, router);
        }
    }
    fn handle(stream: Result<TcpStream, std::io::Error>, router: &Router) {
        match stream {
            Ok(mut stream) => {
                // Mettre ces instructions dans une fonction du middleware
                let mut buffer = RequestBuffer::new();
                let request = match Request::parse(&mut stream, &mut buffer) {
                    Ok(request) => request,
                    Err(error) => {
                        eprintln!("{error}");
                        return;
                    }
                };

                let response = router.handle_request(request);

                if let Err(e) = response.send(&mut stream) {
                    eprintln!("Failed to send response: {}", e);
                }

                // let mut buffer = [0; 4096];
                // stream.read(&mut buffer).unwrap();
                // println!("{}", String::from_utf8_lossy(&buffer));
                // let request = "fzfz";

            }
            Err(e) => {
                eprintln!("Connection failed : {}", e);
            }
        }
    }
}