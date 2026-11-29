use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;
use std::str::FromStr;

use crate::{ContentType, FrozenBuf, HttpBuffer, HttpVersion, Path, Segments, HttpReader};
use crate::parser::body::Body;
use crate::uri::origin::Origin;
use crate::utils::fs::UploadedFile;
use crate::parser::headers::Headers;
use crate::parser::request_line::RequestLine;

macro_rules! define_methods {
    ($($variant:ident, $name:expr, $body:expr),* $(,)?) => {
        #[derive(PartialEq, Eq, Hash, Debug)]
        pub enum Method { $( $variant, )* }

        impl Method {
            pub fn has_body(&self) -> bool {
                match self {
                    $( Method::$variant => $body, )*
                }
            }
        }

        impl FromStr for Method {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $name => Ok(Method::$variant), )*
                    _ => Err("Error, the request method is wrong".to_string())
                }
            }
        }
    };
}

impl Default for Method {
    fn default() -> Self {
        Method::Get
    }
}

define_methods! {
    Get, "GET", false,
    Post, "POST", true,
    Put, "PUT", true,
    Delete, "DELETE", true,
}

#[derive(Debug)]
pub struct Request<'a>{
    pub request_line: RequestLine<'a>,
    pub headers: Headers<'a>,
    pub body: Body<'a>,
}


impl<'a> Request<'a> {
    pub fn new(request_line: RequestLine<'a>, headers: Headers<'a>, body: Body<'a>) -> Self {
        Self {
            request_line,
            headers,
            body,
        }
    }

    pub fn has_body(method: &Method, headers: &Headers) -> Option<usize> {
        if !method.has_body() {
            return None;
        }
        headers.get_content_length()
    }

    pub fn get_method(&self) -> &Method {
        &self.request_line.method
    }

    pub fn get_path(&self) -> &Segments<'a, Path> {
        &self.request_line.origin.path
    }

    pub fn should_keep_alive(&self) -> bool {
        let connection_header = self.headers.get("connection");

        match self.request_line.http_version {
            HttpVersion::Http1_1 => {
                match connection_header {
                    Some(val) => !val
                        .split(',')
                        .any(|token| token.trim().eq_ignore_ascii_case("close")),
                    None => true,
                }
            }
            HttpVersion::Http1_0 => {
                match connection_header {
                    Some(val) => val
                        .split(',')
                        .any(|token| token.trim().eq_ignore_ascii_case("keep-alive")),
                    None => false,
                }
            }
            _ => false,
        }
    }
    /*
    pub fn parse<R: Read>(sliding_buf: &'a mut HttpBuffer<R>, frozen_buf: &'a mut FrozenBuf, ) -> Result<Self, String> {
        let (request_line, headers) = Self::parse_head(sliding_buf, frozen_buf)?;
        let body = Self::parse_body(sliding_buf, &request_line, &headers)?;

        Ok(Self::new(request_line, headers, body))
    }

    fn parse_head<R: Read>(sliding_buf: &mut HttpBuffer<R>, frozen_buf: &'a mut FrozenBuf) -> Result<(RequestLine<'a>, Headers<'a>), String> {
        let end = sliding_buf.fill_until(b"\r\n\r\n")?;
        frozen_buf.reload(sliding_buf.as_bytes(end)?);
        sliding_buf.consume();
        let raw_headers = frozen_buf.as_str()?;
        let (rl_str, headers_str) = raw_headers
            .split_once("\r\n")
            .ok_or_else(|| "Missing CRLF after request line".to_string())?;

        Ok((RequestLine::parse(rl_str)?, Headers::parse(headers_str)))
    }

    fn parse_body<R: Read>(sliding_buf: &'a mut HttpBuffer<R>, request_line: &RequestLine<'a>, headers: &Headers<'a>) -> Result<Body<'a>, String> {
        let Some(len) = Self::has_body(&request_line.method, headers) else {
            return Ok(Body::Empty);
        };

        let content_type = headers.get_content_type().unwrap_or_default();
        Body::parse(sliding_buf, len, content_type)
    }
    */
}