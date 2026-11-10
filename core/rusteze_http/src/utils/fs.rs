use std::fs;
use std::fs::File;
use std::path::PathBuf;


#[derive(Debug)]
pub struct UploadedFile {
    pub filename: String,
    pub path: PathBuf,
    pub content_type: String,
}

impl UploadedFile {
    pub fn create() -> Result<(File, PathBuf), String> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();

        let dest_path = PathBuf::from(format!("tmp/upload_{}.jpg", timestamp));
        let mut file_path = std::env::current_dir()
            .map_err(|e| format!("Unable to get current dir : {}", e))?;
        file_path.push(dest_path);

        if let Some(parent_dir) = file_path.parent() {
            fs::create_dir_all(parent_dir).map_err(|e| format!("Unable to create parent dir : {}", e))?;
        }

        let file = File::create(&file_path)
            .map_err(|e| format!("Unable to create temporary file : {}", e))?;

        Ok((file, file_path))
    }
}