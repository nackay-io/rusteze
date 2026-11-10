mod from_param;

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::IpAddr;
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

use crate::{HttpVersion, UrlCodecExt};
use crate::uri::origin::Origin;
use crate::utils::fs::UploadedFile;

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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Params(pub HashMap<String, String>);

impl Params {
    pub fn new() -> Self {
        Params::default()
    }
}

impl FromStr for Params {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut params = HashMap::new();

        for pair in s.split('&') {
            if pair.is_empty() { continue; }

            if let Some((key, val)) = pair.split_once('=') {

                let decoded_key = key.url_decode().unwrap_or_else(|| key.to_string());
                let decoded_val = val.url_decode().unwrap_or_else(|| val.to_string());

                params.insert(decoded_key, decoded_val);
            }
        }

        Ok(Params(params))
    }
}

impl Deref for Params {
    type Target = HashMap<String, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Params {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub trait FromParam: Sized {
    type Error;
    fn from_param(param: &str) -> Result<Self, Self::Error>;
}

// #[derive(Debug)]
// pub struct RequestLine<'a> {
//     pub method: Method,
//     pub origin: Origin<'a>,
//     pub http_version: HttpVersion,
// }

#[derive(Debug)]
pub struct Client {
    pub addr: IpAddr,
    pub port: u16,
}

#[derive(Debug)]
pub struct Headers(pub HashMap<String, String>);

// À rendre moins ambigu
#[derive(Debug)]
pub enum Body {
    Form(PostData),
    Json(String),
    File(Option<UploadedFile>),
    Empty,
}

#[derive(Debug)]
pub struct PostData {
    pub params: HashMap<String, String>,
    pub files: Option<Vec<UploadedFile>>,
}

#[derive(Debug)]
pub struct RequestBuffer{
    pub data: Vec<u8>
}

impl RequestBuffer {
    pub fn new() -> Self {
        Self { data: Vec::with_capacity(1024) }
    }

    pub fn push(&mut self, data: Vec<u8>) {
        self.data.extend(data);
    }
}

#[derive(Debug)]
pub struct Request<'a>{
    pub http_version: HttpVersion,
    pub client: Client,
    pub method: Method,
    pub origin: Origin<'a>,
    pub headers: Headers,
    pub body: Body,
}

#[derive(Debug)]
pub struct Request2{
    pub http_version: HttpVersion,
    pub client: Client,
    pub method: Method,
    pub origin: String,
    pub headers: Headers,
    pub body: Body,
}