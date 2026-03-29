// Import modifié pour utiliser la fonction du module audio
use crate::audio::{decode_file, encode_opus_to_ogg};
use crate::cli::BitrateConfig;
use anyhow::{anyhow, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use lazy_static::lazy_static;

lazy_static! {
    static ref PRINT_MUTEX: Mutex<()> = Mutex::new(());
}

pub fn encode_file(
    file_info: &crate::scanner::FileInfo,
    output_dir: &Option<PathBuf>,
    remove_original: bool,
    bitrate_config: &BitrateConfig,
    vbr: bool,
    complexity: u8,
    downmix_to_stereo: bool,
    debug: bool,
) -> Result<PathBuf> {
    let input_path = &file_info.path;
    
    // Extension changée en .opus
    let output_path = get_output_path(input_path, output_dir, &file_info.relative_path, "opus")?;
    
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let output_path = resolve_name_conflict(&output_path)?;
    
    {
        let _lock = PRINT_MUTEX.lock().unwrap();
        println!("   Encoding: {}", input_path.display());
    }
    
    if debug {
        eprintln!("[DEBUG] Starting decode for: {}", input_path.display());
    }
    
    let (pcm_data, audio_info) = decode_file(input_path, 48000, downmix_to_stereo)?;
    
    let channels = audio_info.channels;
    let bitrate = bitrate_config.calculate_bitrate(channels);
    
    if debug {
        eprintln!("[DEBUG] Decoded: {} channels, {} Hz, {} samples", 
                  channels, audio_info.sample_rate, pcm_data[0].len());
        eprintln!("[DEBUG] Bitrate: {} kbps, VBR: {}, Complexity: {}", 
                  bitrate, vbr, complexity);
    }
    
//    {
//        let _lock = PRINT_MUTEX.lock().unwrap();
//        println!("   Format: {} channels, {} Hz, {} kbps", 
//                 channels, audio_info.sample_rate, bitrate);
//     }
    
    if debug {
        eprintln!("[DEBUG] Starting Ogg/Opus encoding...");
    }
    
    // Appel de la fonction mise à jour
    encode_opus_to_ogg(
        &pcm_data, 
        channels, 
        audio_info.sample_rate, 
        bitrate, 
        vbr, 
        complexity,
        &output_path
    )?;
    
    if remove_original {
        if debug {
            eprintln!("[DEBUG] Removing original: {}", input_path.display());
        }
        fs::remove_file(input_path)?;
        {
            let _lock = PRINT_MUTEX.lock().unwrap();
            println!("   Removed original: {}", input_path.display());
        }
    }
    
    if debug {
        eprintln!("[DEBUG] Successfully encoded: {}", output_path.display());
    }
    
    Ok(output_path)
}

fn get_output_path(
    input_path: &Path,
    output_dir: &Option<PathBuf>,
    relative_path: &Path,
    extension: &str,
) -> Result<PathBuf> {
    if let Some(out_dir) = output_dir {
        let mut output = out_dir.clone();
        output.push(relative_path);
        output.set_extension(extension);
        Ok(output)
    } else {
        let mut output = input_path.to_path_buf();
        output.set_extension(extension);
        Ok(output)
    }
}

fn resolve_name_conflict(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        return Ok(path.to_path_buf());
    }
    
    let stem = path.file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| anyhow!("Invalid file name"))?;
    
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let extension = path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("opus");
    
    let mut counter = 1;
    loop {
        let new_name = format!("{}.{}.{}", stem, counter, extension);
        let new_path = parent.join(new_name);
        
        if !new_path.exists() {
            return Ok(new_path);
        }
        
        counter += 1;
    }
}

