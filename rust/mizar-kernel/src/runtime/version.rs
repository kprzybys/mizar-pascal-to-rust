// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! base/pcmizver.pas: the version of the Mizar system.

pub const PC_MIZAR_RELEASE_NBR: i32 = 8;
pub const PC_MIZAR_VERSION_NBR: i32 = 2;
pub const PC_MIZAR_VARIANT_NBR: i32 = 1;
pub const CURRENT_YEAR: i32 = 2025;

/// Copyright
pub fn copyright() -> String {
    format!("Copyright (c) 1990-{CURRENT_YEAR} Association of Mizar Users")
}

/// VersionStr: "8.2.01" (the variant with two digits)
pub fn version_str() -> String {
    format!("{PC_MIZAR_RELEASE_NBR}.{PC_MIZAR_VERSION_NBR}.{PC_MIZAR_VARIANT_NBR:02}")
}

/// PlatformNameStr of the Linux FPC build, which the Rust programs keep
pub fn platform_name_str() -> &'static str {
    "Linux/FPC"
}

/// PCMizarVersionStr
pub fn pc_mizar_version_str() -> String {
    format!("Mizar Ver. {}", version_str())
}

#[cfg(test)]
mod tests {
    #[test]
    fn strings() {
        assert_eq!(super::pc_mizar_version_str(), "Mizar Ver. 8.2.01");
        assert_eq!(
            super::copyright(),
            "Copyright (c) 1990-2025 Association of Mizar Users"
        );
    }
}
