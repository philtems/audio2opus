use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub struct ProgressManager {
    processed: Arc<AtomicUsize>,
    total_files: usize,
}

impl ProgressManager {
    pub fn new(total_files: usize) -> Self {
        Self {
            processed: Arc::new(AtomicUsize::new(0)),
            total_files,
        }
    }
    
    pub fn update_success(&self, input: &Path, output: &Path) {
        let processed = self.processed.fetch_add(1, Ordering::Relaxed) + 1;
        println!(
            "[{}/{}] ✓ {} → {}",
            processed,
            self.total_files,
            input.file_name().unwrap_or_default().to_string_lossy(),
            output.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    
    pub fn update_error(&self, input: &Path) {
        let processed = self.processed.fetch_add(1, Ordering::Relaxed) + 1;
        println!(
            "[{}/{}] ✗ {}",
            processed,
            self.total_files,
            input.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    
    pub fn finish(&self) {
        // Nothing to do
    }
}

