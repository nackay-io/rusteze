use std::io::Read;
use std::str::FromStr;

use crate::{FrozenBuf, HttpReader, HttpVersion, Path, Segments, HttpRead};
use crate::parser::body::Body;
use crate::parser::error::HttpError;
use crate::parser::HttpTokens;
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
            type Err = &'static str;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $name => Ok(Method::$variant), )*
                    _ => Err("request method is wrong")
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
        headers.content_length()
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

    pub fn parse<R: Read>(reader: &'a mut HttpReader<R>, frozen_buf: &'a mut FrozenBuf, ) -> Result<Self, HttpError> {
        let (request_line, headers) = Self::parse_head(reader, frozen_buf)?;
        let body = Self::parse_body(reader, &request_line, &headers)?;

        Ok(Self::new(request_line, headers, body))
    }

    fn parse_head<R: Read>(sliding_buf: &mut HttpReader<R>, frozen_buf: &'a mut FrozenBuf) -> Result<(RequestLine<'a>, Headers<'a>), HttpError> {
        // todo voir pour traiter directement les u8
        let end = sliding_buf.fill_until(HttpTokens::HEADER_END)?;
        frozen_buf.reload(sliding_buf.buf_mut().take_bytes(end)?);
        sliding_buf.buf_mut().consume();
        let raw_headers = frozen_buf.as_str()?;
        let (rl_str, headers_str) = raw_headers
            .split_once("\r\n")
            .ok_or_else(|| HttpError::BadRequest("Missing CRLF after request line"))?;

        Ok((RequestLine::parse(rl_str)?, Headers::new(headers_str)))
    }

    fn parse_body<R: Read>(sliding_buf: &'a mut HttpReader<R>, request_line: &RequestLine<'a>, headers: &Headers<'a>) -> Result<Body<'a>, HttpError> {
        let Some(len) = Self::has_body(&request_line.method, headers) else {
            return Ok(Body::Empty);
        };

        let content_type = headers
            .content_type()
            .transpose()?
            .unwrap_or_default();

        Body::parse(sliding_buf, len, content_type)
    }
}