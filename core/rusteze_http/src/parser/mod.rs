pub mod request_line;
pub mod body;
pub mod headers;
pub mod error;

pub struct HttpTokens;
impl HttpTokens {
    // Fins de ligne et séparation en-têtes / body
    pub const CRLF: &[u8] = b"\r\n";
    pub const HEADER_END: &[u8] = b"\r\n\r\n"; // Plus parlant que DOUBLE_CRLF

    // Spécifiques au format Multipart (RFC 2046)
    pub const BOUNDARY_PREFIX: &[u8] = b"--";
    pub const MULTIPART_MARKER_PREFIX: &[u8] = b"\r\n--"; // Au lieu de MARKER_PREFIX
}