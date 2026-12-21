//! Written records of what a screen draws, for tests that compare them with
//! the files in `src/testdata`.

use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::LumpName;
use std::fmt::Write as _;

use super::{ScreenPicture, ScreenPictures};

/// Pictures of `names` with made-up sizes and offsets, a font, and the names
/// to write their images as.
pub(crate) struct Fixture {
    pub(crate) pictures: ScreenPictures,
    names: Vec<String>,
}

impl Fixture {
    /// With `names` empty only the font is there, so pages fall back to text.
    pub(crate) fn new(names: impl IntoIterator<Item = String>) -> Self {
        let font = (b'!'..=b'~').map(|code| format!("STCFN{code:03}"));
        let mut recorded: Vec<String> = Vec::new();
        for name in font.chain(names) {
            if !recorded.contains(&name) {
                recorded.push(name);
            }
        }
        let pictures: Vec<_> = recorded
            .iter()
            .zip(0_u16..)
            .map(|(name, index)| {
                let picture = if name.starts_with("STCFN") {
                    picture(index, 4 + index % 5, 7, [0, 0])
                } else if name.starts_with("HELP") {
                    picture(index, 320, 200, [0, 0])
                } else if name.starts_with("FLOOR") {
                    picture(index, 64, 64, [0, 0])
                } else {
                    let offset = i16::try_from(index % 3).unwrap();
                    picture(
                        index,
                        8 + index % 11,
                        9 + index % 7,
                        [offset, -offset],
                    )
                };
                (LumpName::parse(name).unwrap(), picture)
            })
            .collect();
        let border = pictures
            .iter()
            .find(|(name, _)| name.as_str().starts_with("FLOOR"))
            .map(|(_, picture)| picture.image);
        Self {
            pictures: ScreenPictures::new(pictures, border),
            names: recorded,
        }
    }

    /// Writes `sprites` under `title`: a line of text as its characters,
    /// with the left edges of its first and last ones, and any other picture
    /// by name. A run of one picture is one line.
    pub(crate) fn write(
        &self,
        output: &mut String,
        title: &str,
        sprites: &[ScreenSprite],
    ) {
        writeln!(output, "== {title}").unwrap();
        for run in sprites.chunk_by(|a, b| self.same_run(a, b)) {
            let [first, .., last] = run else {
                self.write_run(output, run, &run[0], &run[0]);
                continue;
            };
            self.write_run(output, run, first, last);
        }
    }

    fn same_run(&self, a: &ScreenSprite, b: &ScreenSprite) -> bool {
        let alike =
            a.scale == b.scale && a.shade == b.shade && a.framed == b.framed;
        let text = self.character(a).is_some() && self.character(b).is_some();
        alike
            && if text {
                a.position[1] == b.position[1] && a.position[0] < b.position[0]
            } else {
                a.image == b.image
            }
    }

    fn write_run(
        &self,
        output: &mut String,
        run: &[ScreenSprite],
        first: &ScreenSprite,
        last: &ScreenSprite,
    ) {
        let text: Option<String> =
            run.iter().map(|sprite| self.character(sprite)).collect();
        match text {
            Some(text) => write!(output, "\"{text}\"").unwrap(),
            None => {
                let name = self.names.get(first.image as usize).unwrap();
                write!(output, "{name}").unwrap();
                if run.len() > 1 {
                    write!(output, " x{}", run.len()).unwrap();
                }
            }
        }
        write!(output, " {} {}", first.position[0], first.position[1]).unwrap();
        if run.len() > 1 {
            write!(output, " to {} {}", last.position[0], last.position[1])
                .unwrap();
        }
        if first.scale != [1.0, 1.0] {
            write!(output, " scale {} {}", first.scale[0], first.scale[1])
                .unwrap();
        }
        if first.shade != ScreenShade::Plain {
            write!(output, " {:?}", first.shade).unwrap();
        }
        if first.framed {
            write!(output, " framed").unwrap();
        }
        writeln!(output).unwrap();
    }

    fn character(&self, sprite: &ScreenSprite) -> Option<char> {
        let name = self.names.get(sprite.image as usize)?;
        let code: u8 = name.strip_prefix("STCFN")?.parse().ok()?;
        Some(char::from(code))
    }
}

fn picture(
    index: u16,
    width: u16,
    height: u16,
    offset: [i16; 2],
) -> ScreenPicture {
    ScreenPicture { image: u32::from(index), width, height, offset }
}

/// Compares `actual` with the `expected` record of `file` in `src/testdata`.
/// When a page changes on purpose, run the test with `REDLINK_RECORD` set to
/// write the file again, and read its difference.
pub(crate) fn assert_recorded(file: &str, expected: &str, actual: &str) {
    if std::env::var_os("REDLINK_RECORD").is_some() {
        let path =
            format!("{}/src/testdata/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(path, actual).unwrap();
        return;
    }
    let mut page = "";
    for (expected, actual) in expected.lines().zip(actual.lines()) {
        if actual.starts_with("==") {
            page = actual;
        }
        assert_eq!(actual, expected, "{file}: {page}");
    }
    assert_eq!(actual.lines().count(), expected.lines().count(), "{file}");
}
