use std::collections::HashMap;
use std::convert::Infallible;
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query(pub HashMap<String, String>);

impl Query {
    pub fn new() -> Self {
        Params::default()
    }
}

impl Params for Query {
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