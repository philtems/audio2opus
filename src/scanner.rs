use anyhow::Result;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct FileInfo {
    pub path: PathBuf,
    pub relative_path: PathBuf,
}

pub fn scan_files(input: &Path, recursive: bool) -> Result<Vec<FileInfo>> {
    let mut files = Vec::new();
    
    let extensions = [
        "wav", "mp3", "flac", "ogg", 
        "WAV", "MP3", "FLAC", "OGG",
    ];

    if input.is_file() {
        if let Some(ext) = input.extension() {
            if extensions.contains(&ext.to_str().unwrap_or("")) {
                files.push(FileInfo {
                    path: input.to_path_buf(),
                    relative_path: PathBuf::from(input.file_name().unwrap_or_default()),
                });
            }
        }
    } else if input.is_dir() {
        let walker = if recursive {
            WalkDir::new(input).into_iter()
        } else {
            WalkDir::new(input).max_depth(1).into_iter()
        };

        for entry in walker {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                if let Some(ext) = path.extension() {
                    if extensions.contains(&ext.to_str().unwrap_or("")) {
                        let relative = path.strip_prefix(input).unwrap_or(path).to_path_buf();
                        files.push(FileInfo {
                            path: path.to_path_buf(),
                            relative_path: relative,
                        });
                    }
                }
            }
        }
    }

    Ok(files)
}

