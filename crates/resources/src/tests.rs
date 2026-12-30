use super::*;

mod audio;
mod compat_level;
mod definitions;
mod flats;
mod genmidi;
mod launch;
mod maps;
mod midi;
mod mixing;
mod mounting;
mod music;
mod music_selection;
mod palettes;
mod patches;
mod pictures;
mod sprites;
mod titles;
mod wall_textures;

pub(crate) fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    let directory_offset =
        12 + lumps.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
    bytes.extend_from_slice(&(directory_offset as i32).to_le_bytes());

    let mut offset = 12_i32;
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded_name = [0; 8];
        encoded_name[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&encoded_name);
        offset += data.len() as i32;
    }
    bytes
}

fn pnames(name: &str) -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    bytes.extend_from_slice(&encoded);
    bytes
}

fn texture_x(name: &str, width: i16) -> Vec<u8> {
    texture_x_with_size(name, width, 1)
}

fn texture_x_with_size(name: &str, width: i16, height: i16) -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&8_i32.to_le_bytes());
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    bytes.extend_from_slice(&encoded);
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&1_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes
}
