use std::convert::Infallible;
use std::str::FromStr;
use crate::resp::IntoResponse;
use crate::{UriCodecExt, UriDecodeError};

pub trait FromParam: Sized {
    type Error;
    fn from_param(param: &str) -> Result<Self, Self::Error>;
}

/*
impl<T: FromStr> FromParam for T {
    type Error = String;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        let decoded = param.decode_uri().map_err(|e| format!("Conversion from string failed : {}", e.to_string()))?;
        decoded.parse::<T>().map_err(|_| "Parsing failed".to_string())
    }
}*/

impl FromParam for usize {
    type Error = core::num::ParseIntError;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        param.parse::<usize>()
    }
}

impl FromParam for String {
    type Error = UriDecodeError;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        param.decode_uri()
    }
}