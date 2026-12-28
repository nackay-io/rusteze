use std::convert::Infallible;
use std::path::Path;
use std::str::FromStr;
use crate::{UriCodecExt, UriDecodeError};

pub trait FromParam<'a>: Sized {
    type Error;
    fn from_param(param: &'a str) -> Result<Self, Self::Error>;
}

/*
impl<T: FromStr> FromParam for T {
    type Error = String;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        let decoded = param.decode_uri().map_err(|e| format!("Conversion from string failed : {}", e.to_string()))?;
        decoded.parse::<T>().map_err(|_| "Parsing failed".to_string())
    }
}*/

impl FromParam<'_> for usize {
    type Error = core::num::ParseIntError;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        param.parse::<usize>()
    }
}

impl<'a> FromParam<'a> for &'a str {
    type Error = Infallible;

    fn from_param(param: &'a str) -> Result<Self, Self::Error> {
        Ok(param)
    }
}

impl FromParam<'_> for String {
    type Error = UriDecodeError;

    fn from_param(param: &str) -> Result<Self, Self::Error> {
        param.decode_uri()
    }
}

impl<'a> FromParam<'a> for &'a Path {
    type Error = Infallible;

    fn from_param(param: &'a str) -> Result<Self, Self::Error> {
        Ok(Path::new(param))
    }
}