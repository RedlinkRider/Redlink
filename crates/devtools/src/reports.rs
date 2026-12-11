//! Reports on the mounted WADs and the graphics adapters.

use std::io::Write;

use redlink_render::AdapterProbe;
use redlink_resources::{MountId, ResourceStore};

use crate::DevToolError;

/// Writes the adapters a headless probe finds and the automatic choice.
pub fn write_gpu_report(
    probe: &AdapterProbe,
    backends: Option<&str>,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    writeln!(
        output,
        "Graphics adapters (WGPU_BACKEND={}):",
        backends.unwrap_or("unset")
    )?;
    if probe.adapters.is_empty() {
        writeln!(output, "  none found")?;
    }
    for (index, adapter) in probe.adapters.iter().enumerate() {
        writeln!(output, "  [{index}] {adapter}")?;
    }
    match probe.selected {
        Some(index) => writeln!(output, "Automatic selection: [{index}]")?,
        None => writeln!(output, "Automatic selection: no usable adapter")?,
    }
    writeln!(
        output,
        "A window surface can narrow the choice; the game logs its adapter."
    )?;
    Ok(())
}

/// Writes the directory of the WAD mounted as `mount`.
pub fn write_resource_report(
    resources: &ResourceStore,
    mount: MountId,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let source = resources
        .mount_source(mount)
        .ok_or(DevToolError::MountedIwadUnavailable)?;
    let kind = resources
        .mount_kind(mount)
        .ok_or(DevToolError::MountedIwadUnavailable)?;
    let entries = resources
        .mount_entries(mount)
        .ok_or(DevToolError::MountedIwadUnavailable)?;
    let entry_count = entries.len();

    writeln!(output, "Redlink IWAD resource report")?;
    writeln!(output, "source\t{source:?}")?;
    writeln!(output, "kind\t{kind:?}")?;
    if let Some(profile) = resources.iwad_profile(mount) {
        writeln!(output, "profile\t{}\t{}", profile.id, profile.display_name)?;
    } else {
        writeln!(output, "profile\tunknown")?;
    }
    writeln!(output, "entries\t{entry_count}")?;
    writeln!(output, "index\tnamespace\tname\toriginal_name\tbytes")?;

    for id in entries {
        let entry = id.entry();
        let info = resources
            .info(id)
            .ok_or(DevToolError::ResourceMetadataUnavailable(entry))?;
        let original_name = resources
            .original_name(id)
            .ok_or(DevToolError::ResourceMetadataUnavailable(entry))?;
        writeln!(
            output,
            "{}\t{:?}\t{:?}\t{:?}\t{}",
            entry,
            info.namespace,
            info.name.as_str(),
            original_name,
            info.length
        )?;
    }
    Ok(())
}
