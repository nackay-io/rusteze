mod request;
mod response;
mod utils;
mod uri;
mod parser;

use std::str::FromStr;

pub use utils::buffer::{HttpReader, FrozenBuf, HttpRead};
pub use request::{Method, Request};
pub use parser::request_line::RequestLine;
pub use parser::headers::{Headers, HeaderName};
pub use parser::body::{Body, BodyReader};
pub use uri::fmt::part::{Path, Segments};
pub use uri::fmt::from_param::FromParam;
pub use response::{respond_html, Response};
pub use uri::fmt::percent_encoding::{UriCodecExt, UriDecodeError};
pub use utils::reader::DynBuf;
use crate::parser::body::{Boundary};
use crate::parser::error::HttpError;
use crate::parser::headers::HeaderValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpVersion {
    Prior,
    Http1_0,
    Http1_1,
    Http2,
    Http3,
}

impl HttpVersion {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Prior => "<<HTTP/1.0",
            Self::Http1_0 => "HTTP/1.0",
            Self::Http1_1 => "HTTP/1.1",
            Self::Http2 => "HTTP/2",
            Self::Http3 => "HTTP/3",
        }
    }
}

impl FromStr for HttpVersion {
    type Err = String;
    fn from_str(version_str: &str) -> Result<Self, Self::Err> {
        match version_str.trim() {
            "HTTP/0.9" | "HTTP/0.8" => Ok(Self::Prior),
            "HTTP/1.1" => Ok(Self::Http1_1),
            "HTTP/1.0" => Ok(Self::Http1_0),
            "HTTP/2" => Ok(Self::Http2),
            "HTTP/3" => Ok(Self::Http3),
            _ => Err(format!("Non-supported http version: {}", version_str)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentType {
    TextHtml,
    TextPlain,
    TextCss,
    ApplicationJson,
    ApplicationJavascript,
    ApplicationOctetStream,
    ImagePng,
    ImageJpeg,
    ImageGif,
    ImageSvg,
    ApplicationXWwwFormUrlEncoded,
    MultipartFormData(Boundary),
}

macro_rules! match_content_types {
    ($val:expr; {
        $(
            $variant:ident $(($param:ident))? => $result:expr
        ),* $(,)?
    }) => {
        match $val {
            $(
                ContentType::$variant $(($param))? => $result.to_string(),
            )*
        }
    };
}

impl ContentType {
    pub fn as_str(&self) -> String {
        match_content_types!(self; {
            TextHtml => "text/html; charset=utf-8",
            TextPlain => "text/plain; charset=utf-8",
            TextCss => "text/css; charset=utf-8",
            ApplicationJson => "application/json; charset=utf-8",
            ApplicationJavascript => "application/javascript; charset=utf-8",
            ApplicationOctetStream => "application/octet-stream",
            ImagePng => "image/png",
            ImageJpeg => "image/jpeg",
            ImageGif => "image/gif",
            ImageSvg => "image/svg+xml",
            ApplicationXWwwFormUrlEncoded => "application/x-www-form-urlencoded",
            MultipartFormData(boundary) => format!("multipart/form-data; boundary={}", boundary.as_str()),
        })
    }

    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "html" | "htm" => Self::TextHtml,
            "css" => Self::TextCss,
            "js" => Self::ApplicationJavascript,
            "json" => Self::ApplicationJson,
            "png" => Self::ImagePng,
            "jpg" | "jpeg" => Self::ImageJpeg,
            "gif" => Self::ImageGif,
            "svg" => Self::ImageSvg,
            "txt" => Self::TextPlain,
            _ => Self::ApplicationOctetStream,
        }
    }

    fn from_header(header: HeaderValue) -> Result<ContentType, HttpError> {
        let mime = header.value();
        if mime.eq_ignore_ascii_case("text/html") {
            Ok(Self::TextHtml)
        } else if mime.eq_ignore_ascii_case("text/css") {
            Ok(Self::TextCss)
        } else if mime.eq_ignore_ascii_case("application/json") {
            Ok(Self::ApplicationJson)
        } else if mime.eq_ignore_ascii_case("application/javascript") {
            Ok(Self::ApplicationJavascript)
        } else if mime.eq_ignore_ascii_case("image/png") {
            Ok(Self::ImagePng)
        } else if mime.eq_ignore_ascii_case("image/jpeg") {
            Ok(Self::ImageJpeg)
        } else if mime.eq_ignore_ascii_case("image/svg+xml") {
            Ok(Self::ImageSvg)
        } else if mime.eq_ignore_ascii_case("text/plain") {
            Ok(Self::TextPlain)
        } else if mime.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
            Ok(Self::ApplicationXWwwFormUrlEncoded)
        } else if mime.eq_ignore_ascii_case("multipart/form-data") {
            Self::multipart(header)
        } else {
            Ok(Self::default())
        }
    }

    fn multipart(raw: HeaderValue) -> Result<ContentType, HttpError> {
        let boundary = raw.param(Boundary::BOUNDARY_PARAM).ok_or_else(|| HttpError::BadRequest("Missing boundary parameters"))?;
        Ok(Self::MultipartFormData(Boundary::from_bytes(boundary.as_bytes())?))
    }
}

impl FromStr for ContentType {
    type Err = HttpError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        ContentType::from_header(HeaderValue::new(raw))
    }
}

