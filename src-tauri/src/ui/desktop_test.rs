use super::{Arc, PathBuf, Workspace};
use gpui::{point, prelude::*, px, AnyWindowHandle, ExternalPaths, FileDropEvent, PlatformInput};
use std::time::Duration;
#[test]
#[ignore = "opens a real Windows desktop window"]
fn desktop() {
    let result = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = result.clone();
    gpui_platform::application().run(move |cx| {
        let task = cx.open_window(crate::options(cx), |window, cx| {
            cx.new(|cx| Workspace::new(window, cx))
        });
        cx.spawn(async move |cx| {
            let handle = task.await.unwrap();
            let window = AnyWindowHandle::from(handle);
            let position = point(px(98.), px(42.));
            for event in [
                FileDropEvent::Entered {
                    position,
                    paths: ExternalPaths([PathBuf::from("before.csv")].into_iter().collect()),
                },
                FileDropEvent::Pending { position },
                FileDropEvent::Submit { position },
            ] {
                cx.background_executor()
                    .timer(Duration::from_millis(180))
                    .await;
                window
                    .update(cx, |_, w, cx| {
                        w.dispatch_event(PlatformInput::FileDrop(event), cx)
                    })
                    .unwrap();
            }
            handle
                .update(cx, |state, w, _| {
                    eprintln!("scale {} paths {:?}", w.scale_factor(), state.paths);
                    done.store(
                        state.paths[0].is_some(),
                        std::sync::atomic::Ordering::Release,
                    );
                    w.remove_window();
                })
                .unwrap();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(result.load(std::sync::atomic::Ordering::Acquire));
}
