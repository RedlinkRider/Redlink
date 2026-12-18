//! Generated WAD, picture, flat, map and audio input for the resource decoders.

use proptest::collection::vec;
use proptest::prelude::*;
use std::fmt::Display;

use redlink_resources::{
    IndexedImage, LumpName, Namespace, ResourceError, ResourceStore,
};

const LABEL: &str = "generated.wad";

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let directory_offset =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    bytes.extend_from_slice(&(directory_offset as i32).to_le_bytes());
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    let mut offset = 12_i32;
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded = [0; 8];
        encoded
            .iter_mut()
            .zip(name.bytes())
            .for_each(|(slot, byte)| *slot = byte);
        bytes.extend_from_slice(&encoded);
        offset += data.len() as i32;
    }
    bytes
}

fn fail(error: impl Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

/// Decodes `data` mounted as the only lump of a WAD.
fn decode(
    data: &[u8],
    flat: bool,
) -> Result<Result<IndexedImage, ResourceError>, TestCaseError> {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes(LABEL, wad(&[("LUMP", data)])).map_err(fail)?;
    let lump = LumpName::parse("LUMP").map_err(fail)?;
    let id = store
        .find(Namespace::Global, lump)
        .ok_or_else(|| fail("mounted lump is missing"))?;
    Ok(if flat { store.decode_flat(id) } else { store.decode_picture(id) })
}

fn check_image(
    result: Result<IndexedImage, ResourceError>,
) -> Result<(), TestCaseError> {
    match result {
        Ok(image) => {
            let size = usize::from(image.width) * usize::from(image.height);
            prop_assert_eq!(image.pixels.len(), size);
            prop_assert_eq!(image.coverage.len(), size);
        }
        Err(error) => {
            prop_assert!(error.to_string().contains(LABEL), "{error}")
        }
    }
    Ok(())
}

/// One post: its first row, that row as stored, length and palette index.
#[derive(Clone, Debug)]
struct Post {
    top: usize,
    stored_top: u8,
    length: u8,
    pixel: u8,
}

#[derive(Clone, Debug)]
struct GeneratedPicture {
    height: u16,
    offsets: (i16, i16),
    columns: Vec<Vec<Post>>,
}

impl GeneratedPicture {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = (self.columns.len() as u16).to_le_bytes().to_vec();
        bytes.extend_from_slice(&self.height.to_le_bytes());
        bytes.extend_from_slice(&self.offsets.0.to_le_bytes());
        bytes.extend_from_slice(&self.offsets.1.to_le_bytes());
        let table_size = bytes.len() + self.columns.len() * 4;
        let mut posts = Vec::new();
        for column in &self.columns {
            bytes.extend_from_slice(
                &((table_size + posts.len()) as i32).to_le_bytes(),
            );
            for post in column {
                posts.extend_from_slice(&[post.stored_top, post.length, 0]);
                posts.extend(std::iter::repeat_n(
                    post.pixel,
                    usize::from(post.length),
                ));
                posts.push(0);
            }
            posts.push(0xFF);
        }
        bytes.extend(posts);
        bytes
    }
}

/// A top past row 254 is stored relative to the previous post, as tall
/// patches do; posts neither form can reach are dropped.
fn picture() -> impl Strategy<Value = GeneratedPicture> {
    let gap = prop_oneof![0..40_usize, 100..250_usize];
    let column = vec((gap, 1..=24_u8, any::<u8>()), 0..8);
    (1..=320_u16, any::<(i16, i16)>(), vec(column, 1..6)).prop_map(
        |(height, offsets, raw_columns)| {
            let mut columns = Vec::new();
            let mut tallest = 0;
            for raw in raw_columns {
                let mut posts: Vec<Post> = Vec::new();
                for (gap, length, pixel) in raw {
                    let top = posts.last().map_or(gap, |post| {
                        post.top + usize::from(post.length) + gap
                    });
                    let stored = match posts.last() {
                        _ if top < 255 => top,
                        Some(previous)
                            if top - previous.top <= previous.top.min(254) =>
                        {
                            top - previous.top
                        }
                        _ => break,
                    };
                    tallest = tallest.max(top + usize::from(length));
                    posts.push(Post {
                        top,
                        stored_top: stored as u8,
                        length,
                        pixel,
                    });
                }
                columns.push(posts);
            }
            let height = height.max(tallest as u16);
            GeneratedPicture { height, offsets, columns }
        },
    )
}

