use std::str::FromStr;
use crate::UrlCodecExt;

pub trait FromParam: Sized {
    type Error;
    fn from_param(param: &str) -> Result<Self, Self::Error>;
}

impl<T: FromStr> crate::FromParam for T {
    type Error = String;
    
    fn from_param(param: &str) -> Result<Self, Self::Error> {
        let decoded = param.url_decode().ok_or("Invalid URL encoding")?;
        decoded.parse::<T>().map_err(|_| "Parsing failed".to_string())
    }
}