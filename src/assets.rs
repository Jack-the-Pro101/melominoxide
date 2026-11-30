use crate::songs;

// Discord application ID
pub const CLIENT_ID: &str = "1350909681681436692";

// My own assets
pub const ASSET_MINECRAFT: &str = "mclogo";

// Soundtrack assets
pub const ASSET_ALBUM_ALPHA: &str = "vol_alpha";
pub const ASSET_ALBUM_BETA: &str = "vol_beta";
pub const ASSET_ALBUM_AQUATIC: &str = "vol_c418_aquatic";
pub const ASSET_ALBUM_NETHER: &str = "vol_nether";
pub const ASSET_ALBUM_CAVES: &str = "vol_caves";
pub const ASSET_ALBUM_WILD: &str = "vol_wild";
pub const ASSET_ALBUM_TRAILS: &str = "vol_trails";
pub const ASSET_ALBUM_TRICKY: &str = "vol_tricky";
pub const ASSET_ALBUM_CHASE: &str = "vol_chase";
pub const ASSET_ALBUM_CUBED: &str = "vol_cubed";

/// Map album to its Discord Rich Presence asset names.
/// WARNING: `small_image` can be "" (empty) if no small image is desired,
/// CHECK FOR THIS BEFORE USING OR DISCORD PRESENCE WILL HANG!
/// Returns (large_image, small_image)
pub fn album_to_asset(album: &String) -> (&'static str, &'static str) {
    if is_aquatic_album(album) {
        return (ASSET_ALBUM_AQUATIC, ASSET_MINECRAFT);
    }

    let large_image = match album.as_str() {
        "Minecraft - Volume Alpha" => ASSET_ALBUM_ALPHA,
        "Minecraft - Volume Beta" => ASSET_ALBUM_BETA,
        "Minecraft: Nether Update (Original Game Soundtrack)" => ASSET_ALBUM_NETHER,
        "Minecraft: Caves & Cliffs (Original Game Soundtrack)" => ASSET_ALBUM_CAVES,
        "Minecraft: The Wild Update (Original Game Soundtrack)" => ASSET_ALBUM_WILD,
        "Minecraft: Trails & Tales (Original Game Soundtrack)" => ASSET_ALBUM_TRAILS,
        "Minecraft: Tricky Trials (Original Game Soundtrack)" => ASSET_ALBUM_TRICKY,
        "Minecraft: Chase the Skies (Original Game Soundtrack)" => ASSET_ALBUM_CHASE,
        "Minecraft: Chaos Cubed (Original Game Soundtrack)" => ASSET_ALBUM_CUBED,
        _ => ASSET_MINECRAFT,
    };

    (
        large_image,
        match large_image {
            ASSET_MINECRAFT => "",
            _ => ASSET_MINECRAFT,
        },
    )
}

fn is_aquatic_album(album: &String) -> bool {
    match album.as_str() {
        "Axolotl" | "Dragon Fish" | "Shuniji" => true,
        _ => false,
    }
}

pub fn special_case_aquatic(f: &String) -> String {
    match is_aquatic_album(f) {
        true => "Minecraft: Update Aquatic *(Not a real album)*".to_string(),
        false => f.clone(),
    }
}

pub fn dimension_to_string(dimension: &songs::Dimension) -> &'static str {
    match dimension {
        songs::Dimension::Overworld => "Overworld music",
        songs::Dimension::Nether => "Nether music",
        songs::Dimension::End => "End music",
        songs::Dimension::Disc => "Music disc",
        songs::Dimension::Minecraft => "Minecraft music",
    }
}
