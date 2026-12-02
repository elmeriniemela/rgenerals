//! HeightMapRenderObjClass's terrain noise selection and TerrainTextureClasses.
use crate::{
    Result,
    data::{Catalog, Value},
    texture::{self, Texture},
    vfs::VirtualFileSystem,
};

fn enabled(catalog: &Catalog, field: &str) -> bool {
    catalog
        .of_kind("GameData")
        .flat_map(|b| &b.fields)
        .filter(|e| e.token == field)
        .last()
        .is_some_and(|e| matches!(e.value, Value::Bool(true)))
}

fn clouds_enabled(catalog: &Catalog, time_of_day: Option<i32>) -> bool {
    // HeightMapRenderObjClass suppresses clouds at TIME_OF_DAY_NIGHT (4),
    // independently of the macro-noise shader selection.
    enabled(catalog, "UseCloudMap") && time_of_day != Some(4)
}

fn filtering(catalog: &Catalog) -> super::tiles::Filtering {
    super::tiles::Filtering {
        bilinear: enabled(catalog, "BilinearTerrainTex"),
        trilinear: enabled(catalog, "TrilinearTerrainTex"),
    }
}

pub(super) struct Layers {
    pub macro_noise: Option<Texture>,
    pub clouds: Option<Texture>,
    pub filtering: super::tiles::Filtering,
    /// GlobalData `AdjustCliffTextures`, false until GameData sets it.
    pub adjust_cliffs: bool,
}

