//! Goes through the lump and reports what is wrong with it.

use std::collections::BTreeSet;

use redlink_definitions::LumpName;
use serde_json::Value;

use super::StatusBarFont;
use crate::json_lump::{JsonLump, Object, Step, name};
use crate::translations::long_table_name;

/// Reads a lump and remembers where in it that is.
pub(super) struct Reader<'a> {
    lump: &'a JsonLump,
    /// The way from the data to what is being read.
    pub(super) place: Vec<Step<'a>>,
    pub(super) number_fonts: Vec<StatusBarFont>,
    pub(super) hud_fonts: Vec<StatusBarFont>,
    pub(super) problems: Vec<String>,
    /// The fields without a meaning that are reported already, each with what
    /// it is in.
    unknown: BTreeSet<(&'a str, &'a str)>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(lump: &'a JsonLump) -> Self {
        Self {
            lump,
            place: Vec::new(),
            number_fonts: Vec::new(),
            hud_fonts: Vec::new(),
            problems: Vec::new(),
            unknown: BTreeSet::new(),
        }
    }

    pub(super) fn report(&mut self, problem: &str) {
        let line = self.lump.line_at(&self.place);
        self.problems.push(format!("line {line}: {problem}"));
    }

    /// Reports the first of each field that has no meaning in a `kind` of
    /// thing.
    pub(super) fn check_fields(
        &mut self,
        kind: &'a str,
        fields: &'a Object,
        known: &[&str],
    ) {
        for key in fields.keys() {
            if !known.contains(&key.as_str())
                && self.unknown.insert((kind, key))
            {
                self.place.push(Step::Key(key));
                self.report(&format!("`{key}` is not supported"));
                self.place.pop();
            }
        }
    }

    /// The items of the list `key` that `read` can read; `what` one of them is
    /// goes into the reports about the others.
    pub(super) fn list<T>(
        &mut self,
        fields: &'a Object,
        key: &'static str,
        what: &str,
        mut read: impl FnMut(&mut Self, &'a Object) -> Result<T, String>,
    ) -> Vec<T> {
        self.place.push(Step::Key(key));
        let list = match fields.get(key) {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(list)) => list,
            Some(_) => {
                self.report(&format!("`{key}` needs a list"));
                &[]
            }
        };
        let mut items = Vec::new();
        for (index, item) in list.iter().enumerate() {
            self.place.push(Step::Item(index));
            let read = item
                .as_object()
                .ok_or_else(|| "it needs fields".to_owned())
                .and_then(|item| read(self, item));
            match read {
                Ok(item) => items.push(item),
                Err(problem) => {
                    self.report(&format!("{what} is left out: {problem}"));
                }
            }
            self.place.pop();
        }
        self.place.pop();
        items
    }
}

/// The whole number in the field `key`, or 0 without the field.
pub(super) fn integer(fields: &Object, key: &str) -> Result<i32, String> {
    let integer = match fields.get(key) {
        None | Some(Value::Null) => Some(0),
        Some(value) => value.as_i64().and_then(|it| i32::try_from(it).ok()),
    };
    integer.ok_or_else(|| format!("`{key}` needs a whole number"))
}

/// The switch in the field `key`, which is off without the field.
pub(super) fn flag(fields: &Object, key: &str) -> Result<bool, String> {
    match fields.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| format!("`{key}` needs true or false")),
    }
}

/// The lump that the field `key` names, if any.
pub(super) fn optional_name(
    fields: &Object,
    key: &str,
) -> Result<Option<LumpName>, String> {
    match fields.get(key).map(|it| it.as_str().map(str::trim)) {
        None | Some(Some("")) => Ok(None),
        Some(None) if fields.get(key).is_some_and(Value::is_null) => Ok(None),
        Some(text) => match text.and_then(long_table_name) {
            Some(name) => Ok(Some(name)),
            None => name(fields, key).map(Some),
        },
    }
}