proptest! {
    #[test]
    fn arbitrary_wad_bytes_mount_or_fail_with_context(
        bytes in vec(any::<u8>(), 0..256),
        header in prop_oneof![Just(&b"PWAD"[..]), Just(&b"IWAD"[..])],
        count in prop_oneof![0..8_i32, any::<i32>()],
        offset in prop_oneof![0..256_i32, any::<i32>()],
    ) {
        for candidate in [bytes.clone(), {
            let mut framed = header.to_vec();
            framed.extend_from_slice(&count.to_le_bytes());
            framed.extend_from_slice(&offset.to_le_bytes());
            framed.extend_from_slice(&bytes);
            framed
        }] {
            if let Err(error) = ResourceStore::new().mount_wad_bytes(LABEL, candidate) {
                prop_assert!(error.to_string().contains(LABEL), "{error}");
            }
        }
    }

    #[test]
    fn arbitrary_picture_bytes_decode_or_fail_with_context(
        width in prop_oneof![1..8_u16, any::<u16>()],
        height in prop_oneof![1..300_u16, any::<u16>()],
        body in vec(any::<u8>(), 0..512),
    ) {
        let mut bytes = width.to_le_bytes().to_vec();
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend(body);
        check_image(decode(&bytes, false)?)?;
    }

    #[test]
    fn generated_pictures_decode_every_post(picture in picture()) {
        let image = decode(&picture.encode(), false)?.map_err(fail)?;
        prop_assert_eq!(image.width as usize, picture.columns.len());
        prop_assert_eq!(image.height, picture.height);
        prop_assert_eq!((image.left_offset, image.top_offset), picture.offsets);
        let width = picture.columns.len();
        for (x, column) in picture.columns.iter().enumerate() {
            for y in 0..usize::from(picture.height) {
                let index = y * width + x;
                let post = column
                    .iter()
                    .find(|post| (post.top..post.top + usize::from(post.length)).contains(&y));
                match post {
                    Some(post) => {
                        prop_assert_eq!(image.coverage[index], 255, "column {}, row {}", x, y);
                        prop_assert_eq!(image.pixels[index], post.pixel);
                    }
                    None => prop_assert_eq!(image.coverage[index], 0, "column {}, row {}", x, y),
                }
            }
        }
    }

    #[test]
    fn truncated_pictures_fail_with_context(picture in picture(), cut in any::<prop::sample::Index>()) {
        let bytes = picture.encode();
        let length = cut.index(bytes.len());
        let error = decode(&bytes[..length], false)?.err().ok_or_else(|| fail("truncated picture decoded"))?;
        prop_assert!(error.to_string().contains(LABEL), "{error}");
    }

    #[test]
    fn arbitrary_flat_bytes_decode_or_fail_with_context(
        bytes in prop_oneof![vec(any::<u8>(), 4096), vec(any::<u8>(), 0..8192)],
    ) {
        check_image(decode(&bytes, true)?)?;
    }

    #[test]
    fn arbitrary_map_lumps_decode_or_fail_with_context(
        records in vec((vec(any::<u8>(), 0..256), any::<bool>()), 8),
        reject in vec(any::<u8>(), 0..64),
        blockmap in vec(any::<u8>(), 0..128),
    ) {
        const LUMPS: [(&str, usize); 8] = [
            ("THINGS", 10), ("LINEDEFS", 14), ("SIDEDEFS", 30), ("VERTEXES", 4),
            ("SEGS", 12), ("SSECTORS", 4), ("NODES", 28), ("SECTORS", 26),
        ];
        let data: Vec<Vec<u8>> = LUMPS
            .iter()
            .zip(records)
            .map(|((_, record), (mut bytes, whole_records))| {
                if whole_records {
                    bytes.truncate(bytes.len() - bytes.len() % record);
                }
                bytes
            })
            .collect();
        let mut lumps: Vec<(&str, &[u8])> = vec![("MAP01", &[])];
        lumps.extend(LUMPS.iter().zip(&data).map(|((name, _), data)| (*name, data.as_slice())));
        lumps.extend([("REJECT", reject.as_slice()), ("BLOCKMAP", blockmap.as_slice())]);
        let mut store = ResourceStore::new();
        store.mount_wad_bytes(LABEL, wad(&lumps)).unwrap();
        let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
        if let Err(error) = store.decode_map(id) {
            prop_assert!(error.to_string().contains(LABEL), "{error}");
        }
    }

    #[test]
    fn generated_dmx_lengths_are_checked_and_padding_is_removed(
        body in vec(any::<u8>(), 0..180),
        declared in 0..200_u32,
        rate in 1..=u16::MAX,
    ) {
        let mut bytes = 3_u16.to_le_bytes().to_vec();
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&declared.to_le_bytes());
        bytes.extend_from_slice(&body);

        let mut store = ResourceStore::new();
        store.mount_wad_bytes(LABEL, wad(&[("DSOUND", &bytes)])).map_err(fail)?;
        let name = LumpName::parse("DSOUND").map_err(fail)?;
        let id = store.find(Namespace::Global, name).ok_or_else(|| fail("sound lump missing"))?;
        let length = declared as usize;
        if (49..=body.len()).contains(&length) {
            let sound = store.decode_dmx_sound(id).map_err(fail)?;
            prop_assert_eq!(sound.sample_rate(), rate);
            prop_assert_eq!(sound.samples(), &body[16..length - 16]);
        } else {
            let error = store.decode_dmx_sound(id).err().ok_or_else(|| fail("invalid declared length decoded"))?;
            prop_assert!(error.to_string().contains(LABEL), "{error}");
        }
    }
}
