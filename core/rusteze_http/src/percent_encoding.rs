pub trait UrlCodecExt {
    fn url_encode(&self) -> String;
    fn url_decode(&self) -> Option<String>;
}

impl UrlCodecExt for str {
    fn url_encode(&self) -> String {
        let mut encoded = String::new();

        for byte in self.as_bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' => {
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

    fn url_decode(&self) -> Option<String> {
        let mut bytes = Vec::new();
        let mut chars = self.bytes();

        while let Some(byte) = chars.next() {
            match byte {
                b'+' => bytes.push(b' '),
                b'%' => {
                    let h1 = chars.next()?;
                    let h2 = chars.next()?;

                    let d1 = (h1 as char).to_digit(16)?;
                    let d2 = (h2 as char).to_digit(16)?;

                    let decoded_byte = ((d1 << 4) | d2) as u8;
                    bytes.push(decoded_byte);
                }
                _ => bytes.push(byte),
            }
        }

        String::from_utf8(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_encode_simple() {
        let text = "Hello World";
        assert_eq!(text.url_encode(), "Hello+World");
    }

    #[test]
    fn test_url_encode_special_characters() {
        // Test avec des caractères réservés, de la ponctuation et de l'UTF-8
        let text = "https://example.com/search?q=Rust & C++";
        assert_eq!(
            text.url_encode(),
            "https%3A%2F%2Fexample%2Ecom%2Fsearch%3Fq%3DRust+%26+C%2B%2B"
        );
    }

    #[test]
    fn test_url_encode_utf8() {
        // Le caractère 'é' prend 2 octets en UTF-8 (0xC3 0xA9) -> %C3%A9
        let text = "Café";
        assert_eq!(text.url_encode(), "Caf%C3%A9");
    }

    #[test]
    fn test_url_decode_simple() {
        let encoded = "Hello+World";
        assert_eq!(encoded.url_decode(), Some("Hello World".to_string()));
    }

    #[test]
    fn test_url_decode_complex() {
        let encoded = "Caf%C3%A9+Rust+%26+C%2B%2B";
        assert_eq!(encoded.url_decode(), Some("Café Rust & C++".to_string()));
    }

    #[test]
    fn test_url_decode_invalid_hex() {
        // %ZZ n'est pas un hexadécimal valide -> doit retourner None
        let invalid = "Hello%ZZWorld";
        assert_eq!(invalid.url_decode(), None);
    }

    #[test]
    fn test_url_decode_incomplete_percent() {
        // Séquence '%' incomplète à la fin de la chaîne -> doit retourner None
        let incomplete = "Hello%";
        assert_eq!(incomplete.url_decode(), None);
    }

    #[test]
    fn test_roundtrip() {
        // Test aller-retour : encoder puis décoder doit redonner la chaîne d'origine
        let original = "Rust est un langage génial! 100% sûr.";
        let encoded = original.url_encode();
        let decoded = encoded.url_decode();

        assert_eq!(decoded, Some(original.to_string()));
    }

    #[test]
    fn test_kirkou_baka() {
        let input = "kirkou+baka%21";
        assert_eq!(input.url_decode(), Some("kirkou baka!".to_string()));
    }
}