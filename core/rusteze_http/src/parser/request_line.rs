use std::io::Read;
use crate::{HttpBuffer, HttpVersion, Method};
use crate::uri::origin::Origin;

#[derive(Debug)]
pub struct RequestLine<'a> {
    pub method: Method,
    pub origin: Origin<'a>,
    pub http_version: HttpVersion,
}

impl<'a> RequestLine<'a> {
    pub fn parse(raw_line: &'a str) -> Result<Self, String> {
        let mut parts = raw_line.split(' ');

        let raw_method = parts.next()
            .ok_or("Méthode manquante")?;
        let raw_origin = parts.next()
            .ok_or("URI manquante")?;
        let raw_http_version = parts.next()
            .ok_or("Version HTTP manquante")?;

        let method = raw_method
            .parse::<Method>()
            .map_err(|_| "Méthode HTTP invalide".to_string())?;

        let origin = Origin::try_from(raw_origin)
            .map_err(|_| "URI invalide".to_string())?;

        let http_version = raw_http_version
            .parse::<HttpVersion>()
            .map_err(|_| "Version HTTP invalide".to_string())?;


        Ok(RequestLine{
            method,
            origin,
            http_version,
        })
    }
}