pub(super) fn load(vfs: &VirtualFileSystem, time_of_day: Option<i32>) -> Result<Layers> {
    let mut catalog = Catalog::empty();
    // GlobalData starts false. Apply the default and then the stock INI, as in
    // GameEngine::init; host-dependent graphics presets/preferences are not read.
    for path in ["data/ini/default/gamedata.ini", "data/ini/gamedata.ini"] {
        if vfs.source(path).is_ok() {
            catalog.load_file(&vfs.read(path)?, path)?;
        }
    }
    let macro_noise = if enabled(&catalog, "UseLightMap") {
        // Empty m_macroTextureName selects this filename in the original ctor.
        Some(texture::load_mipmapped(vfs, "TSNoiseUrb.tga")?)
    } else {
        None
    };
    let clouds = if clouds_enabled(&catalog, time_of_day) {
        Some(texture::load_mipmapped(vfs, "TSCloudMed.tga")?)
    } else {
        None
    };
    Ok(Layers {
        macro_noise,
        clouds,
        filtering: filtering(&catalog),
        adjust_cliffs: enabled(&catalog, "AdjustCliffTextures"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic INIs: GlobalData initializes both switches false and applies
    /// later field overrides independently, including partial GameData blocks.
    #[test]
    fn terrain_filters_follow_independent_gamedata_overrides() {
        use super::super::tiles::Filtering;
        let mut catalog = Catalog::empty();
        assert_eq!(filtering(&catalog), Filtering::default());
        catalog
            .load_file(b"GameData\n BilinearTerrainTex = Yes\nEnd\n", "default.ini")
            .unwrap();
        assert_eq!(
            filtering(&catalog),
            Filtering {
                bilinear: true,
                trilinear: false
            }
        );
        catalog
            .load_file(b"GameData\n TrilinearTerrainTex = Yes\nEnd\n", "stock.ini")
            .unwrap();
        assert_eq!(
            filtering(&catalog),
            Filtering {
                bilinear: true,
                trilinear: true
            }
        );
        catalog
            .load_file(
                b"GameData\n BilinearTerrainTex = No\n UseCloudMap = Yes\nEnd\n",
                "override.ini",
            )
            .unwrap();
        assert_eq!(
            filtering(&catalog),
            Filtering {
                bilinear: false,
                trilinear: true
            }
        );
        catalog
            .load_file(b"GameData\n TrilinearTerrainTex = No\nEnd\n", "last.ini")
            .unwrap();
        assert_eq!(filtering(&catalog), Filtering::default());
    }

    /// Synthetic definitions, source-derived GlobalData default/overwrite rules.
    #[test]
    fn ground_lighting_follows_last_gamedata_setting() {
        let mut catalog = Catalog::empty();
        assert!(!enabled(&catalog, "UseLightMap"));
        catalog
            .load_file(b"GameData\n UseLightMap = Yes\nEnd\n", "default.ini")
            .unwrap();
        assert!(enabled(&catalog, "UseLightMap"));
        catalog
            .load_file(b"GameData\n UseCloudMap = No\nEnd\n", "clouds.ini")
            .unwrap();
        assert!(
            enabled(&catalog, "UseLightMap"),
            "ground noise does not depend on clouds"
        );
        catalog
            .load_file(b"GameData\n UseLightMap = No\nEnd\n", "override.ini")
            .unwrap();
        assert!(!enabled(&catalog, "UseLightMap"));
    }

    /// Synthetic INIs, source-derived GameData and HeightMap shader-selection rules.
    #[test]
    fn clouds_follow_gamedata_overrides_and_night_suppression() {
        let mut catalog = Catalog::empty();
        assert!(!clouds_enabled(&catalog, None));
        catalog
            .load_file(b"GameData\n UseCloudMap = Yes\nEnd\n", "default.ini")
            .unwrap();
        for time in [None, Some(1), Some(2), Some(3)] {
            assert!(clouds_enabled(&catalog, time));
        }
        assert!(!clouds_enabled(&catalog, Some(4)));
        catalog
            .load_file(b"GameData\n UseLightMap = No\nEnd\n", "lighting.ini")
            .unwrap();
        assert!(clouds_enabled(&catalog, Some(1)));
        catalog
            .load_file(b"GameData\n UseCloudMap = No\nEnd\n", "override.ini")
            .unwrap();
        assert!(!clouds_enabled(&catalog, Some(1)));
    }

    /// Local integration: the installed ground-lighting texture uses the regular
    /// compressed texture loader, dropping its two smallest stored mip levels.
    #[test]
    fn stock_macro_noise_retains_dds_mips() {
        let Some(path) = crate::profile::local() else {
            return;
        };
        let profile = crate::profile::Profile::load(&path).unwrap();
        let vfs = VirtualFileSystem::mount(&profile).unwrap();
        let noise = load(&vfs, None)
            .unwrap()
            .macro_noise
            .expect("stock UseLightMap is Yes");
        assert_eq!(noise.path, "art/textures/tsnoiseurb.dds");
        assert_eq!(
            noise.sha256,
            Some(texture::hash(&vfs.read(&noise.path).unwrap()))
        );
        let image = &noise.image;
        assert_eq!((image.width, image.height), (256, 256));
        assert_eq!(image.stored_mip_count, 9);
        assert_eq!(image.decoded_mip_count, 7);
        assert_eq!(image.lower_mips.len(), 6);
        for (level, pixels) in std::iter::once(&image.rgba)
            .chain(&image.lower_mips)
            .enumerate()
        {
            let side = 256 >> level;
            assert_eq!(pixels.len(), side * side * 4);
            assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[..3] != [255; 3]));
        }
    }

    /// Local integration: the stock cloud texture is opaque DXT1 with eight mips;
    /// the night branch omits clouds while retaining ground lighting.
    #[test]
    fn stock_clouds_retain_dds_mips_and_are_absent_at_night() {
        let Some(path) = crate::profile::local() else {
            return;
        };
        let profile = crate::profile::Profile::load(&path).unwrap();
        let vfs = VirtualFileSystem::mount(&profile).unwrap();
        let layers = load(&vfs, Some(1)).unwrap();
        let clouds = layers.clouds.expect("stock UseCloudMap is Yes");
        assert_eq!(clouds.path, "art/textures/tscloudmed.dds");
        assert_eq!(
            clouds.sha256,
            Some(texture::hash(&vfs.read(&clouds.path).unwrap()))
        );
        let image = &clouds.image;
        assert_eq!((image.width, image.height), (128, 128));
        assert_eq!((image.stored_mip_count, image.decoded_mip_count), (8, 6));
        assert_eq!(image.lower_mips.len(), 5);
        for (level, pixels) in std::iter::once(&image.rgba)
            .chain(&image.lower_mips)
            .enumerate()
        {
            let side = 128 >> level;
            assert_eq!(pixels.len(), side * side * 4);
            assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[..3] != [255; 3]));
        }
        let night = load(&vfs, Some(4)).unwrap();
        assert!(night.clouds.is_none());
        assert!(night.macro_noise.is_some());
    }
}
