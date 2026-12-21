use std::fmt;
use std::io;
use std::str::Utf8Error;
use std::string::FromUtf8Error;
use crate::StatusCode;

#[derive(Debug)]
pub enum HttpError {
    // Transport & Buffer
    Io(io::Error),
    UnexpectedEof,
    PayloadTooLarge,
    InvalidBufferState(&'static str),
    // Encoding
    InvalidUtf8(Utf8Error),
    // HTTP Parsing
    BadRequest(&'static str),
    Multipart(MultipartError),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::UnexpectedEof => write!(f, "Stream ended unexpectedly"),
            Self::PayloadTooLarge => write!(f, "Request or buffer limit exceeded"),
            Self::InvalidBufferState(msg) => write!(f, "Invalid buffer state: {msg}"),
            Self::InvalidUtf8(e) => write!(f, "Invalid UTF-8: {e}"),
            Self::BadRequest(e) => write!(f, "Bad request: {e}"),
            Self::Multipart(e) => write!(f, "Multipart failed: {e}")
        }
    }
}

impl HttpError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::PayloadTooLarge | Self::Multipart(MultipartError::ExceededContentLength) => {
                StatusCode::PayloadTooLarge // 413
            }
            Self::Io(_) | Self::InvalidBufferState(_) => {
                StatusCode::InternalServerError // 500
            }
            _ => StatusCode::BadRequest, // 400
        }
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::InvalidUtf8(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for HttpError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<Utf8Error> for HttpError {
    fn from(err: Utf8Error) -> Self {
        Self::InvalidUtf8(err)
    }
}

impl From<FromUtf8Error> for HttpError {
    fn from(err: FromUtf8Error) -> Self {
        Self::InvalidUtf8(err.utf8_error())
    }
}

impl From<MultipartError> for HttpError {
    fn from(err: MultipartError) -> Self {
        Self::Multipart(err)
    }
}

#[derive(Debug)]
pub enum MultipartError {
    Aborted,
    InvalidBoundary,
    ExceededContentLength,
}

impl fmt::Display for MultipartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Aborted => write!(f, "Finally aborted"),
            Self::InvalidBoundary => write!(f, "Boundary rule unrespected"),
            Self::ExceededContentLength => write!(f, "Body is larger than announced")
        }
    }
}