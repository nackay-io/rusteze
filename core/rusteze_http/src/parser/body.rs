use std::io::{Read, Write};
use std::ops::Range;

use crate::{ContentType, HttpBuffer};
use crate::ContentType::MultipartFormData;
use crate::utils::buffer::HttpReader;
use crate::parser::HttpTokens;

pub trait BodyReader {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, String>;
    fn write_to(&mut self, output: &mut dyn Write) -> Result<usize, String> {
        let mut total_written = 0;
        while let Some(chunk) = self.next_chunk()? {
            output
                .write_all(chunk)
                .map_err(|_| "Failed to write chunk to output".to_string())?;
            total_written += chunk.len();
        }
        Ok(total_written)
    }
}

#[derive(Debug)]
pub enum Body<'a> {
    Multipart(Multipart<'a>),
    Bytes(BodyBytes<'a>),
    Stream(BodyStream<'a>),
    Empty,
}

impl<'a> Body<'a> {
    pub fn parse<R: Read>(buffer: &'a mut HttpBuffer<R>, length: usize, content: ContentType) -> Result<Self, String> {
        if length == 0 {
            return Ok(Body::Empty)
        }
        let body_start = buffer.stream_cursor();
        let body_end = body_start + length;
        match content {
            MultipartFormData(boundary) => {
                // TODO controller le boundary
                Ok(Body::Multipart(Multipart::new(buffer, boundary, body_end)))
            }
            _ => {
                let end = match buffer.fill_exact(length) {
                    Ok(end) => end,
                    Err(e) if e == "Request too large" => {
                        return Ok(Body::Stream(BodyStream::new(buffer, body_end)));
                    }
                    Err(e) => return Err(e),
                };
                Ok(Body::Bytes(BodyBytes::new(buffer.as_bytes(end)?)))
            }
        }
    }

    pub fn as_reader(&mut self) -> Option<&mut dyn BodyReader> {
        match self {
            Body::Bytes(b) => Some(b),
            Body::Stream(s) => Some(s),
            _ => None,
        }
    }

    pub fn drain(&mut self) -> Result<(), String> {
        match self {
            Self::Multipart(m) => m.drain(),
            Self::Stream(s) => s.drain(),
            _ => Ok(()),
        }
    }
}

#[derive(Debug)]
pub struct BodyBytes<'a> {
    data: &'a [u8],
    cursor: usize,
}

impl<'a> BodyBytes<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, cursor: 0 }
    }
}

impl<'a> BodyReader for BodyBytes<'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, String> {
        if self.cursor >= self.data.len() {
            return Ok(None);
        }
        let chunk = &self.data[self.cursor..];
        self.cursor = self.data.len();
        Ok(Some(chunk))
    }
}


// revoir le nommage
#[derive(Debug)]
pub struct BodyStream<'a> {
    buffer: &'a mut dyn HttpReader,
    end: usize
}

impl<'a> BodyStream<'a> {
    pub fn new<R: Read>(buffer: &'a mut HttpBuffer<R>, end: usize) -> Self {
        Self { buffer, end }
    }

    pub fn remaining(&self) -> usize {
        self.end.saturating_sub(self.buffer.stream_cursor())
    }

    pub fn drain(&mut self) -> Result<(), String> {
        self.buffer.skip_quickly(self.remaining())
    }
}

impl<'a> BodyReader for BodyStream<'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, String> {
        let rem = self.remaining();
        if rem == 0 {
            return Ok(None);
        }
        self.buffer.next_chunk(rem)?;
        // As an additional safety measure, never return more than 'rem'
        let chunk_len = std::cmp::min(self.buffer.available(), rem);
        let end = self.buffer.bytes_processed() + chunk_len;
        Ok(Some(self.buffer.as_bytes(end)?))
    }
}

#[derive(Debug)]
pub struct Multipart<'a> {
    buffer: &'a mut dyn HttpReader,
    b_start: Vec<u8>,
    b_marker: Vec<u8>,
    state: MultipartReadState,
    end: usize
}

#[derive(Debug)]
enum MultipartReadState {
    Start,
    Core,
    Finished,
}

impl<'a> Multipart<'a> {
    pub fn new<R: Read>(buffer: &'a mut HttpBuffer<R>, boundary: Vec<u8>, body_end: usize) -> Self {
        Self {
            buffer,
            b_start: [HttpTokens::BOUNDARY_PREFIX, boundary.as_slice(), HttpTokens::CRLF].concat(),
            b_marker: [HttpTokens::CRLF, HttpTokens::BOUNDARY_PREFIX, boundary.as_slice()].concat(),
            state: MultipartReadState::Start,
            end: body_end
        }
    }

