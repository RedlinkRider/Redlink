use redlink_render::{AdapterProbe, AdapterReport};
use redlink_resources::ResourceStore;

use super::*;

#[path = "../../engine/tests/support/room.rs"]
#[expect(dead_code, reason = "the room also serves tests that need a player")]
pub(crate) mod room;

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

#[test]
fn a_view_point_is_typed_or_pasted_from_idmypos() {
    let typed: ViewPoint = "1056,-3616".parse().unwrap();
    assert_eq!(
        (typed.x, typed.y, typed.z, typed.angle_degrees),
        (1056.0, -3616.0, None, None)
    );
    let raised: ViewPoint = "-32, 635, 120.5".parse().unwrap();
    assert_eq!(raised.z, Some(120.5));

    let pasted: ViewPoint =
        "ang=0x40000000;x,y=(0x4200000,0xf1e00000)".parse().unwrap();
    assert_eq!((pasted.x, pasted.y), (1056.0, -3616.0));
    assert_eq!(pasted.angle_degrees, Some(90.0));
    let flying: ViewPoint =
        "X,Y,Z=(26.3,-5302.4,-2300.0) ANG=356.4".parse().unwrap();
    assert_eq!(
        (flying.x, flying.y, flying.z, flying.angle_degrees),
        (26.3, -5302.4, Some(-2300.0), Some(356.4))
    );

    for wrong in
        ["1056", "1,2,3,4", "a,b", "ang=0x1;x,y=(0x2)", "x,y,z=(1,2) ang=3"]
    {
        assert!(wrong.parse::<ViewPoint>().is_err(), "{wrong}");
    }
}

#[test]
fn a_snapshot_size_is_width_by_height() {
    assert_eq!("640x480".parse(), Ok(SnapshotSize { width: 640, height: 480 }));
    assert_eq!(SnapshotSize::default().to_string(), "1280x720");
    assert!("0x480".parse::<SnapshotSize>().is_err());
    assert!("640".parse::<SnapshotSize>().is_err());
}
