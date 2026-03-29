use clap::{Args, Parser};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "audio2opus")]
#[command(author = "Philippe TEMESI <https://www.tems.be>")]
#[command(version = "1.2")]
#[command(about = "Convert audio files to Opus format (Ogg container) - Integrated Muxing", long_about = None)]
#[command(before_help = "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")]
#[command(after_help = "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")]
pub struct Cli {
    /// Input file or directory
    #[arg(value_name = "INPUT")]
    pub input: PathBuf,

    /// Output directory (default: same as input)
    #[arg(short, long)]
    pub output_dir: Option<PathBuf>,

    /// Process directories recursively
    #[arg(short, long)]
    pub recursive: bool,

    /// Remove original files after successful encoding
    #[arg(long)]
    pub remove_original: bool,

    /// Use VBR encoding (default: true)
    #[arg(long, default_value_t = true)]
    pub vbr: bool,

    /// Encoding complexity (0-10, higher = slower but better quality)
    #[arg(long, default_value_t = 10)]
    pub complexity: u8,

    /// Downmix multi-channel audio to stereo
    #[arg(long, default_value_t = false)]
    pub downmix_to_stereo: bool,

    /// Enable debug logging
    #[arg(long, default_value_t = false)]
    pub debug: bool,

    /// Suppress banner (only show errors and progress)
    #[arg(long, default_value_t = false)]
    pub no_banner: bool,

    /// Bitrate configuration
    #[command(flatten)]
    pub bitrate_config: BitrateConfig,
}

#[derive(Debug, Clone, Args)]
#[command(next_help_heading = "Bitrate Options")]
pub struct BitrateConfig {
    /// Bitrate for mono files (kbps)
    #[arg(long, default_value_t = 96)]
    pub mono_bitrate: u32,

    /// Base bitrate for stereo and multi-channel (kbps)
    #[arg(long, default_value_t = 192)]
    pub stereo_base_bitrate: u32,

    /// Additional bitrate per extra channel beyond stereo (kbps)
    #[arg(long, default_value_t = 64)]
    pub extra_channel_bitrate: u32,

    /// Maximum bitrate limit (kbps)
    #[arg(long)]
    pub max_bitrate: Option<u32>,
}

impl BitrateConfig {
    pub fn calculate_bitrate(&self, channels: u8) -> u32 {
        let bitrate = match channels {
            1 => self.mono_bitrate,
            2 => self.stereo_base_bitrate,
            _ => self.stereo_base_bitrate + ((channels - 2) as u32 * self.extra_channel_bitrate),
        };

        match self.max_bitrate {
            Some(max) if bitrate > max => max,
            _ => bitrate,
        }
    }
}

