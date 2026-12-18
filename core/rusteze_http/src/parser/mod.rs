pub mod request_line;
pub mod headers;
pub mod body;

pub struct HttpTokens;

impl HttpTokens {
    pub const CRLF: &[u8] = b"\r\n";
    pub const CRLF_STR: &str = "\r\n";
    pub const DOUBLE_CRLF: &[u8] = b"\r\n\r\n";
    pub const BOUNDARY_PREFIX: &[u8] = b"--";
    const MARKER_PREFIX: &[u8; 4] = b"\r\n--";
    pub const BOUNDARY_PARAM: &[u8] = b"boundary=";
    pub const HEADER_SEPARATOR: &[u8] = b": ";
    pub const PARAM_SEP: u8 = b';';

    pub const DOUBLE_QUOTE: u8 = b'"';
}