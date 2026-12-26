use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
use wiztree_diff_lib::system_icons::{load, normalize_key, MAX_KEYS_PER_REQUEST};

const CAPACITY: usize = 512;

#[derive(Default)]
pub(super) struct Icons {
    images: HashMap<String, Option<Arc<RenderImage>>>,
    fifo: VecDeque<String>,
    loading: HashSet<String>,
}
impl Icons {
    fn request(&mut self, keys: Vec<String>) -> Vec<String> {
        let mut batch = Vec::new();
        for key in keys {
            if self.loading.len() >= MAX_KEYS_PER_REQUEST {
                break;
            }
            let key = normalize_key(&key);
            if !self.images.contains_key(&key) && self.loading.insert(key.clone()) {
                batch.push(key);
            }
        }
        batch
    }

    fn store(&mut self, key: String, image: Option<Arc<RenderImage>>) -> Option<Arc<RenderImage>> {
        self.loading.remove(&key);
        self.fifo.push_back(key.clone());
        self.images.insert(key, image);
        if self.fifo.len() > CAPACITY {
            let old = self.fifo.pop_front()?;
            return self.images.remove(&old).flatten();
        }
        None
    }
}

impl Workspace {
    pub(super) fn request_icons(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        let keys_to_load = self.icons.request(keys);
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
                    let icon = data
                        .and_then(|d| image::RgbaImage::from_raw(d.width, d.height, d.bgra))
                        .map(|p| Arc::new(RenderImage::new([image::Frame::new(p)])));
                    if let Some(old) = this.icons.store(key, icon) {
                        let _ = w.drop_image(old);
                    }
                }
                // A fast page change can fill the in-flight budget. Revisit just the
                // currently visible page when slots become available.
                this.request_extension_icons(cx);
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn icon(&self, key: &str) -> Div {
        let palette = self.palette;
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
                    .border_color(rgb(if key == "__dir__" {
                        palette.accent
                    } else {
                        palette.muted
                    })),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Icons, CAPACITY, MAX_KEYS_PER_REQUEST};

    #[test]
    fn batches_deduplicate_and_cache_missing_icons_with_a_hard_limit() {
        let mut icons = Icons::default();
        assert_eq!(
            icons.request(vec![".EXE".into(), ".exe".into()]),
            vec![".exe"]
        );
        assert!(icons.request(vec![".Exe".into()]).is_empty());
        icons.store(".exe".into(), None);
        assert!(icons.request(vec![".exe".into()]).is_empty());
        for i in 0..CAPACITY / MAX_KEYS_PER_REQUEST {
            let batch = icons.request(
                (0..MAX_KEYS_PER_REQUEST + 10)
                    .map(|j| format!(".x{i}-{j}"))
                    .collect(),
            );
            assert_eq!(batch.len(), MAX_KEYS_PER_REQUEST);
            assert!(icons.request(vec![".extra".into()]).is_empty());
            for key in batch {
                icons.store(key, None);
            }
        }
        assert_eq!(icons.images.len(), CAPACITY);
        assert_eq!(icons.fifo.len(), CAPACITY);
        assert_eq!(icons.request(vec![".exe".into()]), vec![".exe"]);
    }
}