    pub fn next_field<'f>(&'f mut self) -> Result<Option<MultipartField<'f, 'a>>, String> {
        match self.state {
            MultipartReadState::Finished => {
                return Ok(None);
            }
            MultipartReadState::Start => {
                self.buffer.consume();
                let end = self.buffer.fill_until(&self.b_start)?;
                self.buffer.go_forward(end - self.buffer.bytes_processed());
                self.state = MultipartReadState::Core;
            }
            MultipartReadState::Core => {
                let marker_end = self.buffer.fill_exact(self.b_marker.len())?;
                self.buffer.go_forward(marker_end - self.buffer.bytes_processed());

                let suffix_end = self.buffer.fill_exact(2)?;
                let suffix = self.buffer.as_bytes(suffix_end)?;

                if suffix == b"--" {
                    self.state = MultipartReadState::Finished;
                    self.buffer.consume();
                    return Ok(None);
                } else if suffix != b"\r\n" {
                    return Err("Malformed multipart boundary suffix".to_string());
                }
            }
        }
        self.buffer.consume();

        // 3. Lecture des en-têtes du champ jusqu'à "\r\n\r\n"
        let headers_end = self.buffer.fill_until(HttpTokens::DOUBLE_CRLF)?;

        let raw_headers = std::str::from_utf8(self.buffer.slice(0..headers_end))
            .map_err(|_| "Multipart headers are not valid UTF-8".to_string())?;

        // 4. Extraction des plages d'index (start, end) en zéro-copie
        let name_range = extract_attribute_range(raw_headers, "name")
            .ok_or_else(|| "Missing 'name' attribute in Content-Disposition".to_string())?;
        let filename_range = extract_attribute_range(raw_headers, "filename");

        // On positionne le curseur juste après "\r\n\r\n" (début du corps du champ)
        self.buffer.go_forward(headers_end - self.buffer.bytes_processed());

        Ok(Some(MultipartField {
            multi: self,
            name_range,
            filename_range,
            headers_end,
            consumed: false,
        }))
    }

    pub fn drain(&mut self) -> Result<(), String> {
        self.buffer.skip_quickly(self.remaining())
    }
    pub fn remaining(&self) -> usize {
        self.end.saturating_sub(self.buffer.stream_cursor())
    }
}


// à mettre dans field
fn extract_attribute_range(header: &str, key: &str) -> Option<Range<usize>> {
    let mut search_offset = 0;

    while let Some(rel_idx) = header[search_offset..].find(key) {
        let key_start = search_offset + rel_idx;
        let after_key = key_start + key.len();

        // Vérifie que la clé est bien précédée du début, d'un espace ou d'un ';'
        // et suivie immédiatement de '='
        let valid_prefix = key_start == 0
            || matches!(
                header.as_bytes()[key_start - 1],
                b' ' | b';' | b'\t' | b'\r' | b'\n'
            );

        if valid_prefix && header[after_key..].starts_with('=') {
            let val_start_raw = after_key + 1;
            let remainder = &header[val_start_raw..];

            if remainder.starts_with('"') {
                let inner_start = val_start_raw + 1;
                let end_rel = header[inner_start..].find('"')?;
                return Some(inner_start..(inner_start + end_rel));
            } else {
                let end_rel = remainder
                    .find(|c: char| c == ';' || c.is_whitespace())
                    .unwrap_or(remainder.len());
                return Some(val_start_raw..(val_start_raw + end_rel));
            }
        }

        search_offset = after_key;
    }

    None
}

pub enum FieldBodyReadState {
    Complete(Range<usize>),
    Partial(Range<usize>),
}

pub struct MultipartField<'f, 'a> {
    multi: &'f mut Multipart<'a>,
    name_range: Range<usize>,
    filename_range: Option<Range<usize>>,
    headers_end: usize,
    consumed: bool,
}

impl<'f, 'a> MultipartField<'f, 'a> {
    pub fn name(&self) -> &str {
        std::str::from_utf8(self.multi.buffer.slice(self.name_range.clone())).unwrap()
    }

    pub fn filename(&self) -> Option<&str> {
        match self.filename_range.clone() {
            Some(range) => Some(std::str::from_utf8(self.multi.buffer.slice(range)).unwrap()),
            None => None
        }
    }

    pub fn text(&mut self) -> Result<String, String> {
        let mut bytes = Vec::new();
        self.write_to(&mut bytes)?;
        String::from_utf8(bytes).map_err(|_| "Field content is not valid UTF-8".to_string())
    }
}

impl<'f, 'a> BodyReader for MultipartField<'f, 'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, String> {
        if self.consumed {
            return Ok(None);
        }
        match self.multi.buffer.next_chunk_until(&self.multi.b_marker, self.headers_end)?
        {
            FieldBodyReadState::Complete(range) => {
                self.consumed = true;
                if range.is_empty() {
                    return Ok(None);
                }
                Ok(Some(self.multi.buffer.as_bytes(range.end)?))
            }
            FieldBodyReadState::Partial(range) => {
                Ok(Some(self.multi.buffer.as_bytes(range.end)?))
            }
        }
    }
}

