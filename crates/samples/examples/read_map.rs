//! Load a map from an IWAD and count its sectors.
//!
//! `cargo run -p redlink-samples --example read_map -- DOOM1.WAD E1M1`

// Error lets main return errors from different operations. Each ? passes a failure back to the caller.
use std::error::Error;

// ResourceStore opens and indexes WADs. LumpName represents a name in a WAD directory.
use redlink_resources::{LumpName, ResourceStore};

fn main() -> Result<(), Box<dyn Error>> {
    // Skip the program name. Each next() reads one argument; ok_or reports the usage if it is missing.
    let mut args = std::env::args().skip(1);
    let usage = "Usage: read_map IWAD MAP";
    let iwad = args.next().ok_or(usage)?;
    let map_name = args.next().ok_or(usage)?;

    // Mount the base game (IWAD) with an empty list of add-on files.
    // The second return value identifies the game edition; this example only needs the resources.
    let add_ons: [&str; 0] = [];
    let (resources, _iwad_profile) =
        ResourceStore::mount_game(&iwad, &add_ons)?;

    // A map starts at a named marker in the WAD, such as E1M1.
    let marker = LumpName::parse(&map_name)?;
    // Look up the marker to get the resource ID. A valid name can still be absent from this WAD.
    let map_id = resources
        .find_map(marker)
        .ok_or_else(|| format!("Map {map_name} not found in {iwad}"))?;
    // Decode the map data associated with that ID so we can inspect its geometry.
    let map = resources.decode_map(map_id)?;

    // A sector describes an area with its own floor, ceiling and light level.
    println!("{map_name}: {} sectors", map.sectors().len());
    Ok(())
}
