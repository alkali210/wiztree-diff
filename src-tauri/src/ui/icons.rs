use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
use wiztree_diff_lib::system_icons::{load, normalize_key};

#[derive(Default)]
pub(super) struct Icons {
    images: HashMap<String, Option<Arc<RenderImage>>>,
    fifo: VecDeque<String>,
    loading: HashSet<String>,
}
impl Workspace {
    pub(super) fn request_icons(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        let mut keys_to_load = Vec::new();
        for key in keys {
            let key = normalize_key(&key);
            if self.icons.loading.len() >= 256 {
                break;
            }
            if !self.icons.images.contains_key(&key) && self.icons.loading.insert(key.clone()) {
                keys_to_load.push(key)
            }
        }
        if keys_to_load.is_empty() {
            return;
        }
        let task = cx
            .background_executor()
            .spawn(async move { load(&keys_to_load) });
        cx.spawn(async move |this, cx| {
            let icons = task.await;
            let _ = this.update_in(cx, |this, w, cx| {
                for (key, data) in icons {
                    this.icons.loading.remove(&key);
                    if this.icons.images.len() >= 512 {
                        if let Some(old) = this.icons.fifo.pop_front() {
                            if let Some(Some(img)) = this.icons.images.remove(&old) {
                                let _ = w.drop_image(img);
                            }
                        }
                    }
                    this.icons.fifo.push_back(key.clone());
                    let pixels =
                        data.and_then(|d| image::RgbaImage::from_raw(d.width, d.height, d.bgra));
                    this.icons.images.insert(
                        key,
                        pixels.map(|p| Arc::new(RenderImage::new([image::Frame::new(p)]))),
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn icon(&self, key: &str) -> Div {
        let holder = row().flex_none().size(px(17.)).justify_center();
        if let Some(Some(data)) = self.icons.images.get(&normalize_key(key)) {
            holder.child(img(data.clone()).size(px(16.)))
        } else {
            holder.child(
                div()
                    .w(px(12.))
                    .h(px(10.))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(rgb(if key == "__dir__" { GOLD } else { MUTED })),
            )
        }
    }
}