impl<'f, 'a> Drop for MultipartField<'f, 'a> {
    fn drop(&mut self) {
        if !self.consumed {
            while let Ok(Some(_)) = self.next_chunk() {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Read};

    /// Lecteur de test qui simule un réseau lent en ne livrant que `chunk_size` octets par appel à `read()`.
    /// Permet de tester le découpage des boundaries à cheval sur plusieurs `feed()`.
    #[derive(Debug)]
    struct SlowReader {
        data: Vec<u8>,
        pos: usize,
        chunk_size: usize,
    }

    impl SlowReader {
        fn new(data: &[u8], chunk_size: usize) -> Self {
            Self {
                data: data.to_vec(),
                pos: 0,
                chunk_size,
            }
        }
    }

    impl Read for SlowReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let to_copy = (self.data.len() - self.pos)
                .min(self.chunk_size)
                .min(buf.len());
            buf[..to_copy].copy_from_slice(&self.data[self.pos..self.pos + to_copy]);
            self.pos += to_copy;
            Ok(to_copy)
        }
    }

    #[test]
    fn test_multipart_zero_copy_complete() {
        let raw_payload = concat!(
        "blablabla\r\n--MYBOUNDARY\r\n",
        "Content-Disposition: form-data; name=\"username\"\r\n\r\n",
        "jean_dupont\r\n",
        // Test 2 : Champ ignoré volontairement (doit être vidé automatiquement par Drop)
        "--MYBOUNDARY\r\n",
        "Content-Disposition: form-data; name=\"champ_ignore\"\r\n\r\n",
        "donnees_qui_doivent_etre_jetees_par_drop\r\n",
        // Test 3 : Champ vide
        "--MYBOUNDARY\r\n",
        "Content-Disposition: form-data; name=champ_sans_guillemets\r\n\r\n",
        "\r\n",
        // Test 4 : Fichier binaire avec `filename` placé AVANT `name`
        "--MYBOUNDARY\r\n",
        "Content-Disposition: form-data; filename=\"rapport.bin\"; name=\"fichier\"\r\n",
        "Content-Type: application/octet-stream\r\n\r\n",
        "CONTENU_FICHIER_LIGNE_1\r\nCONTENU_FICHIER_LIGNE_2\r\n",
        "--MYBOUNDARY--\r\nblablablabla"
        );

        // On simule un réseau qui envoie seulement 3 octets par paquet TCP !
        let reader = SlowReader::new(raw_payload.as_bytes(), 3);
        let mut buffer = HttpBuffer::new(reader);
        let body_start = buffer.stream_cursor();
        let body_end = body_start + raw_payload.len();
        let mut multipart = Multipart::new(&mut buffer, "MYBOUNDARY".as_bytes().to_vec(), body_end);

        // 1. Vérification du premier champ texte
        {
            let mut f1 = multipart.next_field().unwrap().expect("Champ 1 attendu");
            assert_eq!(f1.name(), "username");
            assert_eq!(f1.filename(), None);
            assert_eq!(f1.text().unwrap(), "jean_dupont");
        }

        // 2. Vérification du Drop : on lit le nom du champ 2, puis on l'abandonne SANS lire son corps
        {
            let f2 = multipart.next_field().unwrap().expect("Champ 2 attendu");
            assert_eq!(f2.name(), "champ_ignore");
            // `f2` est détruit ici -> Drop doit consommer jusqu'au prochain boundary
        }

        // 3. Vérification du champ vide et des attributs sans guillemets
        {
            let mut f3 = multipart.next_field().unwrap().expect("Champ 3 attendu");
            assert_eq!(f3.name(), "champ_sans_guillemets");
            assert_eq!(f3.text().unwrap(), "");
        }

        // 4. Vérification du fichier avec streaming chunk par chunk via `write_to`
        {
            let mut f4 = multipart.next_field().unwrap().expect("Champ 4 attendu");
            assert_eq!(f4.name(), "fichier");
            assert_eq!(f4.filename(), Some("rapport.bin"));

            let mut downloaded = Vec::new();
            let written = f4.write_to(&mut downloaded).unwrap();
            let expected = b"CONTENU_FICHIER_LIGNE_1\r\nCONTENU_FICHIER_LIGNE_2";

            assert_eq!(written, expected.len());
            assert_eq!(downloaded, expected);
        }
        // 5. Fin du flux multipart
        assert!(multipart.next_field().unwrap().is_none());
        // Un appel supplémentaire doit continuer à renvoyer Ok(None) proprement
        assert!(multipart.next_field().unwrap().is_none());
        println!("{:?}", multipart);
        assert_eq!(multipart.buffer.skip_quickly(15), Err("Stream ended unexpectedly before reading total bytes".to_string()));
        assert_eq!(multipart.drain(), Ok(()));
        // Vérifie qu'il ne reste plus rien dans le reader (épilogue inclus)
        let mut leftover = Vec::new();
        buffer.reader.read_to_end(&mut leftover).unwrap();
        assert_eq!(leftover, b"", "Il reste des octets non lus : {:?}", String::from_utf8_lossy(&leftover));
    }
}
