//! Fallback display titles for classic map title keys.
//!
//! Built-in classic map titles sourced from id Software's released Doom
//! engine strings (linuxdoom-1.10/d_englsh.h HUSTR_* entries):
//! https://github.com/id-Software/DOOM/blob/master/linuxdoom-1.10/d_englsh.h
//! Values omit the source’s level-number prefix.

const TITLES: &[(&str, &str)] = &[
    ("HUSTR_E1M1", "Hangar"),
    ("HUSTR_E1M2", "Nuclear Plant"),
    ("HUSTR_E1M3", "Toxin Refinery"),
    ("HUSTR_E1M4", "Command Control"),
    ("HUSTR_E1M5", "Phobos Lab"),
    ("HUSTR_E1M6", "Central Processing"),
    ("HUSTR_E1M7", "Computer Station"),
    ("HUSTR_E1M8", "Phobos Anomaly"),
    ("HUSTR_E1M9", "Military Base"),
    ("HUSTR_E2M1", "Deimos Anomaly"),
    ("HUSTR_E2M2", "Containment Area"),
    ("HUSTR_E2M3", "Refinery"),
    ("HUSTR_E2M4", "Deimos Lab"),
    ("HUSTR_E2M5", "Command Center"),
    ("HUSTR_E2M6", "Halls of the Damned"),
    ("HUSTR_E2M7", "Spawning Vats"),
    ("HUSTR_E2M8", "Tower of Babel"),
    ("HUSTR_E2M9", "Fortress of Mystery"),
    ("HUSTR_E3M1", "Hell Keep"),
    ("HUSTR_E3M2", "Slough of Despair"),
    ("HUSTR_E3M3", "Pandemonium"),
    ("HUSTR_E3M4", "House of Pain"),
    ("HUSTR_E3M5", "Unholy Cathedral"),
    ("HUSTR_E3M6", "Mt. Erebus"),
    ("HUSTR_E3M7", "Limbo"),
    ("HUSTR_E3M8", "Dis"),
    ("HUSTR_E3M9", "Warrens"),
    ("HUSTR_E4M1", "Hell Beneath"),
    ("HUSTR_E4M2", "Perfect Hatred"),
    ("HUSTR_E4M3", "Sever the Wicked"),
    ("HUSTR_E4M4", "Unruly Evil"),
    ("HUSTR_E4M5", "They Will Repent"),
    ("HUSTR_E4M6", "Against Thee Wickedly"),
    ("HUSTR_E4M7", "And Hell Followed"),
    ("HUSTR_E4M8", "Unto the Cruel"),
    ("HUSTR_E4M9", "Fear"),
    ("HUSTR_1", "Entryway"),
    ("HUSTR_2", "Underhalls"),
    ("HUSTR_3", "The Gantlet"),
    ("HUSTR_4", "The Focus"),
    ("HUSTR_5", "The Waste Tunnels"),
    ("HUSTR_6", "The Crusher"),
    ("HUSTR_7", "Dead Simple"),
    ("HUSTR_8", "Tricks and Traps"),
    ("HUSTR_9", "The Pit"),
    ("HUSTR_10", "Refueling Base"),
    ("HUSTR_11", "'O' of Destruction!"),
    ("HUSTR_12", "The Factory"),
    ("HUSTR_13", "Downtown"),
    ("HUSTR_14", "The Inmost Dens"),
    ("HUSTR_15", "Industrial Zone"),
    ("HUSTR_16", "Suburbs"),
    ("HUSTR_17", "Tenements"),
    ("HUSTR_18", "The Courtyard"),
    ("HUSTR_19", "The Citadel"),
    ("HUSTR_20", "Gotcha!"),
    ("HUSTR_21", "Nirvana"),
    ("HUSTR_22", "The Catacombs"),
    ("HUSTR_23", "Barrels o' Fun"),
    ("HUSTR_24", "The Chasm"),
    ("HUSTR_25", "Bloodfalls"),
    ("HUSTR_26", "The Abandoned Mines"),
    ("HUSTR_27", "Monster Condo"),
    ("HUSTR_28", "The Spirit World"),
    ("HUSTR_29", "The Living End"),
    ("HUSTR_30", "Icon of Sin"),
    ("HUSTR_31", "Wolfenstein"),
    ("HUSTR_32", "Grosse"),
];

/// Returns the built-in display title for a classic title key.
#[must_use]
pub fn classic_map_title(key: &str) -> Option<&'static str> {
    TITLES.iter().find_map(|&(candidate, title)| {
        candidate.eq_ignore_ascii_case(key).then_some(title)
    })
}
