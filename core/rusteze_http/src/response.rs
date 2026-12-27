use std::net::TcpStream;
use std::io::{Write, Read};
use std::fs::File;
use std::path::Path;
use crate::{ContentType, StatusCode};
pub enum HttpBody {
    Empty,
    Memory(Vec<u8>),
    File(File),
}

pub struct Response {
    pub status: StatusCode,
    pub content_type: ContentType,
    pub headers: std::collections::HashMap<String, String>,
    pub body: HttpBody,
}

impl Response {
    /// Raccourci pour créer une réponse HTML rapide
    pub fn html(status: StatusCode, html_content: String) -> Self {
        let mut headers = std::collections::HashMap::new();
        headers.insert("Content-Length".to_string(), html_content.len().to_string());

        Self {
            status,
            content_type: ContentType::TextHtml,
            headers,
            body: HttpBody::Memory(html_content.into_bytes()),
        }
    }

    pub fn error(status_code: StatusCode) -> Self {
        Self::html(status_code, status_code.as_str().to_string())
    }

    /// Raccourci pour renvoyer un fichier statique (très performant !)
    pub fn file(status: StatusCode, path: &Path) -> Self {
        let mut headers = std::collections::HashMap::new();
        let Ok(file) = File::open(path) else {
            return Response::error(StatusCode::NotFound);
        };

        // On récupère la taille du fichier sur le disque pour le Content-Length
        if let Ok(metadata) = file.metadata() {
            headers.insert("Content-Length".to_string(), metadata.len().to_string());
        }

        let content_type = ContentType::from_extension(path.extension());

        Self {
            status,
            content_type,
            headers,
            body: HttpBody::File(file),
        }
    }

    pub fn send<W: Write>(self, stream: &mut W, keep_alive: bool) -> std::io::Result<()> {
        // 1. Écriture de la ligne de statut et des en-têtes
        let status_line = format!("HTTP/1.1 {} {}\r\n", self.status as u16, self.status.as_str());
        stream.write_all(status_line.as_bytes())?;

        let content_type_header = format!("Content-Type: {}\r\n", self.content_type.as_str());
        stream.write_all(content_type_header.as_bytes())?;

        if !keep_alive {
            stream.write_all("Connection: close".as_bytes())?;
        }

        for (key, value) in self.headers {
            stream.write_all(format!("{}: {}\r\n", key, value).as_bytes())?;
        }
        stream.write_all(b"\r\n")?; // Fin des en-têtes

        // 2. Écriture intelligente du Body
        match self.body {
            HttpBody::Empty => {}

            HttpBody::Memory(bytes) => {
                // Tout est déjà en mémoire, on envoie d'un coup
                stream.write_all(&bytes)?;
            }

            HttpBody::File(mut file) => {
                // C'est un fichier ! On utilise un tampon fixe de 4096 octets
                // pour ne pas saturer la RAM, et on stream vers le client
                let mut buffer = [0u8; 4096];
                loop {
                    let n = file.read(&mut buffer)?;
                    if n == 0 { break; } // Fin du fichier
                    stream.write_all(&buffer[..n])?;
                }
            }
        }

        stream.flush()?;
        Ok(())
    }
    
    
}