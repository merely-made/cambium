use cambium_genet_winit_host::{HostFont, available_font_families};
#[test]
fn family_inventory_uses_registered_metadata_and_rejects_invalid_bytes() {
    let family = "TabardInventorySyntheticFace";
    let font = HostFont {
        family: Some(family.into()),
        bytes: include_bytes!("../../../../testing/assets/fonts/Roboto-Regular.ttf").to_vec(),
    };
    assert!(
        !available_font_families(&[])
            .iter()
            .any(|name| name == family)
    );
    assert!(
        available_font_families(&[font])
            .iter()
            .any(|name| name == family)
    );
    let invalid = HostFont {
        family: Some("TabardInventoryInvalidFace".into()),
        bytes: vec![0, 1, 2],
    };
    assert!(
        !available_font_families(&[invalid])
            .iter()
            .any(|name| name == "TabardInventoryInvalidFace")
    );
}
