use gpui_kit::base::Root;
use gpui_kit::{TestAppContext, VisualTestContext, size};
use ml_files::{ImageFile, read_last_index};
use ml_session::{Next, Prepared};
use tempfile::TempDir;

use super::*;

#[gpui_kit::test]
fn closing_writes_the_position(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let root = folder.path().to_path_buf();
    let state_file = folder.path().join("state.json");
    let image = ImageFile {
        path: root.join("a.png"),
        name: "a.png".into(),
        bytes: 0,
    };
    cx.update(gpui_kit::init);
    let mut view = None;
    let window = cx.open_window(size(px(800.0), px(600.0)), |window, cx| {
        let main = cx.new(|cx| MainView::new(Vec::new(), state_file, window, cx));
        view = Some(main.clone());
        Root::new(main, window, cx)
    });

    view.unwrap().update(cx, |this, _| {
        let prepared = Prepared {
            root: root.clone(),
            images: vec![image.clone(), image],
            last_index: 0,
            next: Next::Ready("any"),
        };
        this.session.open(prepared, Some("any"));
        assert!(this.session.next());
    });
    assert!(VisualTestContext::from_window(window.into(), cx).simulate_close());
    assert_eq!(read_last_index(&root), 1);
}
