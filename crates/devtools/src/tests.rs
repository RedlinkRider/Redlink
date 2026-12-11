use redlink_render::{AdapterProbe, AdapterReport};
use redlink_resources::ResourceStore;

use super::*;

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
    assert!(report.contains("profile\tunknown"));
    assert!(report.contains("entries\t1"));
    assert!(report.contains("0\tGlobal\t\"PLAYPAL\"\t\"PLAYPAL\"\t3"));
}

fn adapter(name: &str) -> AdapterReport {
    AdapterReport {
        name: name.to_owned(),
        backend: "vulkan".to_owned(),
        device_type: "discrete GPU".to_owned(),
        driver: String::new(),
        driver_info: "1.2".to_owned(),
        vendor_id: 0x10de,
        device_id: 0x2684,
    }
}

#[test]
fn gpu_report_lists_adapters_and_the_automatic_choice() {
    let probe = AdapterProbe {
        adapters: vec![adapter("First"), adapter("Second")],
        selected: Some(1),
    };
    let mut output = Vec::new();
    write_gpu_report(&probe, Some("vulkan"), &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(report.starts_with("Graphics adapters (WGPU_BACKEND=vulkan):\n"));
    assert!(report.contains(
        "  [0] First (discrete GPU) via vulkan; driver unknown 1.2; \
         vendor 0x10de, device 0x2684\n"
    ));
    assert!(report.contains("Automatic selection: [1]\n"));
}

#[test]
fn gpu_report_states_when_nothing_is_usable() {
    let mut output = Vec::new();
    write_gpu_report(&AdapterProbe::default(), None, &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(report.contains("WGPU_BACKEND=unset"));
    assert!(report.contains("  none found\n"));
    assert!(report.contains("Automatic selection: no usable adapter\n"));
}
