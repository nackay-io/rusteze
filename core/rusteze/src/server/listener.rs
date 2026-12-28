use std::net::TcpListener;
use crate::route::router::{Router, PLUGGED_ROUTES};
use crate::server::stream::StreamListener;

pub struct Listener {
    port: String,
    router: Router,
}

impl Listener {

    fn new(port: &str) -> Self{
        Listener {
            port: String::from(port),
            router: Router::new(),
        }
    }

    fn listener(&self) -> Result<TcpListener, std::io::Error> {
        let address = format!("127.0.0.1:{}", self.port);
        let listener = Self::bind(address)?;
        println!("Server launched at http://localhost:{}", listener.local_addr()?.port());
        Ok(listener)
    }

    fn bind(address: String) -> Result<TcpListener, std::io::Error> {
        match TcpListener::bind(address) {
            Ok(listener) => Ok(listener),
            Err(e) => {
                println!("Binding failed : {}", e);
                Err(e)
            }
        }
    }

    pub fn launch(port: &str) {
        let mut server = Self::new(port);
        server.router.register_static_routes(&PLUGGED_ROUTES);
        match server.listener() {
            Ok(listener) => StreamListener::listen(listener, &server.router),
            Err(e) => eprintln!("Could not start server: {}", e),
        }
    }
}