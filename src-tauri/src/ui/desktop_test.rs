//! Opt-in checks using a real platform window. Events are dispatched only to our test instance.
use super::{Theme, Workspace};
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
    fn key(&self, cx: &mut AsyncApp, key: &str) {
        self.input(
            cx,
            PlatformInput::KeyDown(gpui::KeyDownEvent {
                keystroke: gpui::Keystroke {
                    key: key.to_owned(),
                    ..Default::default()
                },
                is_held: false,
                prefer_character_input: false,
            }),
        );
    }
    async fn wait_for(&self, cx: &mut AsyncApp, what: &str, ready: impl Fn(&Workspace) -> bool) {
        for _ in 0..200 {
            pause(cx, 25).await;
            if cx.update(|cx| ready(self.0.read(cx).unwrap())) {
                // State may already be ready while the window is still presenting
                // the loading frame. Wait for a draw before sending the next click.
                let drawn = Arc::new(AtomicBool::new(false));
                let complete = drawn.clone();
                self.0
                    .update(cx, |_, w, _| {
                        w.on_next_frame(move |w, _| {
                            w.refresh();
                            w.on_next_frame(move |_, _| complete.store(true, Ordering::Release));
                        });
                    })
                    .unwrap();
                for _ in 0..200 {
                    pause(cx, 10).await;
                    if drawn.load(Ordering::Acquire) {
                        return;
                    }
                }
                panic!("window did not draw {what}");
            }
        }
        let why = cx.update(|cx| self.0.read(cx).unwrap().notice.clone());
        panic!("waiting for {what}, notice {why:?}");
    }
    async fn panels(&self, cx: &mut AsyncApp, width: f32) {
        // Clicks are logical coordinates within this test window, never system input.
        self.click(cx, width - 230., 352.);
        self.wait_for(cx, "categories", |s| s.info.category_count() == Some(8))
            .await;
        self.shot(cx, "categories");
        self.click(cx, width - 165., 352.);
        self.wait_for(cx, "one extension", |s| {
            s.info.extension_page_size() == Some(1)
        })
        .await;
        self.click(cx, 37., 113.);
        self.wait_for(cx, "workspace extensions", |s| {
            s.selected.is_none() && s.info.extension_page_size() == Some(2)
        })
        .await;
        self.click(cx, width - 282., 352.);
        pause(cx, 100).await;
        self.click(cx, width - 264., 402.);
        self.wait_for(cx, "exported roots", |s| {
            s.roots.as_ref().is_some_and(|(_, p)| p.total_roots == 1)
        })
        .await;
        self.shot(cx, "roots");
        self.key(cx, "escape");
        self.wait_for(cx, "close root viewer", |s| s.roots.is_none())
            .await;
        self.click(cx, 92., 220.);
        pause(cx, 90).await;
        self.key(cx, "down");
        self.wait_for(cx, "keyboard selection", |s| s.crumbs.len() == 2)
            .await;
        self.key(cx, "left");
        self.wait_for(cx, "collapse", |s| {
            s.selected
                .as_ref()
                .is_some_and(|id| !s.tree.open.contains_key(id))
        })
        .await;
        self.key(cx, "right");
        self.wait_for(cx, "expand", |s| {
            s.tree.lines.iter().filter_map(|l| l.node()).count() == 4
        })
        .await;
        self.click(cx, width - 308., 113.);
        self.click(cx, width - 520., 113.);
        self.wait_for(cx, "hidden changes", |s| {
            s.metric == super::Metric::Allocated
                && s.mode == super::ChartMode::Before
                && s.chart.idle()
        })
        .await;
        self.click(cx, width - 110., 113.);
        self.wait_for(cx, "hiding tree preserves deferred map", |s| {
            !s.show_tree && !s.show_map && s.chart.idle()
        })
        .await;
        self.click(cx, width - 110., 113.);
        self.wait_for(cx, "restore tree without map", |s| {
            s.show_tree && !s.show_map && s.chart.idle()
        })
        .await;
        self.click(cx, width - 384., 157.);
        self.wait_for(cx, "before allocated", |s| {
            s.chart
                .visible()
                .is_some_and(|f| f.data.weight_total == 155)
        })
        .await;
        self.click(cx, width - 188., 113.);
        pause(cx, 70).await;
        self.key(cx, "1");
        pause(cx, 70).await;
        self.key(cx, "enter");
        self.wait_for(cx, "finite depth", |s| {
            s.chart
                .visible()
                .is_some_and(|f| f.data.max_depth == 1 && f.data.rendered_block_count == 1)
        })
        .await;
        self.0
            .update(cx, |s, _, cx| {
                let old = s.chart.visible().unwrap().data.layout_id.clone();
                s.mode = super::ChartMode::After;
                s.refresh(cx);
                assert!(s.chart.visible().is_none());
                assert!(s.service.layout(s.id(), &old).is_ok());
                s.mode = super::ChartMode::Delta;
                s.metric = super::Metric::Size;
                s.refresh(cx);
                s.set_map(false, cx);
                assert!(s.chart.visible().is_none());
            })
            .unwrap();
        pause(cx, 150).await;
        self.0.update(cx, |s, _, cx| s.set_map(true, cx)).unwrap();
        self.wait_for(cx, "reopened latest view", |s| {
            s.chart
                .visible()
                .is_some_and(|f| f.data.weight_total == 50 && f.data.max_depth == 1)
        })
        .await;
    }
    async fn warning(&self, cx: &mut AsyncApp, a: &PathBuf, b: &PathBuf, x: f32, y: f32) {
        let mut roots =
            "Generated by WizTree 4.33 2026/10/07 12:00:00\n文件名称,大小,分配\n".to_string();
        for i in 0..205 {
            roots.push_str(&format!("D:\\export-{i}\\,0,0\n"));
        }
        std::fs::write(a, roots).unwrap();
        std::fs::write(
            b,
            "Generated by WizTree 4.33 2026/10/06 12:00:00\n文件名称,大小,分配\nD:\\,0,0\n",
        )
        .unwrap();
        self.0
            .update(cx, |s, _, cx| {
                s.paths = [Some(a.clone()), Some(b.clone())];
                s.start(cx)
            })
            .unwrap();
        self.wait_for(cx, "scope confirmation", |s| {
            s.job.is_none() && !s.confirmed
        })
        .await;
        self.shot(cx, "warning");
        self.0
            .update(cx, |s, _, cx| {
                assert!(s.chart.idle());
                assert!(s.summary.as_ref().unwrap().order_warning.is_some());
                s.open_roots(super::SnapshotSide::Before, None, cx);
            })
            .unwrap();
        self.wait_for(cx, "first 200 roots", |s| {
            s.roots.as_ref().is_some_and(|(_, p)| p.rows.len() == 200)
        })
        .await;
        self.click(cx, x * 2. - 115., 151.);
        self.wait_for(cx, "last roots", |s| {
            s.roots
                .as_ref()
                .is_some_and(|(_, p)| p.rows.len() == 5 && p.next_cursor.is_none())
        })
        .await;
        self.click(cx, x * 2. - 136., 151.);
        self.wait_for(cx, "back to first roots", |s| {
            s.roots
                .as_ref()
                .is_some_and(|(_, p)| p.rows.len() == 200 && p.previous_cursor.is_none())
        })
        .await;
        self.key(cx, "escape");
        pause(cx, 120).await;
        self.click(cx, x - 260., y + 154.);
        self.wait_for(cx, "user confirmation", |s| {
            s.confirmed && s.chart.visible().is_some_and(|f| f.data.weight_total == 0)
        })
        .await;
    }
    async fn dense(&self, cx: &mut AsyncApp, a: &PathBuf, b: &PathBuf, width: f32) {
        use std::fmt::Write;
        for (path, after) in [(a, false), (b, true)] {
            let mut entries = String::new();
            let mut total = 0;
            for (k, (folder, extension)) in [
                ("项目", "rs"),
                ("视频", "mp4"),
                ("桌面", "png"),
                ("下载", "zip"),
                ("文档", "pdf"),
                ("音乐", "flac"),
                ("归档", "7z"),
                ("应用", "dll"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut contents = String::new();
                let mut size = 0;
                for i in 0..24 {
                    let scale = (9 - k) * (25 - i) * 1024 * 1024;
                    let bytes = scale * if after { (i + 2 * k) % 5 + 1 } else { 3 };
                    size += bytes;
                    writeln!(
                        contents,
                        "C:\\{folder}\\{folder}-{i:02}.{extension},{bytes},{bytes}"
                    )
                    .unwrap();
                }
                total += size;
                writeln!(entries, "C:\\{folder}\\,{size},{size}").unwrap();
                entries.push_str(&contents);
            }
            for i in 0..201 {
                writeln!(entries, "C:\\data-{i}.e{i},1,1").unwrap();
                total += 1;
            }
            std::fs::write(
                path,
                format!("文件名称,大小,分配\nC:\\,{total},{total}\n{entries}"),
            )
            .unwrap();
        }
        self.0.update(cx, |s, _, cx| s.start(cx)).unwrap();
        self.wait_for(cx, "dense chart", |s| {
            s.job.is_none()
                && s.chart
                    .visible()
                    .is_some_and(|f| f.data.file_count == 393 && f.data.max_depth == 0)
        })
        .await;
        self.shot(cx, "dense");
        self.click(cx, width - 165., 352.);
        self.wait_for(cx, "first extension page", |s| {
            s.info.extension_page_size() == Some(200)
        })
        .await;
        self.shot(cx, "extensions");
        self.click(cx, width - 60., 421.);
        self.wait_for(cx, "last extension page", |s| {
            s.info.extension_page_size() == Some(9)
        })
        .await;
        self.shot(cx, "last-page");
        self.click(cx, width - 270., 421.);
        self.wait_for(cx, "back to first extensions", |s| {
            s.info.extension_page_size() == Some(200)
        })
        .await;
        self.click(cx, width - 110., 113.);
        self.wait_for(cx, "parallel tree", |s| {
            s.show_tree && !s.tree.lines.is_empty()
        })
        .await;
        self.click(cx, 14., 220.);
        self.wait_for(cx, "first tree page", |s| s.tree.lines.len() >= 202)
            .await;
        self.tree_scrolling(cx).await;
        self.click(cx, width - 280., 352.);
        self.more_after_metric_change(cx, width).await;
        self.click(cx, 500., 280.);
        self.wait_for(cx, "selected nested block", |s| {
            s.crumbs.len() == 3 && s.selected.is_some_and(|id| s.tree.index(id).is_some())
        })
        .await;
        self.themes(cx, width).await;
        self.shot(cx, "parallel");
        let layout = self
            .0
            .update(cx, |s, w, _| {
                w.resize(gpui::size(px(1000.), px(700.)));
                s.chart.visible().unwrap().data.layout_id.clone()
            })
            .unwrap();
        pause(cx, 400).await;
        self.shot(cx, "compact");
        self.0
            .update(cx, |s, _, _| {
                assert_eq!(s.chart.visible().unwrap().data.layout_id, layout)
            })
            .unwrap();
    }

    async fn more_after_metric_change(&self, cx: &mut AsyncApp, width: f32) {
        // A name-sorted branch can continue from its existing cursor when
        // only the displayed byte metric changes.
        self.click(cx, width - 308., 113.);
        self.wait_for(cx, "allocated tree", |s| {
            s.metric == super::Metric::Allocated
        })
        .await;
        let rows = cx.update(|cx| {
            self.0
                .read(cx)
                .unwrap()
                .tree
                .scroll
                .0
                .borrow()
                .base_handle
                .clone()
        });
        self.input(
            cx,
            PlatformInput::Scroll(gpui::ScrollEvent {
                position: point(px(100.), px(300.)),
                delta: gpui::ScrollDelta::Lines(point(0., -500.)),
                ..Default::default()
            }),
        );
        self.wait_for(cx, "load more at bottom", |_| {
            rows.offset().y == -rows.max_offset().y
        })
        .await;
        self.click(cx, 100., f32::from(rows.bounds().bottom()) - 14.);
        self.wait_for(cx, "all direct children", |s| {
            s.tree.lines.iter().filter_map(|l| l.node()).count() == 210
        })
        .await;
        self.click(cx, width - 363., 113.);
        self.wait_for(cx, "return to size", |s| {
            s.metric == super::Metric::Size && s.chart.visible().is_some()
        })
        .await;
    }

    async fn tree_scrolling(&self, cx: &mut AsyncApp) {
        use gpui::{
            ScrollDelta::{Lines, Pixels},
            ScrollEvent,
            TouchPhase::{Ended, Moved, Started},
        };
        let (columns, rows) = cx.update(|cx| {
            let tree = &self.0.read(cx).unwrap().tree;
            (
                tree.horizontal.clone(),
                tree.scroll.0.borrow().base_handle.clone(),
            )
        });
        let offset = || point(columns.offset().x, rows.offset().y);
        let mut scroll = |delta, touch_phase| {
            self.input(
                cx,
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(100.), px(300.)),
                    delta,
                    touch_phase,
                    ..Default::default()
                }),
            );
            offset()
        };
        let start = offset();
        let down = scroll(Lines(point(0., -3.)), Moved);
        assert!(down.y < start.y);
        assert_eq!(down.x, start.x, "vertical wheel moved columns");
        let right = scroll(Lines(point(-3., 0.)), Moved);
        assert!(right.x < down.x);
        assert_eq!(right.y, down.y, "horizontal wheel moved rows");

        // Windows precision touchpads send pixel deltas with small off-axis drift.
        scroll(Pixels(point(px(-20.), px(-1.))), Started);
        let across = scroll(Pixels(point(px(-4.5), px(0.))), Moved);
        assert_eq!(across, right - point(px(24.5), px(0.)));
        scroll(Pixels(point(px(0.), px(0.))), Ended);
        scroll(Pixels(point(px(-1.), px(-16.))), Started);
        let back = scroll(Pixels(point(px(0.), px(4.5))), Moved);
        assert_eq!(back, across - point(px(0.), px(11.5)));
        scroll(Pixels(point(px(0.), px(0.))), Ended);

        scroll(Lines(point(0., 20.)), Moved);
        self.wait_for(cx, "top of tree", |_| rows.offset().y == px(0.))
            .await;
        assert_eq!(columns.offset().x, across.x, "wheel at top moved columns");
        self.input(
            cx,
            PlatformInput::Scroll(ScrollEvent {
                position: point(px(100.), px(300.)),
                delta: Lines(point(20., 0.)),
                touch_phase: Moved,
                ..Default::default()
            }),
        );
        self.wait_for(cx, "first column", |_| offset() == start)
            .await;
    }

    async fn themes(&self, cx: &mut AsyncApp, width: f32) {
        use gpui::WindowAppearance::{Dark, Light};
        let (layout, selected) = self
            .0
            .update(cx, |s, _, _| {
                assert_eq!(s.theme, Theme::Light);
                (
                    s.chart.visible().unwrap().data.layout_id.clone(),
                    s.selected.unwrap(),
                )
            })
            .unwrap();
        // Theme buttons are anchored to the right of the draggable caption.
        self.click(cx, width - 248., 19.);
        self.wait_for(cx, "dark theme", |s| s.theme == Theme::Dark)
            .await;
        self.shot(cx, "dark");
        self.click(cx, width - 189., 19.);
        self.wait_for(cx, "system theme", |s| s.theme == Theme::System)
            .await;
        self.shot(cx, "system");
        self.0
            .update(cx, |s, w, cx| {
                assert_eq!(
                    s.palette.surface,
                    Theme::System.palette(w.appearance()).surface
                );
                for appearance in [Light, Dark] {
                    s.update_theme(Theme::System, appearance, cx);
                    assert_eq!(s.palette.surface, Theme::System.palette(appearance).surface);
                }
            })
            .unwrap();
        self.click(cx, width - 296., 19.);
        self.wait_for(cx, "light theme", |s| s.theme == Theme::Light)
            .await;
        self.0
            .update(cx, |s, _, _| {
                assert_eq!(s.chart.visible().unwrap().data.layout_id, layout);
                assert_eq!(s.selected, Some(selected));
                assert!(s.tree.index(selected).is_some());
            })
            .unwrap();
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
        let scale_factor = self.0.update(cx, |_, w, _| w.scale_factor()).unwrap();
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
            .update(cx, |_, w, _| w.set_scale_factor(scale_factor))
            .unwrap();
        self.drop_files(cx, x - 200., y, vec![a.clone()]).await;
        self.drop_files(cx, x + 200., y, vec![b.clone()]).await;
        self.drop_files(cx, x, y, vec![b.clone()]).await;
        self.click(cx, x, y + 12.);
        self.wait_for(cx, "swap", |s| {
            s.paths[0].as_ref() == Some(&b) && s.paths[1].as_ref() == Some(&a)
        })
        .await;
        self.click(cx, x, y + 12.);
        self.wait_for(cx, "swap back", |s| s.paths[0].as_ref() == Some(&a))
            .await;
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
        self.wait_for(cx, "first chart", |s| s.chart.visible().is_some())
            .await;
        self.shot(cx, "compare");
        let id = self
            .0
            .update(cx, |s, _, _| {
                assert!(s.summary.is_some(), "{:?}", s.notice);
                assert!(s.confirmed);
                let frame = s.chart.visible().expect("displayed");
                assert_eq!(frame.data.weight_total, 50);
                s.id().to_owned()
            })
            .unwrap();
        self.input(
            cx,
            PlatformInput::MouseMove(MouseMoveEvent {
                position: point(px(300.), px(470.)),
                ..Default::default()
            }),
        );
        self.0
            .update(cx, |s, _, _| assert!(s.chart.hovered()))
            .unwrap();
        pause(cx, 80).await;
        self.shot(cx, "hover");
        self.click(cx, 300., 470.);
        pause(cx, 100).await;
        self.0
            .update(cx, |s, _, cx| {
                assert!(s.selected.is_some());
                let layout = s.chart.visible().unwrap().data.layout_id.clone();
                s.set_map(false, cx);
                s.set_map(true, cx);
                assert_eq!(s.chart.visible().unwrap().data.layout_id, layout);
            })
            .unwrap();
        self.click(cx, x * 2. - 110., 113.);
        self.wait_for(cx, "tree reveal", |s| {
            s.show_tree && s.selected.is_some_and(|id| s.tree.index(id).is_some())
        })
        .await;
        self.shot(cx, "tree");
        self.0
            .update(cx, |s, _, cx| {
                let selected = s.selected.unwrap();
                assert!(s.tree.index(selected).is_some(), "{:?}", s.tree.hint);
                s.sort(super::ChildSortBy::Delta, cx);
                s.sort(super::ChildSortBy::Name, cx);
            })
            .unwrap();
        pause(cx, 250).await;
        self.0
            .update(cx, |s, _, cx| {
                assert!(s.tree.index(s.selected.unwrap()).is_some());
                s.set_map(false, cx);
            })
            .unwrap();
        pause(cx, 150).await;
        self.shot(cx, "wide");
        self.panels(cx, x * 2.).await;
        self.0
            .update(cx, |s, _, cx| {
                s.paths[0] = Some(dir.path().join("missing.csv"));
                s.start(cx)
            })
            .unwrap();
        self.wait_for(cx, "failed job", |s| s.job.is_none()).await;
        self.0
            .update(cx, |s, _, cx| {
                assert_eq!(s.id(), id);
                assert!(s.notice.is_some());
                s.paths[0] = Some(a.clone());
                s.start(cx);
                s.service.cancel_job(s.job.as_ref().unwrap()).unwrap();
            })
            .unwrap();
        self.wait_for(cx, "cancelled job", |s| s.job.is_none())
            .await;
        self.0
            .update(cx, |s, _, _| {
                assert_eq!(s.id(), id);
                assert!(s.service.comparison(&id).is_ok());
            })
            .unwrap();
        self.warning(cx, &a, &b, x, y).await;
        self.dense(cx, &a, &b, x * 2.).await;
    }
}
#[test]
#[ignore = "opens a real Windows desktop window"]
fn desktop() {
    let result = Arc::new(AtomicBool::new(false));
    let done = result.clone();
    crate::application().run(move |cx| {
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
