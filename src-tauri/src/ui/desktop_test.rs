//! Opt-in checks using a real platform window. Events are dispatched only to our test instance.
use super::Workspace;
use gpui::{
    point, prelude::*, px, AnyWindowHandle, AsyncApp, ExternalPaths, FileDropEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, WindowHandle,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

struct Desktop(WindowHandle<Workspace>);
async fn pause(cx: &AsyncApp, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}
impl Desktop {
    fn input(&self, cx: &mut AsyncApp, event: PlatformInput) {
        AnyWindowHandle::from(self.0)
            .update(cx, |_, w, cx| w.dispatch_event(event, cx))
            .unwrap();
    }
    async fn drop_files(&self, cx: &mut AsyncApp, x: f32, y: f32, files: Vec<PathBuf>) {
        let position = point(px(x), px(y));
        for event in [
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths(files.into()),
            },
            FileDropEvent::Pending { position },
            FileDropEvent::Submit { position },
        ] {
            self.input(cx, PlatformInput::FileDrop(event));
            pause(cx, 50).await;
        }
    }
    fn click(&self, cx: &mut AsyncApp, x: f32, y: f32) {
        let position = point(px(x), px(y));
        self.input(
            cx,
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                ..Default::default()
            }),
        );
        self.input(
            cx,
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
        );
        self.input(
            cx,
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
        );
    }
    fn shot(&self, cx: &mut AsyncApp, name: &str) {
        self.0
            .update(cx, |_, w, _| {
                eprintln!(
                    "{name} scale {} size {:?}",
                    w.scale_factor(),
                    w.viewport_size()
                );
                #[cfg(feature = "desktop-test")]
                if let Ok(dir) = std::env::var("WIZTREE_TEST_SHOTS") {
                    let pixels = w.render_to_image().unwrap();
                    pixels
                        .save(PathBuf::from(dir).join(format!("{name}.png")))
                        .unwrap();
                }
            })
            .unwrap()
    }
    async fn check(&self, cx: &mut AsyncApp) {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("之前.csv");
        let b = dir.path().join("之后.CSV");
        let source="文件名称,大小,分配\nC:\\,130,155\nC:\\下载\\,80,90\nC:\\下载\\demo.zip,80,90\nC:\\notes.txt,50,65\n";
        std::fs::write(&a, source).unwrap();
        std::fs::write(
            &b,
            source
                .replace("130,155", "140,175")
                .replace("80,90", "110,130")
                .replace("50,65", "30,45"),
        )
        .unwrap();
        pause(cx, 300).await;
        self.shot(cx, "empty");
        let (x, y) = self
            .0
            .update(cx, |s, w, _| {
                assert!(s.summary.is_none());
                (
                    f32::from(w.viewport_size().width) / 2.,
                    f32::from(w.viewport_size().height) / 2.,
                )
            })
            .unwrap();
        #[cfg(feature = "desktop-test")]
        for scale in [1., 1.25, 1.5, 2.] {
            self.0
                .update(cx, |s, w, _| {
                    w.set_scale_factor(scale);
                    s.paths = Default::default()
                })
                .unwrap();
            pause(cx, 60).await;
            self.drop_files(cx, x - 200., y, vec![a.clone()]).await;
            self.drop_files(cx, x + 200., y, vec![b.clone()]).await;
            self.0
                .update(cx, |s, _, _| {
                    assert_eq!(s.paths, [Some(a.clone()), Some(b.clone())])
                })
                .unwrap();
        }
        #[cfg(feature = "desktop-test")]
        self.0
            .update(cx, |_, w, _| w.set_scale_factor(1.5))
            .unwrap();
        self.drop_files(cx, x - 200., y, vec![a.clone()]).await;
        self.drop_files(cx, x + 200., y, vec![b.clone()]).await;
        self.drop_files(cx, x - 200., y, vec![b.clone(), a.clone()])
            .await;
        self.drop_files(cx, x + 200., y, vec![PathBuf::from("invalid.txt")])
            .await;
        self.0
            .update(cx, |s, _, cx| {
                assert_eq!(s.paths, [Some(a.clone()), Some(b.clone())]);
                s.notice = None;
                cx.notify()
            })
            .unwrap();
        pause(cx, 60).await;
        self.click(cx, x + 300., y + 112.);
        for _ in 0..100 {
            pause(cx, 50).await;
            if self
                .0
                .update(cx, |s, _, _| s.chart.visible().is_some())
                .unwrap()
            {
                break;
            }
        }
        self.shot(cx, "compare");
        let id = self
            .0
            .update(cx, |s, _, _| {
                assert!(s.summary.is_some(), "{:?}", s.notice);
                assert!(s.confirmed);
                let frame = s.chart.visible().expect("displayed");
                assert_eq!(frame.data.weight_total, "50");
                s.id().to_owned()
            })
            .unwrap();
        self.click(cx, 300., 470.);
        pause(cx, 100).await;
        self.shot(cx, "hover");
        self.0
            .update(cx, |s, _, cx| {
                assert!(s.selected.is_some());
                let layout = s.chart.visible().unwrap().data.layout_id.clone();
                s.set_map(false, cx);
                s.set_map(true, cx);
                assert_eq!(s.chart.visible().unwrap().data.layout_id, layout);
            })
            .unwrap();
        pause(cx, 350).await;
        self.shot(cx, "tree");
        self.0
            .update(cx, |s, _, cx| {
                let selected = s.selected.clone().unwrap();
                assert!(s.tree.index(&selected).is_some(), "{:?}", s.tree.hint);
                s.sort(super::ChildSortBy::Delta, cx);
                s.sort(super::ChildSortBy::Name, cx);
            })
            .unwrap();
        pause(cx, 250).await;
        self.0
            .update(cx, |s, _, cx| {
                assert!(s.tree.index(s.selected.as_deref().unwrap()).is_some());
                s.set_map(false, cx);
            })
            .unwrap();
        pause(cx, 150).await;
        self.shot(cx, "wide");
        self.0
            .update(cx, |s, _, cx| {
                s.paths[0] = Some(dir.path().join("missing.csv"));
                s.start(cx)
            })
            .unwrap();
        pause(cx, 250).await;
        self.0
            .update(cx, |s, _, cx| {
                assert_eq!(s.id(), id);
                assert!(s.notice.is_some());
                s.paths[0] = Some(a);
                s.start(cx);
                s.service.cancel_job(s.job.as_ref().unwrap()).unwrap();
            })
            .unwrap();
        pause(cx, 200).await;
        self.0
            .update(cx, |s, _, _| {
                assert_eq!(s.id(), id);
                assert!(s.service.comparison(&id).is_ok());
            })
            .unwrap();
    }
}
#[test]
#[ignore = "opens a real Windows desktop window"]
fn desktop() {
    let result = Arc::new(AtomicBool::new(false));
    let done = result.clone();
    gpui_platform::application().run(move |cx| {
        let task = cx.open_window(crate::options(cx), |window, cx| {
            cx.new(|cx| Workspace::new(window, cx))
        });
        cx.spawn(async move |cx| {
            let handle = task.await.unwrap();
            Desktop(handle).check(cx).await;
            done.store(true, Ordering::Release);
            handle.update(cx, |_, w, _| w.remove_window()).unwrap();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(result.load(Ordering::Acquire))
}
