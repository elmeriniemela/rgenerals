//! HeightMapRenderObjClass's UseLightMap branch and LightMapTerrainTextureClass.
use crate::{
    Result,
    data::{Catalog, Value},
    texture::{self, Texture},
    vfs::VirtualFileSystem,
};

fn enabled(catalog: &Catalog) -> bool {
    catalog
        .of_kind("GameData")
        .flat_map(|b| &b.fields)
        .filter(|e| e.token == "UseLightMap")
        .last()
        .is_some_and(|e| matches!(e.value, Value::Bool(true)))
}

pub(super) fn load(vfs: &VirtualFileSystem) -> Result<Option<Texture>> {
    let mut catalog = Catalog::empty();
    // GlobalData starts false. Apply the default and then the stock INI, as in
    // GameEngine::init; host-dependent graphics presets/preferences are not read.
    for path in ["data/ini/default/gamedata.ini", "data/ini/gamedata.ini"] {
        if vfs.source(path).is_ok() {
            catalog.load_file(&vfs.read(path)?, path)?;
        }
    }
    if enabled(&catalog) {
        // Empty m_macroTextureName selects this filename in the original ctor.
        texture::load_mipmapped(vfs, "TSNoiseUrb.tga").map(Some)
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic definitions, source-derived GlobalData default/overwrite rules.
    #[test]
    fn ground_lighting_follows_last_gamedata_setting() {
        let mut catalog = Catalog::empty();
        assert!(!enabled(&catalog));
        catalog
            .load_file(b"GameData\n UseLightMap = Yes\nEnd\n", "default.ini")
            .unwrap();
        assert!(enabled(&catalog));
        catalog
            .load_file(b"GameData\n UseCloudMap = No\nEnd\n", "clouds.ini")
            .unwrap();
        assert!(enabled(&catalog), "ground noise does not depend on clouds");
        catalog
            .load_file(b"GameData\n UseLightMap = No\nEnd\n", "override.ini")
            .unwrap();
        assert!(!enabled(&catalog));
    }

    /// Local integration: the installed ground-lighting texture uses the regular
    /// compressed texture loader, retaining its complete stored mip chain.
    #[test]
    fn stock_macro_noise_retains_dds_mips() {
        let path = crate::profile::local().expect("requires artifacts/stock.json");
        let profile = crate::profile::Profile::load(&path).unwrap();
        let vfs = VirtualFileSystem::mount(&profile).unwrap();
        let noise = load(&vfs).unwrap().expect("stock UseLightMap is Yes");
        assert_eq!(noise.path, "art/textures/tsnoiseurb.dds");
        assert_eq!(noise.sha256, texture::hash(&vfs.read(&noise.path).unwrap()));
        let image = &noise.image;
        assert_eq!((image.width, image.height), (256, 256));
        assert_eq!(image.stored_mip_count, 9);
        assert_eq!(image.decoded_mip_count, 9);
        assert_eq!(image.lower_mips.len(), 8);
        for (level, pixels) in std::iter::once(&image.rgba)
            .chain(&image.lower_mips)
            .enumerate()
        {
            let side = 256 >> level;
            assert_eq!(pixels.len(), side * side * 4);
            assert!(pixels.chunks_exact(4).all(|p| p[3] == 255));
            assert!(pixels.chunks_exact(4).any(|p| p[..3] != [255; 3]));
        }
    }
}
