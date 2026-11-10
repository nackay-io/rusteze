use std::collections::HashMap;
use std::fs::File;
use std::io::{Read};

use crate::request::{Params, PostData};
use crate::utils::reader::DynBuf;
use crate::utils::fs::UploadedFile;

enum ParserState {
    Start,
    Header,
    File(File),
    Field(String),
    EndCheck,
}

pub struct Multipart;

impl Multipart {
    pub fn parse<R: Read>(reader: &mut DynBuf<R>, boundary: &str, content_length: usize) -> Result<PostData, String> {
        let boundary_marker = format!("\r\n--{}", boundary).into_bytes();
        let boundary_start = format!("--{}", boundary).into_bytes();

        let mut state = ParserState::Start;

        let mut params = HashMap::new();
        let mut files = None;
        let mut files_vec= Vec::default();

        while reader.processed() < content_length {
            let remaining_bytes: Option<usize> = Some(content_length.saturating_sub(reader.processed()));
            match state {
                ParserState::Start => {
                    match reader.read_until(&boundary_start, remaining_bytes) {
                        Ok(_) => {
                            state = ParserState::Header;
                            continue;
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                }
                ParserState::Header => {
                    match reader.read_until(b"\r\n\r\n", remaining_bytes) {
                        Ok(bytes) => {
                            let string = String::from_utf8(bytes)
                                .map_err(|e| format!("Bad Request: Invalid UTF-8 in headers, {}", e))?;
                            let name = Self::extract_field_name(string.clone());

                            match Self::extract_filename(string.clone()) {
                                Some(filename) => {
                                    params.insert(name, filename.clone());
                                    let (file, path) = UploadedFile::create()?;

                                    files_vec.push(
                                        UploadedFile{
                                            filename,
                                            path,
                                            content_type: "application/octet-stream".to_string(),
                                        }
                                    );

                                    state = ParserState::File(file);
                                    continue;
                                }
                                None => {
                                    state = ParserState::Field(name.to_string());
                                    continue;
                                }
                            }
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                }
                ParserState::Field(ref key) => {
                    match reader.read_until(&boundary_marker, remaining_bytes) {
                        Ok(bytes) => {
                            let string = String::from_utf8_lossy(bytes.as_slice());
                            params.insert(key.clone(), string.to_string());

                            state = ParserState::EndCheck;
                            continue;
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                }
                ParserState::File(ref mut file) => {
                    reader.write_until(&boundary_marker, file, remaining_bytes)
                        .map_err(|e| format!("Failed to write to file : {}", e))?;
                    state = ParserState::EndCheck;
                    continue;
                }
                ParserState::EndCheck => {
                    if reader.buf.starts_with(b"--") {
                        println!("{:?}", params);
                        if files_vec.len() > 0 {
                            files = Some(files_vec)
                        }
                        let postdata = PostData{
                            params,
                            files,
                        };
                        return Ok(postdata);
                    }else {
                        state = ParserState::Header;
                        continue;
                    }
                }
            }
        }
        Err("The request is longer than the content-length".to_string())
    }

    fn extract_filename(header_str: String) -> Option<String> {
        if let Some((_, tail)) = header_str.split_once("filename=") {
            if let Some((filename, _)) = tail.split_once("\r\nContent-Type") {
                return Some(filename.trim_matches('"').to_string());
            }
        }
        None
    }

    fn extract_field_name(headers_str: String) -> String {
        if let Some((_, tail)) = headers_str.split_once("name=") {
            if let Some((name, _)) = tail.split_once(";") {
                return name.trim_matches('"').to_string();
            }
            return tail.trim_matches('"').to_string();
        }
        "".to_string()
    }
}