//! The title pages that a WAD lists in its `DEMOLOOP` lump. Follows the ID24
//! specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::LumpName;
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{JsonLump, JsonLumpError, Object, name, number, tics};
use crate::{Namespace, ResourceStore};

#[cfg(test)]
mod tests;

/// A page of the title screen that a WAD lists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DemoLoopPage {
    /// The picture.
    pub picture: LumpName,
    /// The song that starts with the page and plays once. Without one, what
    /// plays goes on.
    pub song: Option<LumpName>,
    /// How long it shows, at least 1.
    pub tics: u32,
    /// Whether it melts into the next page.
    pub melts: bool,
}

impl ResourceStore {
    /// The title pages of the last mounted `DEMOLOOP` lump that have a
    /// picture; none without such a lump. The recorded demos among them are
    /// left out, as Redlink plays none. The first call after a mount logs what
    /// the lump gets wrong.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// assert!(ResourceStore::new().demo_loop().is_empty());
    /// ```
    #[must_use]
    pub fn demo_loop(&self) -> &[DemoLoopPage] {
        self.demo_loop.get_or_init(|| {
            LumpName::parse("DEMOLOOP")
                .ok()
                .and_then(|name| self.find(Namespace::Global, name))
                .and_then(|lump| Some((lump, self.bytes(lump).ok()?)))
                .map(|(lump, bytes)| {
                    let source = self.mount_source(lump.mount());
                    self.read_demo_loop(source.unwrap_or_default(), bytes)
                })
                .unwrap_or_default()
        })
    }

    fn read_demo_loop(&self, source: &str, lump: &[u8]) -> Vec<DemoLoopPage> {
        let (mut pages, problems) = match read(lump) {
            Ok(read) => read,
            Err(error) => {
                warn!(source, "ignoring a DEMOLOOP lump: {error}");
                return Vec::new();
            }
        };
        for problem in problems {
            warn!(source, "DEMOLOOP: {problem}");
        }
        pages.retain(|page| {
            let exists = [Namespace::Global, Namespace::Patches]
                .into_iter()
                .any(|it| self.find(it, page.picture).is_some());
            if !exists {
                warn!(source, "DEMOLOOP: there is no picture {}", page.picture);
            }
            exists
        });
        pages
    }
}

/// The pages of a lump, and what is wrong with it.
fn read(
    lump: &[u8],
) -> Result<(Vec<DemoLoopPage>, Vec<String>), JsonLumpError> {
    let lump = JsonLump::read(lump, "demoloop", [1, 0, 0])?;
    let mut problems = Vec::new();
    for key in lump.data.keys() {
        if !matches!(key.as_str(), "entries" | "comment") {
            let line = lump.line_of(key);
            problems.push(format!("line {line}: `{key}` is not supported"));
        }
    }
    let list = lump.data.get("entries").and_then(Value::as_array);
    if list.is_none_or(Vec::is_empty) {
        let line = lump.line_of("entries");
        problems.push(format!("line {line}: `entries` needs a list"));
    }
    let mut pages = Vec::new();
    for (index, entry) in list.into_iter().flatten().enumerate() {
        match page(entry) {
            Ok(page) => pages.extend(page),
            Err(problem) => {
                let line = lump.line_of_item("entries", index);
                problems.push(format!(
                    "line {line}: a page is left out: {problem}"
                ));
            }
        }
    }
    Ok((pages, problems))
}

/// The page of an entry; `None` for a recorded demo.
fn page(entry: &Value) -> Result<Option<DemoLoopPage>, String> {
    let entry: &Object = entry.as_object().ok_or("it needs fields")?;
    match entry.get("type").and_then(Value::as_u64) {
        Some(0) => {}
        Some(1) => return Ok(None),
        _ => return Err("`type` needs to be 0 or 1".to_owned()),
    }
    let song = match entry.get("secondarylump") {
        None | Some(Value::Null) => None,
        Some(value) if value.as_str() == Some("") => None,
        Some(_) => Some(name(entry, "secondarylump")?),
    };
    let melts = match entry.get("outrowipe").and_then(Value::as_u64) {
        Some(0) => false,
        Some(1) => true,
        _ => return Err("`outrowipe` needs to be 0 or 1".to_owned()),
    };
    Ok(Some(DemoLoopPage {
        picture: name(entry, "primarylump")?,
        song,
        tics: tics(number(entry, "duration")?),
        melts,
    }))
}
