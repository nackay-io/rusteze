use std::collections::HashMap;
use std::net::IpAddr;
use std::str::FromStr;

use crate::HttpVersion;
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