use std::borrow::Cow;

pub trait UriCodecExt {
    fn encode_uri_component(&self) -> String;
    fn encode_uri(&self) -> String;
    fn decode_uri(&self) -> Result<String, UriDecodeError>;
    fn is_encoded(&self) -> bool;
    fn process_encoded(&self) -> Result<Cow<'_, str>, UriDecodeError>;
}

impl UriCodecExt for str {
    fn encode_uri_component(&self) -> String {
        let mut encoded = String::new();

        for byte in self.as_bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    encoded.push(*byte as char);
                }
                b' ' => encoded.push('+'),
                _ => {
                    encoded.push_str(&format!("%{:02X}", byte));
                }
            }
        }

        encoded
    }

    fn encode_uri(&self) -> String {
        let mut encoded = String::new();

        for byte in self.as_bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9'
                | b'-' | b'_' | b'.' | b'~'
                | b'/' | b':' | b'?' | b'=' | b'&' | b'+' => {
                    encoded.push(*byte as char);
                }
                b' ' => encoded.push_str("+"),
                _ => {
                    encoded.push_str(&format!("%{:02X}", byte));
                }
            }
        }

        encoded
    }

    fn decode_uri(&self) -> Result<String, UriDecodeError> {
        let mut bytes = Vec::new();
        let mut chars = self.bytes();

        while let Some(byte) = chars.next() {
            match byte {
                b'+' => bytes.push(b' '),
                b'%' => {
                    let h1 = chars.next().ok_or(UriDecodeError::IncompletePercent)?;
                    let h2 = chars.next().ok_or(UriDecodeError::IncompletePercent)?;

                    let d1 = (h1 as char).to_digit(16).ok_or(UriDecodeError::InvalidHex(h1 as char))?;
                    let d2 = (h2 as char).to_digit(16).ok_or(UriDecodeError::InvalidHex(h2 as char))?;

                    let decoded_byte = ((d1 << 4) | d2) as u8;
                    bytes.push(decoded_byte);
                }
                _ => bytes.push(byte),
            }
        }

        String::from_utf8(bytes).map_err(UriDecodeError::InvalidUtf8)
    }

    fn is_encoded(&self) -> bool {
        self.bytes().any(|b| b == b'%' || b == b'+')
    }

    fn process_encoded(&self) -> Result<Cow<'_, str>, UriDecodeError> {
        if self.is_encoded() {
            Ok(Cow::Owned(self.decode_uri()?))
        } else {
            Ok(Cow::Borrowed(self))
        }
    }
}

use std::fmt;

#[derive(Debug, PartialEq)]
pub enum UriDecodeError {
    IncompletePercent,
    InvalidHex(char),
    InvalidUtf8(std::string::FromUtf8Error),
}

impl std::error::Error for UriDecodeError {}

impl fmt::Display for UriDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UriDecodeError::IncompletePercent => write!(f, "Incomplete percent-encoding sequence"),
            UriDecodeError::InvalidHex(c) => write!(f, "Invalid hex digit: '{}'", c),
            UriDecodeError::InvalidUtf8(e) => write!(f, "Invalid UTF-8 sequence: {}", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_encode_simple() {
        let text = "Hello World";
        assert_eq!(text.encode_uri_component(), "Hello+World");
    }

    #[test]
    fn test_url_encode_special_characters() {
        let text = "https://example.com/search?q=Rust & C++";
        assert_eq!(
            text.encode_uri_component(),
            "https%3A%2F%2Fexample%2Ecom%2Fsearch%3Fq%3DRust+%26+C%2B%2B"
        );
    }

    #[test]
    fn test_url_encode_utf8() {
        let text = "Café";
        assert_eq!(text.encode_uri_component(), "Caf%C3%A9");
    }

    #[test]
    fn test_url_decode_simple() {
        let encoded = "Hello+World";
        assert_eq!(encoded.decode_uri(), Ok("Hello World".to_string()));
    }

    #[test]
    fn test_url_decode_complex() {
        let encoded = "Caf%C3%A9+Rust+%26+C%2B%2B";
        assert_eq!(encoded.decode_uri(), Ok("Café Rust & C++".to_string()));
    }

    #[test]
    fn test_url_decode_invalid_hex() {
        let invalid = "Hello%ZZWorld";
        assert_eq!(invalid.decode_uri(), Err(UriDecodeError::InvalidHex(invalid.chars().next().unwrap())));
    }

    #[test]
    fn test_url_decode_incomplete_percent() {
        let incomplete = "Hello%";
        assert_eq!(incomplete.decode_uri(), Err(UriDecodeError::IncompletePercent));
    }

    #[test]
    fn test_roundtrip() {
        let original = "Rust est un langage génial! 100% sûr.";
        let encoded = original.encode_uri_component();
        let decoded = encoded.decode_uri();

        assert_eq!(decoded, Ok(original.to_string()));
    }

    #[test]
    fn test_kirkou_baka() {
        let input = "kirkou+baka%21";
        assert_eq!(input.decode_uri(), Ok("kirkou baka!".to_string()));
    }
}