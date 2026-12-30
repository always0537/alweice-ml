use gpui_kit::assets::IconName;

use super::*;

#[test]
fn the_files_are_in_the_app_data_folder() {
    let program = Path::new(r"D:\Programs\alweice-ml.exe");
    let files = files(r"D:\Data\Roaming", program);
    assert_eq!(
        [files.state, files.settings],
        [
            r"D:\Data\Roaming\Alweice-ML\state.json",
            r"D:\Data\Roaming\Alweice-ML\settings.json"
        ]
        .map(PathBuf::from)
    );
}

#[test]
fn the_licenses_are_where_the_installer_puts_them() {
    let program = Path::new(r"D:\Programs\alweice-ml.exe");
    let licenses = files(r"D:\Data\Roaming", program).licenses;
    assert_eq!(licenses.parent(), program.parent());
    let name = licenses.file_name().unwrap().to_str().unwrap();
    let installer = include_str!("../../../installer/alweice-ml.iss");
    let place = format!(r#"DestDir: "{{app}}"; DestName: "{name}";"#);
    assert!(installer.contains(&place), "{place}");
}

#[test]
fn updates_are_downloaded_where_the_uninstaller_looks() {
    let installer = include_str!("../../../installer/alweice-ml.iss");
    let line = r#"Type: filesandordirs; Name: "{localappdata}\Alweice-ML\update""#;
    assert!(installer.lines().any(|found| found == line));
    assert_eq!(
        update_folder(r"D:\Data\Local"),
        PathBuf::from(r"D:\Data\Local\Alweice-ML\update")
    );
}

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
        IconName::FolderOpen,
        IconName::ChevronFirst,
        IconName::ChevronLeft,
        IconName::ChevronRight,
        IconName::ChevronLast,
        IconName::Hash,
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
