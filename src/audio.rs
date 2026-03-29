// src/audio.rs
use anyhow::{anyhow, Result};
use audiopus::coder::Encoder;
use audiopus::{Application, Bitrate, Channels, SampleRate};
use symphonia::core::audio::AudioBufferRef;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use std::fs::File;
use std::io::{Write, BufWriter};
use std::path::Path;
use std::sync::Mutex;
use lazy_static::lazy_static;

// Import du module local Ogg
use crate::ogg_muxer::{PacketWriter, PacketWriteEndInfo};

lazy_static! {
    static ref LOG_MUTEX: Mutex<()> = Mutex::new(());
}

macro_rules! debug_log {
    ($($arg:tt)*) => {
        #[cfg(debug_assertions)]
        {
            let _lock = LOG_MUTEX.lock().unwrap();
            eprintln!($($arg)*);
        }
    };
}

pub struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u8,
    pub duration_secs: Option<f64>,
}

// ============================================================================
// 1. DÉCODAGE & TRAITEMENT
// ============================================================================

pub fn decode_file(
    path: &Path,
    target_sample_rate: u32,
    downmix_to_stereo: bool,
) -> Result<(Vec<Vec<f32>>, AudioInfo)> {
    debug_log!("Decoding: {}", path.display());
    
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension() {
        if let Some(ext_str) = ext.to_str() { hint.with_extension(ext_str); }
    }

    let probed = symphonia::default::get_probe().format(
        &hint, mss, &FormatOptions::default(), &MetadataOptions::default()
    )?;
    let mut format = probed.format;
    let track = format.tracks().iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow!("No audio track found"))?;
    
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    
    let mut pcm_data: Vec<Vec<f32>> = Vec::new();
    let mut sample_rate = 0u32;
    let mut channels = 0u8;

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id { continue; }
        match decoder.decode(&packet) {
            Ok(buf_ref) => {
                if sample_rate == 0 {
                    sample_rate = buf_ref.spec().rate;
                    channels = buf_ref.spec().channels.count() as u8;
                    for _ in 0..channels as usize { pcm_data.push(Vec::new()); }
                }
                match buf_ref {
                    AudioBufferRef::F32(b) => {
                        for (i, plane) in b.planes().planes().iter().enumerate() {
                            if i < pcm_data.len() { pcm_data[i].extend_from_slice(plane); }
                        }
                    }
                    AudioBufferRef::S16(b) => {
                        for (i, plane) in b.planes().planes().iter().enumerate() {
                            if i < pcm_data.len() {
                                pcm_data[i].extend(plane.iter().map(|&s| s as f32 / 32768.0));
                            }
                        }
                    }
                    AudioBufferRef::S24(b) => {
                        for (i, plane) in b.planes().planes().iter().enumerate() {
                            if i < pcm_data.len() {
                                pcm_data[i].extend(plane.iter().map(|&s| (s.0 as i32) as f32 / 8388608.0));
                            }
                        }
                    }
                    AudioBufferRef::S32(b) => {
                        for (i, plane) in b.planes().planes().iter().enumerate() {
                            if i < pcm_data.len() {
                                pcm_data[i].extend(plane.iter().map(|&s| s as f32 / 2147483648.0));
                            }
                        }
                    }
                    _ => {}
                }
            }
            Err(_) => continue,
        }
    }

    if pcm_data.is_empty() || pcm_data[0].is_empty() {
        return Err(anyhow!("No audio data decoded"));
    }

    let duration_secs = Some(pcm_data[0].len() as f64 / sample_rate as f64);
    
    // Downmix si nécessaire
    let pcm_data = if downmix_to_stereo && channels > 2 {
        downmix_audio(&pcm_data)
    } else {
        pcm_data
    };
    let final_channels = if downmix_to_stereo && channels > 2 { 2 } else { channels };

    // Resampling si nécessaire (Target toujours 48kHz pour Opus)
    let (pcm_data, final_sample_rate) = if sample_rate != target_sample_rate {
        (resample_audio_simple(&pcm_data, sample_rate, target_sample_rate), target_sample_rate)
    } else {
        (pcm_data, sample_rate)
    };

    Ok((pcm_data, AudioInfo { sample_rate: final_sample_rate, channels: final_channels, duration_secs }))
}

