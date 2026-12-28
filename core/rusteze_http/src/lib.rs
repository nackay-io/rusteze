extern crate core;

mod request;
mod response;
mod utils;
mod uri;
mod parser;
mod method;

use std::ffi::OsStr;
use std::str::FromStr;

pub use utils::buffer::{HttpReader, FrozenBuf, HttpRead};
pub use request::{Request, RequestParts};
pub use parser::request_line::RequestLine;
pub use parser::headers::{Headers, HeaderName};
pub use parser::body::{RequestBody, BodyReader};
pub use parser::error::HttpError;
pub use uri::fmt::part::{Path, Segments};
pub use uri::fmt::from_param::FromParam;
pub use response::{Response, IntoResponse};
pub use uri::fmt::percent_encoding::{UriCodecExt, UriDecodeError};
pub use utils::reader::DynBuf;
pub use method::Method;
pub use uri::params::{PathParams, QueryParams, UriParams};
use crate::parser::body::{Boundary};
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

    pub fn should_keep_alive<'a>(&self, connection_headers: impl IntoIterator<Item = &'a str>, ) -> bool {
        let mut has_keep_alive = false;

        for value in connection_headers {
            for token in value.split(',').map(str::trim) {
                if token.eq_ignore_ascii_case("close") {
                    return false;
                }
                if token.eq_ignore_ascii_case("keep-alive") {
                    has_keep_alive = true;
                }
            }
        }

        if has_keep_alive {
            return true;
        }

        match self {
            HttpVersion::Http1_1 => true,
            HttpVersion::Http1_0 => false,
            _ => false,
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

    pub fn from_extension(ext: Option<&OsStr>) -> Self {
        let Some(ext) = ext.and_then(|s| s.to_str()) else {
            return Self::ApplicationOctetStream;
        };

        if ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm") {
            Self::TextHtml
        } else if ext.eq_ignore_ascii_case("css") {
            Self::TextCss
        } else if ext.eq_ignore_ascii_case("js") {
            Self::ApplicationJavascript
        } else if ext.eq_ignore_ascii_case("json") {
            Self::ApplicationJson
        } else if ext.eq_ignore_ascii_case("png") {
            Self::ImagePng
        } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
            Self::ImageJpeg
        } else if ext.eq_ignore_ascii_case("gif") {
            Self::ImageGif
        } else if ext.eq_ignore_ascii_case("svg") {
            Self::ImageSvg
        } else if ext.eq_ignore_ascii_case("txt") {
            Self::TextPlain
        } else {
            Self::ApplicationOctetStream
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

#[repr(u16)]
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

    pub const fn from_u16(code: u16) -> Option<Self> {
        match code {
            100 => Some(Self::Continue),
            101 => Some(Self::SwitchingProtocols),
            102 => Some(Self::Processing),
            103 => Some(Self::EarlyHints),

            200 => Some(Self::Ok),
            201 => Some(Self::Created),
            202 => Some(Self::Accepted),
            203 => Some(Self::NonAuthoritativeInformation),
            204 => Some(Self::NoContent),
            205 => Some(Self::ResetContent),
            206 => Some(Self::PartialContent),
            207 => Some(Self::MultiStatus),
            208 => Some(Self::AlreadyReported),
            226 => Some(Self::IMUsed),

            300 => Some(Self::MultipleChoices),
            301 => Some(Self::MovedPermanently),
            302 => Some(Self::Found),
            303 => Some(Self::SeeOther),
            304 => Some(Self::NotModified),
            305 => Some(Self::UseProxy),
            307 => Some(Self::TemporaryRedirect),
            308 => Some(Self::PermanentRedirect),

            400 => Some(Self::BadRequest),
            401 => Some(Self::Unauthorized),
            402 => Some(Self::PaymentRequired),
            403 => Some(Self::Forbidden),
            404 => Some(Self::NotFound),
            405 => Some(Self::MethodNotAllowed),
            406 => Some(Self::NotAcceptable),
            407 => Some(Self::ProxyAuthenticationRequired),
            408 => Some(Self::RequestTimeout),
            409 => Some(Self::Conflict),
            410 => Some(Self::Gone),
            411 => Some(Self::LengthRequired),
            412 => Some(Self::PreconditionFailed),
            413 => Some(Self::PayloadTooLarge),
            414 => Some(Self::UriTooLong),
            415 => Some(Self::UnsupportedMediaType),
            416 => Some(Self::RangeNotSatisfiable),
            417 => Some(Self::ExpectationFailed),
            418 => Some(Self::ImATeapot),
            421 => Some(Self::MisdirectedRequest),
            422 => Some(Self::UnprocessableEntity),
            423 => Some(Self::Locked),
            424 => Some(Self::FailedDependency),
            425 => Some(Self::TooEarly),
            426 => Some(Self::UpgradeRequired),
            428 => Some(Self::PreconditionRequired),
            429 => Some(Self::TooManyRequests),
            431 => Some(Self::RequestHeaderFieldsTooLarge),
            451 => Some(Self::UnavailableForLegalReasons),

            500 => Some(Self::InternalServerError),
            501 => Some(Self::NotImplemented),
            502 => Some(Self::BadGateway),
            503 => Some(Self::ServiceUnavailable),
            504 => Some(Self::GatewayTimeout),
            505 => Some(Self::HttpVersionNotSupported),
            506 => Some(Self::VariantAlsoNegotiates),
            507 => Some(Self::InsufficientStorage),
            508 => Some(Self::LoopDetected),
            510 => Some(Self::NotExtended),
            511 => Some(Self::NetworkAuthenticationRequired),

            _ => None,
        }
    }
    
    pub fn as_u16(self) -> u16 {
        self as u16
    }

    pub fn allows_keep_alive(self) -> bool {
        !matches!(
            self,
            StatusCode::BadRequest
                | StatusCode::RequestTimeout
                | StatusCode::PayloadTooLarge
                | StatusCode::UriTooLong
                | StatusCode::RequestHeaderFieldsTooLarge
                | StatusCode::HttpVersionNotSupported
        )
    }
}