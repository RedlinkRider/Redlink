//! Load a map from an IWAD and count its sectors.
//!
//! `cargo run -p redlink-samples --example read_map -- DOOM1.WAD E1M1`

use std::error::Error;

use redlink_resources::{LumpName, ResourceStore};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "Usage: read_map IWAD MAP";
    let iwad = args.next().ok_or(usage)?;
    let map_name = args.next().ok_or(usage)?;

    let add_ons: [&str; 0] = [];
    let (resources, _) = ResourceStore::mount_game(&iwad, &add_ons)?;
    let marker = LumpName::parse(&map_name)?;
    let map_id = resources.find_map(marker).ok_or("Map not found in IWAD")?;
    let map = resources.decode_map(map_id)?;

    println!("{map_name}: {} sectors", map.sectors().len());
    Ok(())
}
