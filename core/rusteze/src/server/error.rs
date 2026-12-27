use std::fmt;
use std::io;
use rusteze_http::{HttpError, StatusCode};

#[derive(Debug)]
pub enum ServerError {
    Io(io::Error),
    ConnectionClosed,
    Http(HttpError),
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerError::Io(e) => write!(f, "IO error: {e}"),
            ServerError::ConnectionClosed => write!(f, "Connection closed by client"),
            ServerError::Http(e) => write!(f, "HTTP error: {e}"),
        }
    }
}

impl std::error::Error for ServerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServerError::Io(e) => Some(e),
            ServerError::Http(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ServerError {
    fn from(err: io::Error) -> Self {
        ServerError::Io(err)
    }
}

impl From<HttpError> for ServerError {
    fn from(err: HttpError) -> Self {
        ServerError::Http(err)
    }
}