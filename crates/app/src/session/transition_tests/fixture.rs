//! An original test room with a single exit switch and generated artwork.

fn words(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn name(label: &str) -> [u8; 8] {
    let mut bytes = [0; 8];
    for (byte, letter) in bytes.iter_mut().zip(label.bytes()) {
        *byte = letter;
    }
    bytes
}

fn picture(color: u8) -> Vec<u8> {
    let mut bytes = words(&[64, 64, 0, 0]);
    for column in 0..64_u32 {
        bytes.extend((264 + 69 * column).to_le_bytes());
    }
    for _ in 0..64 {
        bytes.extend([0, 64, 0]);
        bytes.extend([color; 64]);
        bytes.extend([0, 255]);
    }
    bytes
}

pub(super) fn exit_room() -> Vec<u8> {
    let vertices = words(&[-64, -64, -64, 64, 64, 64, 64, -64]);
    let mut lines = Vec::new();
    let mut sides = Vec::new();
    let mut segs = Vec::new();
    for (line, angle) in [0x4000_u16, 0, 0xC000, 0x8000].into_iter().enumerate()
    {
        let start = line as i16;
        let end = (start + 1) % 4;
        let exit = line == 2;
        lines.extend(words(&[
            start,
            end,
            1,
            if exit { 11 } else { 0 },
            0,
            start,
            -1,
        ]));
        sides.extend(words(&[0, 0]));
        // Mount the alternate as an unused upper texture on the one-sided wall.
        sides.extend(name(if exit { "SW2COMP" } else { "-" }));
        sides.extend(name("-"));
        sides.extend(name(if exit { "SW1COMP" } else { "ROOMWALL" }));
        sides.extend(words(&[0]));
        segs.extend(words(&[start, end, angle as i16, start, 0, 0]));
    }
    let mut sector = words(&[0, 64]);
    sector.extend(name("ROOMFLAT"));
    sector.extend(name("ROOMFLAT"));
    sector.extend(words(&[255, 0, 0]));
    let palette: Vec<u8> = (0..=255).flat_map(|color| [color; 3]).collect();
    let light_tables: Vec<u8> = (0..34).flat_map(|_| 0..=255).collect();
    let lumps: &[(&str, &[u8])] = &[
        ("FREEDOOM", b"Generated test data"),
        ("PLAYPAL", &palette),
        ("COLORMAP", &light_tables),
        ("F_START", b""),
        ("ROOMFLAT", &[64; 4096]),
        ("F_END", b""),
        ("ROOMWALL", &picture(96)),
        ("SW1COMP", &picture(128)),
        ("SW2COMP", &picture(224)),
        ("INTERPIC", &picture(80)),
        ("MAP01", b""),
        ("THINGS", &words(&[32, 0, 0, 1, 7])),
        ("LINEDEFS", &lines),
        ("SIDEDEFS", &sides),
        ("VERTEXES", &vertices),
        ("SEGS", &segs),
        ("SSECTORS", &words(&[4, 0])),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ];
    let directory =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
    let mut wad = b"IWAD".to_vec();
    wad.extend((lumps.len() as u32).to_le_bytes());
    wad.extend((directory as u32).to_le_bytes());
    let mut entries = Vec::new();
    for &(label, data) in lumps {
        entries.extend((wad.len() as u32).to_le_bytes());
        entries.extend((data.len() as u32).to_le_bytes());
        entries.extend(name(label));
        wad.extend(data);
    }
    wad.extend(entries);
    wad
}
