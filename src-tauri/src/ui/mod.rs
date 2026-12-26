use gpui::{prelude::*, *};
#[cfg(test)]
mod desktop_test;
use std::{path::PathBuf, sync::Arc};
pub struct Workspace {
    paths: [Option<PathBuf>; 2],
    image: Arc<RenderImage>,
}
impl Workspace {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        let pixels = image::RgbaImage::from_pixel(2400, 1600, image::Rgba([40, 34, 30, 255]));
        Self {
            paths: Default::default(),
            image: Arc::new(RenderImage::new([image::Frame::new(pixels)])),
        }
    }
    fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择 CSV".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = prompt.await {
                let _ = this.update(cx, |this, cx| {
                    this.paths[i] = files.into_iter().next();
                    cx.notify();
                });
            }
        })
        .detach()
    }
}
impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x191b25))
            .text_color(rgb(0xe4e6f1))
            .font_family("Microsoft YaHei UI")
            .child("选择两份 WizTree CSV 开始比较")
            .children((0..2).map(|i| {
                div()
                    .id(i)
                    .p_4()
                    .child(
                        self.paths[i]
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| ["之前 CSV", "之后 CSV"][i].into()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(i, cx)))
                    .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(rgb(0x434059)))
                    .on_drop(cx.listener(move |this, files: &ExternalPaths, _, cx| {
                        this.paths[i] = files.0.first().cloned();
                        cx.notify()
                    }))
            }))
            .child(img(self.image.clone()).w_full().h(px(380.)))
            .child(
                div()
                    .id("close")
                    .on_click(|_, w, _| w.remove_window())
                    .child("关闭"),
            )
    }
}
