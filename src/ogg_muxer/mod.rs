//! Module de muxage Ogg intégré (issu de la crate ogg 0.9.1)
//! Permet d'éviter les dépendances externes et les conflits de version.

pub mod crc;
pub mod writing;
// Le module reading est inclus pour complétude mais non utilisé dans l'encodage
pub mod reading;

pub use writing::{PacketWriter, PacketWriteEndInfo};
// Ces imports peuvent être commentés s'ils ne sont pas utilisés
// pub use reading::{PacketReader, OggReadError, PageParsingOptions};
// pub use crc::vorbis_crc32_update;

