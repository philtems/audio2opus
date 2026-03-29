use std::error;
use std::io;
use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum OggReadError {
    NoCapturePatternFound,
    InvalidStreamStructVer(u8),
    HashMismatch(u32, u32),
    ReadError(io::Error),
    InvalidData,
}

impl Display for OggReadError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        match self {
            OggReadError::NoCapturePatternFound => write!(f, "No Ogg capture pattern found"),
            OggReadError::InvalidStreamStructVer(_) => write!(f, "Invalid stream structure version"),
            OggReadError::HashMismatch(_, _) => write!(f, "CRC32 hash mismatch"),
            OggReadError::ReadError(e) => write!(f, "I/O error: {}", e),
            OggReadError::InvalidData => write!(f, "Invalid data"),
        }
    }
}

impl error::Error for OggReadError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            OggReadError::ReadError(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for OggReadError {
    fn from(err: io::Error) -> OggReadError {
        OggReadError::ReadError(err)
    }
}

// Structures factices pour que le module compile si vous n'avez pas copié tout le code
// Remplacez ceci par le contenu complet de votre fichier reading.rs original si nécessaire.
pub struct PageParsingOptions {
    pub verify_checksum: bool,
}

impl Default for PageParsingOptions {
    fn default() -> Self {
        Self { verify_checksum: true }
    }
}

pub struct PacketReader<T> {
    _reader: T,
}

impl<T: io::Read + io::Seek> PacketReader<T> {
    pub fn new(_rdr: T) -> Self {
        PacketReader { _reader: _rdr }
    }
    // Ajoutez les autres méthodes si vous copiez le code complet
}