fn downmix_audio(channels_data: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let n = channels_data[0].len();
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    
    match channels_data.len() {
        2 => return channels_data.to_vec(),
        4 => {
            for i in 0..n { 
                l[i] = channels_data[0][i] + 0.7 * channels_data[2][i]; 
                r[i] = channels_data[1][i] + 0.7 * channels_data[3][i]; 
            }
        }
        6 => {
            for i in 0..n { 
                l[i] = channels_data[0][i] + 0.7 * channels_data[2][i] + 0.5 * channels_data[4][i]; 
                r[i] = channels_data[1][i] + 0.7 * channels_data[2][i] + 0.5 * channels_data[5][i]; 
            }
        }
        _ => {
            let f = 1.0 / (channels_data.len() as f32).sqrt();
            for i in 0..n { 
                let s: f32 = channels_data.iter().map(|c| c[i]).sum(); 
                l[i] = s * f; 
                r[i] = l[i]; 
            }
        }
    }
    vec![l, r]
}

fn resample_audio_simple(audio: &[Vec<f32>], from_rate: u32, to_rate: u32) -> Vec<Vec<f32>> {
    let ratio = to_rate as f64 / from_rate as f64;
    let new_len = (audio[0].len() as f64 * ratio) as usize;
    let mut out = Vec::with_capacity(audio.len());
    
    for ch in audio {
        let mut res = Vec::with_capacity(new_len);
        for i in 0..new_len {
            let src = ((i as f64 / ratio) as usize).min(ch.len().saturating_sub(1));
            res.push(ch[src]);
        }
        out.push(res);
    }
    out
}

// ============================================================================
// 2. EN-TÊTES OPUS (RFC 7845)
// ============================================================================

fn create_opus_head(channels: u8) -> Vec<u8> {
    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1);                         // Version
    head.push(channels);                  // Channel Count
    
    // CORRECTION : Pre-skip à 3840 (80ms à 48kHz) pour une lecture correcte et un start à 0
    head.extend_from_slice(&3840u16.to_le_bytes()); 
    
    head.extend_from_slice(&48000u32.to_le_bytes()); // Input Sample Rate (Toujours 48000 pour Opus)
    head.extend_from_slice(&0i16.to_le_bytes());     // Output Gain (0 dB)
    head.push(0);                                    // Channel Mapping Family (0 = Basic)
    head
}

fn create_opus_tags() -> Vec<u8> {
    let mut tags = Vec::new();
    tags.extend_from_slice(b"OpusTags");
    let vendor = "audio2opus 0.1.0";
    let vendor_bytes = vendor.as_bytes();
    tags.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
    tags.extend_from_slice(vendor_bytes);
    tags.extend_from_slice(&0u32.to_le_bytes()); // User comment count (0)
    tags
}

// ============================================================================
// 3. ENCODAGE & MUXAGE OGG (CORRIGÉ DURÉE & GRANULE)
// ============================================================================

