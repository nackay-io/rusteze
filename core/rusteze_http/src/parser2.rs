use std::collections::HashMap;
use std::io::Read;
use std::net::TcpStream;

use crate::request::{Client, Method, RequestBuffer, Headers, Body, PostData};
use crate::{HttpVersion, Request, ContentType};
use crate::multipart::Multipart;
use crate::uri::origin::Origin;
use crate::utils::reader::DynBuf;

use std::convert::TryFrom;

pub struct RequestLine<'a> {
    pub method: Method,
    pub origin: Origin<'a>,
    pub http_version: HttpVersion,
}

impl<'a> RequestLine<'a> {
    pub fn parse(buffer: &'a RequestBuffer) -> Result<Self, String> {
        let raw_line = str::from_utf8(&buffer.data)
            .map_err(|e| e.to_string())?;

        let mut parts = raw_line.split(' ');

        let raw_method = parts.next().ok_or("Méthode manquante")?;
        let raw_origin = parts.next().ok_or("URI manquante")?;
        let raw_http_version = parts.next().ok_or("Version HTTP manquante")?;

        let origin = Origin::try_from(raw_origin).map_err(|_| "URI invalide")?;
        let method = raw_method.parse::<Method>()?;
        let http_version = raw_http_version.parse::<HttpVersion>()?;


        Ok(RequestLine {
            method,
            origin,
            http_version,
        })
    }
}

pub trait StreamParserExt: Sized {
    type Err;

    fn from_stream<T: Read>(reader: &mut DynBuf<T>) -> Result<Self, Self::Err>;
}

impl Headers {
    fn parse<T: Read>(reader: &mut DynBuf<T>) -> Result<Self, String> {
        let bytes = reader.read_until(b"\r\n\r\n", None)?;
        let string = String::from_utf8(bytes.to_vec())
            .map_err(|e| e.to_string())?;
        let lines = string.split("\r\n").collect::<Vec<&str>>();
        Ok(Self::from_str(lines.as_slice()))
    }

    fn from_str(lines: &[&str]) -> Self {
        let mut headers = HashMap::new();
        for line in lines {
            if let Some((key, value)) = line.split_once(": "){
                headers.insert(key.trim().to_lowercase(), value.trim().to_string());
            }
        }

        Headers(headers)
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.0.get(key)
    }

    fn get_content_length(&self) -> Option<usize> {
        let content_length = match self.get("content-length") {
            Some(length) => length.parse::<usize>().unwrap_or(0),
            None => return None
        };

        match content_length {
            0 => None,
            _ => Some(content_length)
        }
    }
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

impl Body {
    fn parse<T: Read>(reader: &mut DynBuf<&mut T>,
                      method: &Method,
                      headers: &Headers,
    ) -> Result<Body, String> {

        if !method.has_body() {
            return Ok(Body::Empty);
        }

        let content_length = match headers.get_content_length() {
            Some(content_length) => content_length,
            None => return Err("Missing Content-Length header".to_string())
        };

        let content_type = ContentType::from_headers(headers);
        reader.reset();

        match content_type {
            ContentType::MultipartFormData(boundary) => {
                let data = Multipart::parse(reader, boundary.as_str(), content_length)
                    .map_err(|e| format!("Error during the multipart parsing : {}", e))?;
                Ok(Body::Form(data))
            }
            _ => {
                let body_bytes = reader.read_exact(content_length)?;
                match content_type {
                    ContentType::ApplicationXWwwFormUrlEncoded => {
                        let raw_post = String::from_utf8(body_bytes.to_vec())
                            .map_err(|e| format!("Error during the post reading {}", e))?;

                        // let params: Params = UrlEncoded(raw_post.as_str()).into_param();
                        let params = HashMap::new();

                        Ok(Body::Form(PostData{
                            params,
                            files: None,
                        }))
                    }
                    ContentType::ApplicationJson => {
                        let json_text = String::from_utf8(body_bytes.to_vec())
                            .map_err(|e| e.to_string())?;

                        Ok(Body::Json(json_text))
                    }
                    _ => {
                        Err(format!("{:?} are not supported with this method", content_type))
                    }
                }
            }
        }
    }
}

impl<'a > Request<'a> {
    pub fn parse(stream: &mut TcpStream, buffer: &'a mut RequestBuffer) -> Result<Self, String> {
        let client = Client::from_stream(&stream)?;
        let mut reader = DynBuf::new(stream);
        let raw_line = reader.read_until(b"\r\n", None)?;
        buffer.push(raw_line);
        let line_ref: &'a RequestBuffer = &*buffer;
        let RequestLine { method, origin, http_version } = RequestLine::parse(line_ref)?;
        let headers = Headers::parse(&mut reader)?;
        let body = Body::parse(&mut reader, &method, &headers)?;
        Ok(Request{
            http_version,
            client,
            method,
            origin,
            headers,
            body
        })
    }
}

