pub mod request_line;
pub mod headers;
pub mod body;

pub struct HttpTokens;

impl HttpTokens {
    pub const CRLF: &'static [u8] = b"\r\n";
    pub const CRLF_STR: &'static str = "\r\n";
    pub const DOUBLE_CRLF: &'static [u8] = b"\r\n\r\n";
    pub const BOUNDARY_PREFIX: &'static [u8] = b"--";
    pub const HEADER_SEPARATOR: &'static [u8] = b": ";
}