use super::*;

fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(normalize_legacy_args(
        arguments.iter().map(OsString::from),
    ))
}

#[test]
fn accepts_familiar_doom_spellings_and_preserves_file_order() {
    let cli = parse(&[
        "redlink",
        "-iwad",
        "doom2.wad",
        "-file",
        "first.wad",
        "second.wad",
        "-warp",
        "12",
        "-skill",
        "4",
    ])
    .unwrap();

    assert_eq!(cli.iwad, Some(PathBuf::from("doom2.wad")));
    assert_eq!(
        cli.file,
        [PathBuf::from("first.wad"), PathBuf::from("second.wad")]
    );
    assert_eq!(cli.warp, ["12"]);
    assert_eq!(cli.skill, Some(4));
}

#[test]
fn rejects_skill_outside_the_classic_range() {
    let error = parse(&["redlink", "--skill", "6"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
}

#[test]
fn rejects_unknown_legacy_options() {
    let error = parse(&["redlink", "-unknown"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::UnknownArgument);
}

#[test]
fn inspection_requires_an_iwad() {
    let error = parse(&["redlink", "--inspect-iwad"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::MissingRequiredArgument);
}

#[test]
fn inspection_rejects_unrelated_launch_options() {
    let error = parse(&[
        "redlink",
        "--iwad",
        "doom2.wad",
        "--inspect-iwad",
        "--file",
        "mod.wad",
    ])
    .unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
}

#[test]
fn resource_report_contains_mounted_iwad_entries() {
    let mut bytes = b"IWAD".to_vec();
    bytes.extend_from_slice(&1_i32.to_le_bytes());
    bytes.extend_from_slice(&15_i32.to_le_bytes());
    bytes.extend_from_slice(b"abc");
    bytes.extend_from_slice(&12_i32.to_le_bytes());
    bytes.extend_from_slice(&3_i32.to_le_bytes());
    bytes.extend_from_slice(b"PLAYPAL\0");

    let mut resources = ResourceStore::new();
    let mount = resources.mount_wad_bytes("memory.wad", bytes).unwrap();
    let mut output = Vec::new();
    write_resource_report(&resources, mount, &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();

    assert!(report.contains("kind\tIwad"));
    assert!(report.contains("entries\t1"));
    assert!(report.contains("0\tGlobal\t\"PLAYPAL\"\t\"PLAYPAL\"\t3"));
}

#[test]
fn startup_image_uses_the_resolved_palette_and_title_picture() {
    let mut playpal = vec![0; 768];
    playpal[15..18].copy_from_slice(&[12, 34, 56]);
    let picture = [
        1, 0, // width
        1, 0, // height
        0, 0, // left offset
        0, 0, // top offset
        12, 0, 0, 0, // column offset
        0, 1, 0, 5, 0, 0xFF, // one pixel, then terminator
    ];
    let bytes = test_wad(&[("PLAYPAL", &playpal), ("TITLEPIC", &picture)]);
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("test.wad", bytes).unwrap();

    let image = decode_startup_image(&resources).unwrap();
    assert_eq!((image.width, image.height), (1, 1));
    assert_eq!(image.pixels, [12, 34, 56, 255]);
}

fn test_wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = b"IWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    let directory_offset =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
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
