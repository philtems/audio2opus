mod ogg_muxer;

mod audio;
mod cli;
mod encoder;
mod progress;
mod scanner;

use anyhow::Result;
use clap::Parser;
use cli::Cli;
use progress::ProgressManager;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const APP_NAME: &str = "audio2opus";
const APP_VERSION: &str = "1.2";
const APP_AUTHOR: &str = "Philippe TEMESI";
const APP_URL: &str = "https://www.tems.be";
const APP_YEAR: &str = "2026";

fn print_banner() {
    println!("{} v{}", APP_NAME, APP_VERSION);
    println!("{} © {} <{}>", APP_AUTHOR, APP_YEAR, APP_URL);
    println!();
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Print banner unless suppressed
    if !cli.no_banner {
        print_banner();
    }
    
    // Initialize logger
    if cli.debug {
        unsafe {
            std::env::set_var("RUST_LOG", "debug");
        }
        env_logger::init();
        eprintln!("Debug logging enabled");
    } else {
        env_logger::init();
    }
    
    // Scan files
    println!("🔍 Scanning files...");
    let files = scanner::scan_files(&cli.input, cli.recursive)?;
    
    if files.is_empty() {
        println!("No audio files found.");
        return Ok(());
    }

    println!("Found {} audio files to process", files.len());
    println!();

    // Progress management
    let progress = ProgressManager::new(files.len());
    let processed = Arc::new(AtomicUsize::new(0));
    let start_time = Instant::now();

    // Channel for progress updates
    let (tx, rx) = crossbeam_channel::unbounded();

    // Parallel processing
    use rayon::prelude::*;
    let bitrate_config = cli.bitrate_config.clone();
    
    files.par_iter().for_each_with(tx, |tx, file| {
        let result = encoder::encode_file(
            file,
            &cli.output_dir,
            cli.remove_original,
            &bitrate_config,
            cli.vbr,
            cli.complexity,
            cli.downmix_to_stereo,
            cli.debug,
        );

        tx.send((file, result)).unwrap();
    });

    // Receive results and update progress
    let mut success_count = 0;
    let mut error_count = 0;
    let mut errors = Vec::new();

    for (file, result) in rx {
        processed.fetch_add(1, Ordering::Relaxed);
        
        match result {
            Ok(output_path) => {
                success_count += 1;
                progress.update_success(&file.path, &output_path);
            }
            Err(e) => {
                error_count += 1;
                errors.push((file.path.clone(), e));
                progress.update_error(&file.path);
            }
        }
    }

    progress.finish();

    // Final report
    let elapsed = start_time.elapsed();
    println!();
    println!("📊 Summary:");
    println!("   ✅ Successful: {}", success_count);
    println!("   ❌ Failed: {}", error_count);
    println!("   ⏱️  Time: {:.2}s", elapsed.as_secs_f64());
    
    if !errors.is_empty() {
        println!();
        println!("Errors:");
        for (path, error) in errors {
            println!("   • {}: {}", path.display(), error);
        }
    }

    Ok(())
}

