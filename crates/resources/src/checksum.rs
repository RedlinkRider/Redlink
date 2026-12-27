//! MD5 checksums that tell files and maps apart. What a checksum means is up
//! to its user, such as IWAD identification.

use md5::{Digest, Md5};

use crate::{DecodedMap, MapFormat};

/// The MD5 checksum of `bytes`, as lowercase hexadecimal.
pub(crate) fn checksum(bytes: &[u8]) -> String {
    hexadecimal(Md5::new_with_prefix(bytes))
}

fn hexadecimal(md5: Md5) -> String {
    md5.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A mounted WAD's or patch's file name and checksum, to recognize the file later.
/// See the [example](crate::ResourceStore::mounted_wads).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WadIdentity<'a> {
    /// File name without its folder.
    pub file_name: &'a str,
    /// MD5 checksum of the whole file, as lowercase hexadecimal.
    pub md5: &'a str,
}

impl DecodedMap {
    /// MD5 checksum of what the map's author placed: things, lines, sides,
    /// sectors and the vertices lines use, as lowercase hexadecimal. Building
    /// the map's nodes again does not change it, although node builders add
    /// vertices.
    ///
    /// ```no_run
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let id = store.find_map(LumpName::parse("E1M1")?).ok_or("no map")?;
    /// println!("E1M1 is {}", store.decode_map(id)?.checksum());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn checksum(&self) -> String {
        const LUMPS: [&str; 4] = ["THINGS", "LINEDEFS", "SIDEDEFS", "SECTORS"];
        let mut md5 = Md5::new();
        for lump in self.source_lumps() {
            let name = lump.name().to_ascii_uppercase();
            // A UDMF map is a single text without nodes.
            if LUMPS.contains(&name.as_str())
                || self.format() == MapFormat::Udmf && name == "TEXTMAP"
            {
                md5.update(name);
                md5.update((lump.bytes().len() as u64).to_le_bytes());
                md5.update(lump.bytes());
            }
        }
        let used =
            self.linedefs().map(|line| line.start.max(line.end) + 1).max();
        for vertex in self.vertices().take(used.unwrap_or(0)) {
            md5.update(vertex.x.to_le_bytes());
            md5.update(vertex.y.to_le_bytes());
        }
        hexadecimal(md5)
    }
}

#[cfg(test)]
mod tests {
    use super::checksum;

    #[test]
    fn checksums_are_lowercase_md5() {
        assert_eq!(checksum(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
}
