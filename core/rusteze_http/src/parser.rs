use std::io::{Read};
use std::net::TcpStream;

use crate::multipart::Multipart;
use crate::utils::reader::DynBuf;
use crate::{ContentType, HttpVersion};
use crate::request::{Request, Params, Body, PostData, Client, RequestLine, Headers, Method};

impl Request{
    pub fn parse(stream: &mut TcpStream) -> Result<Self, String> {
        let client = Client::from_stream(&stream)?;

        let mut reader = DynBuf::new(stream);

        let RequestLine { method, path, params, http_version } = RequestLine::parse(&mut reader)?;

        let headers = Headers::parse(&mut reader)?;

        let body = Body::parse(&mut reader, &method, &headers)?;

        Ok(Request{
            http_version,
            client,
            method,
            origin: path,
            params,
            headers,
            body,
        })
    }
}

impl RequestLine {
    fn parse<T: Read>(reader: &mut DynBuf<T>) -> Result<Self, String> {
        let bytes = reader.read_until(b"\r\n", None)?;
        let line = String::from_utf8(bytes.to_vec())
            .map_err(|e| e.to_string())?;
        let parts: Vec<&str> = line.split(' ').collect();

        if parts.len() != 3 {
            return Err("Error, the request line are wrong".to_string());
        }

        let method = parts[0].parse::<Method>()?;
        let (path, params) = Self::extract_query_params(parts[1]);
        let http_version = parts[2].parse::<HttpVersion>()?;

        Ok(RequestLine {
            method,
            path,
            params,
            http_version,
        })
    }

    fn extract_query_params(raw_path: &str) -> (String, Params) {
        if let Some((path, raw_params)) = raw_path.split_once("?") {
            let params = raw_params.parse::<Params>().unwrap_or_default();
            (path.to_string(), params)
        } else {
            (raw_path.to_string(), Params::new())
        }
    }
}

// impl Client {
//     pub fn from_stream(stream: &TcpStream) -> Result<Self, String> {
//         let socket_addr = stream.peer_addr()
//             .map_err(|e| e.to_string())?;
// 
//         let port = socket_addr.port();
//         let addr = socket_addr.ip();
// 
//         Ok(Client{
//             addr,
//             port
//         })
//     }
// }

// impl Headers {
//     fn parse<T: Read>(reader: &mut DynBuf<T>) -> Result<Self, String> {
//         let bytes = reader.read_until(b"\r\n\r\n", None)?;
//         let string = String::from_utf8(bytes.to_vec())
//             .map_err(|e| e.to_string())?;
//         let lines = string.split("\r\n").collect::<Vec<&str>>();
//         Ok(Self::from_str(lines.as_slice()))
//     }
// 
//     fn from_str(lines: &[&str]) -> Self {
//         let mut headers = Params::new();
//         for line in lines {
//             if let Some((key, value)) = line.split_once(": "){
//                 headers.insert(key.trim().to_lowercase(), value.trim().to_string());
//             }
//         }
// 
//         Headers(headers)
//     }
// 
//     pub fn get(&self, key: &str) -> Option<&String> {
//         self.0.get(key)
//     }
// 
//     fn get_content_length(&self) -> Option<usize> {
//         let content_length = match self.get("content-length") {
//             Some(length) => length.parse::<usize>().unwrap_or(0),
//             None => return None
//         };
// 
//         match content_length {
//             0 => None,
//             _ => Some(content_length)
//         }
//     }
// }

// impl Body {
//     fn parse<T: Read>(reader: &mut DynBuf<&mut T>,
//                       method: &Method,
//                       headers: &Headers,
//     ) -> Result<Body, String> {
// 
//         if !method.has_body() {
//             return Ok(Body::Empty);
//         }
// 
//         let content_length = match headers.get_content_length() {
//             Some(content_length) => content_length,
//             None => return Err("Missing Content-Length header".to_string())
//         };
// 
//         let content_type = ContentType::from_headers(headers);
//         reader.reset();
// 
//         match content_type {
//             ContentType::MultipartFormData(boundary) => {
//                 let data = Multipart::parse(reader, boundary.as_str(), content_length)
//                     .map_err(|e| format!("Error during the multipart parsing : {}", e))?;
//                 Ok(Body::Form(data))
//             }
//             _ => {
//                 let body_bytes = reader.read_exact(content_length)?;
//                 match content_type {
//                     ContentType::ApplicationXWwwFormUrlEncoded => {
//                         let raw_post = String::from_utf8(body_bytes.to_vec())
//                             .map_err(|e| format!("Error during the post reading {}", e))?;
// 
//                         // let params: Params = UrlEncoded(raw_post.as_str()).into_param();
//                         let params = raw_post.parse::<Params>().unwrap();
// 
//                         Ok(Body::Form(PostData{
//                             params,
//                             files: None,
//                         }))
//                     }
//                     ContentType::ApplicationJson => {
//                         let json_text = String::from_utf8(body_bytes.to_vec())
//                             .map_err(|e| e.to_string())?;
// 
//                         Ok(Body::Json(json_text))
//                     }
//                     _ => {
//                         Err(format!("{:?} are not supported with this method", content_type))
//                     }
//                 }
//             }
//         }
//     }
// }