pub fn encode_opus_to_ogg(
    pcm_data: &[Vec<f32>],
    channels: u8,
    sample_rate: u32,
    bitrate: u32,
    vbr: bool,
    complexity: u8,
    output_path: &Path,
) -> Result<()> {
    debug_log!("Encoding to Ogg/Opus: {} Hz, {} ch, {} kbps", sample_rate, channels, bitrate);

    let sample_rate_enum = match sample_rate {
        8000 => SampleRate::Hz8000, 
        12000 => SampleRate::Hz12000, 
        16000 => SampleRate::Hz16000,
        24000 => SampleRate::Hz24000, 
        48000 => SampleRate::Hz48000, 
        _ => SampleRate::Hz48000,
    };
    
    let channels_enum = match channels { 
        1 => Channels::Mono, 
        _ => Channels::Stereo 
    };

    let mut encoder = Encoder::new(sample_rate_enum, channels_enum, Application::Audio)?;
    encoder.set_bitrate(Bitrate::BitsPerSecond((bitrate * 1000) as i32))?;
    encoder.set_vbr(vbr)?;
    encoder.set_complexity(complexity)?;

    let file = File::create(output_path)?;
    let mut writer = BufWriter::new(file);

    // Initialisation du PacketWriter Ogg
    let mut ogg_writer = PacketWriter::new(&mut writer);
    let serial = 12345u32; 

    // 1. Écrire le paquet OpusHead (Doit être le tout premier)
    let head_packet = create_opus_head(channels_enum as u8);
    ogg_writer.write_packet(&head_packet, serial, PacketWriteEndInfo::EndPage, 0)?;

    // 2. Écrire le paquet OpusTags (Deuxième paquet)
    let tags_packet = create_opus_tags();
    ogg_writer.write_packet(&tags_packet, serial, PacketWriteEndInfo::EndPage, 0)?;

    // 3. Préparation des données PCM (Interleavage)
    const FRAME_SIZE: usize = 960; // 20ms à 48kHz
    const FRAME_SAMPLES: u64 = 960; // Pour le calcul du granule_pos
    
    let num_samples = pcm_data[0].len();
    let actual_channels = channels_enum as usize;
    
    let mut interleaved = vec![0.0f32; num_samples * actual_channels];
    for i in 0..num_samples {
        for ch in 0..actual_channels {
            if ch < pcm_data.len() {
                interleaved[i * actual_channels + ch] = pcm_data[ch][i];
            } else if actual_channels == 2 && ch == 1 && pcm_data.len() == 1 {
                interleaved[i * 2 + 1] = pcm_data[0][i];
            }
        }
    }

    // 4. Boucle d'encodage et de muxage
    let mut offset = 0;
    let mut temp_buffer = vec![0u8; 1275];
    
    // CORRECTION : Le granule_pos représente le nombre total d'échantillons décodables
    // depuis le début du flux. Il doit être incrémenté de 960 à chaque frame.
    let mut granule_pos: u64 = 0;

    while offset < num_samples {
        let end = (offset + FRAME_SIZE).min(num_samples);
        let len = end - offset;
        
        // Gestion du padding et des données dans un seul vecteur pour la durée de vie
        let mut current_frame: Vec<f32> = Vec::with_capacity(FRAME_SIZE * actual_channels);
        
        if len == FRAME_SIZE {
            // Cas normal : copie directe
            let start = offset * actual_channels;
            current_frame.extend_from_slice(&interleaved[start..start + FRAME_SIZE * actual_channels]);
        } else {
            // Cas du padding (fin de fichier) : on remplit de zéros
            current_frame.resize(FRAME_SIZE * actual_channels, 0.0);
            let start = offset * actual_channels;
            current_frame[..len * actual_channels].copy_from_slice(&interleaved[start..end * actual_channels]);
        }

        // Encodage de la frame
        let encoded_len = encoder.encode_float(&current_frame, &mut temp_buffer)?;

        if encoded_len > 0 {
            // Copie des données encodées pour éviter les conflits de borrow
            let packet_data: Vec<u8> = temp_buffer[..encoded_len].to_vec();
            
            let end_info = if (offset + FRAME_SIZE) >= num_samples {
                PacketWriteEndInfo::EndStream
            } else {
                PacketWriteEndInfo::NormalPacket
            };

            // CORRECTION : Incrémentation correcte du granule_pos (960 échantillons par frame)
            granule_pos += FRAME_SAMPLES;
            
            // Écriture du paquet avec le granule_pos correct
            ogg_writer.write_packet(packet_data, serial, end_info, granule_pos)?;
        }

        offset = end;
    }

    writer.flush()?;
    debug_log!("Ogg/Opus encoding complete: {}", output_path.display());
    Ok(())
}

