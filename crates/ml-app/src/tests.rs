use gpui_kit::assets::IconName;

use super::*;

#[test]
fn the_files_are_in_the_app_data_folder() {
    let files = files(r"D:\Data\Roaming");
    assert_eq!(
        [files.state, files.settings],
        [
            r"D:\Data\Roaming\Alweice-ML\state.json",
            r"D:\Data\Roaming\Alweice-ML\settings.json"
        ]
        .map(PathBuf::from)
    );
}

/// An icon that is missing leaves an empty button.
#[test]
fn every_icon_is_there() {
    let all = Icons.list("").unwrap();
    for icon in [
        IconName::Undo2,
        IconName::Redo2,
        IconName::Eye,
        IconName::EyeOff,
        IconName::Crosshair,
        IconName::Eraser,
        IconName::Funnel,
        IconName::Settings2,
        IconName::Close,
        IconName::Trash,
        IconName::Type,
        IconName::TriangleAlert,
        IconName::BrushCleaning,
        IconName::Check,
        // The main window.
        IconName::FolderOpen,
        IconName::ImageMinus,
        IconName::RotateCcw,
        IconName::ArchiveRestore,
        IconName::Package,
        IconName::Settings,
    ] {
        let path = icon.path();
        assert!(Icons.load(&path).unwrap().is_some(), "{path}");
        assert!(all.contains(&path), "{path}");
    }
}