impl Default for ContentType {
    fn default() -> Self {
        ContentType::ApplicationOctetStream
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusCode {
    // --- 1xx Informational (Informations) ---
    Continue = 100,
    SwitchingProtocols = 101,
    Processing = 102,
    EarlyHints = 103,

    // --- 2xx Success (Succès) ---
    Ok = 200,
    Created = 201,
    Accepted = 202,
    NonAuthoritativeInformation = 203,
    NoContent = 204,
    ResetContent = 205,
    PartialContent = 206,
    MultiStatus = 207,
    AlreadyReported = 208,
    IMUsed = 226,

    // --- 3xx Redirection (Redirections) ---
    MultipleChoices = 300,
    MovedPermanently = 301,
    Found = 302,
    SeeOther = 303,
    NotModified = 304,
    UseProxy = 305, // Obsolète mais officiel
    TemporaryRedirect = 307,
    PermanentRedirect = 308,

    // --- 4xx Client Error (Erreurs du client) ---
    BadRequest = 400,
    Unauthorized = 401,
    PaymentRequired = 402,
    Forbidden = 403,
    NotFound = 404,
    MethodNotAllowed = 405,
    NotAcceptable = 406,
    ProxyAuthenticationRequired = 407,
    RequestTimeout = 408,
    Conflict = 409,
    Gone = 410,
    LengthRequired = 411,
    PreconditionFailed = 412,
    PayloadTooLarge = 413,
    UriTooLong = 414,
    UnsupportedMediaType = 415,
    RangeNotSatisfiable = 416,
    ExpectationFailed = 417,
    ImATeapot = 418, // Le fameux poisson d'avril RFC 2324
    MisdirectedRequest = 421,
    UnprocessableEntity = 422,
    Locked = 423,
    FailedDependency = 424,
    TooEarly = 425,
    UpgradeRequired = 426,
    PreconditionRequired = 428,
    TooManyRequests = 429,
    RequestHeaderFieldsTooLarge = 431,
    UnavailableForLegalReasons = 451,

    // --- 5xx Server Error (Erreurs du serveur) ---
    InternalServerError = 500,
    NotImplemented = 501,
    BadGateway = 502,
    ServiceUnavailable = 503,
    GatewayTimeout = 504,
    HttpVersionNotSupported = 505,
    VariantAlsoNegotiates = 506,
    InsufficientStorage = 507,
    LoopDetected = 508,
    NotExtended = 510,
    NetworkAuthenticationRequired = 511,
}

impl StatusCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Continue => "Continue",
            Self::SwitchingProtocols => "Switching Protocols",
            Self::Processing => "Processing",
            Self::EarlyHints => "Early Hints",

            Self::Ok => "OK",
            Self::Created => "Created",
            Self::Accepted => "Accepted",
            Self::NonAuthoritativeInformation => "Non-Authoritative Information",
            Self::NoContent => "No Content",
            Self::ResetContent => "Reset Content",
            Self::PartialContent => "Partial Content",
            Self::MultiStatus => "Multi-Status",
            Self::AlreadyReported => "Already Reported",
            Self::IMUsed => "IM Used",

            Self::MultipleChoices => "Multiple Choices",
            Self::MovedPermanently => "Moved Permanently",
            Self::Found => "Found",
            Self::SeeOther => "See Other",
            Self::NotModified => "Not Modified",
            Self::UseProxy => "Use Proxy",
            Self::TemporaryRedirect => "Temporary Redirect",
            Self::PermanentRedirect => "Permanent Redirect",

            Self::BadRequest => "Bad Request",
            Self::Unauthorized => "Unauthorized",
            Self::PaymentRequired => "Payment Required",
            Self::Forbidden => "Forbidden",
            Self::NotFound => "Not Found",
            Self::MethodNotAllowed => "Method Not Allowed",
            Self::NotAcceptable => "Not Acceptable",
            Self::ProxyAuthenticationRequired => "Proxy Authentication Required",
            Self::RequestTimeout => "Request Timeout",
            Self::Conflict => "Conflict",
            Self::Gone => "Gone",
            Self::LengthRequired => "Length Required",
            Self::PreconditionFailed => "Precondition Failed",
            Self::PayloadTooLarge => "Payload Too Large",
            Self::UriTooLong => "URI Too Long",
            Self::UnsupportedMediaType => "Unsupported Media Type",
            Self::RangeNotSatisfiable => "Range Not Satisfiable",
            Self::ExpectationFailed => "Expectation Failed",
            Self::ImATeapot => "I'm a teapot",
            Self::MisdirectedRequest => "Misdirected Request",
            Self::UnprocessableEntity => "Unprocessable Entity",
            Self::Locked => "Locked",
            Self::FailedDependency => "Failed Dependency",
            Self::TooEarly => "Too Early",
            Self::UpgradeRequired => "Upgrade Required",
            Self::PreconditionRequired => "Precondition Required",
            Self::TooManyRequests => "Too Many Requests",
            Self::RequestHeaderFieldsTooLarge => "Request Header Fields Too Large",
            Self::UnavailableForLegalReasons => "Unavailable For Legal Reasons",

            Self::InternalServerError => "Internal Server Error",
            Self::NotImplemented => "Not Implemented",
            Self::BadGateway => "Bad Gateway",
            Self::ServiceUnavailable => "Service Unavailable",
            Self::GatewayTimeout => "Gateway Timeout",
            Self::HttpVersionNotSupported => "HTTP Version Not Supported",
            Self::VariantAlsoNegotiates => "Variant Also Negotiates",
            Self::InsufficientStorage => "Insufficient Storage",
            Self::LoopDetected => "Loop Detected",
            Self::NotExtended => "Not Extended",
            Self::NetworkAuthenticationRequired => "Network Authentication Required",
        }
    }
}