use super::*;
use std::{cell::Cell, rc::Rc};
#[derive(Clone)]
pub(super) struct Drag {
    handle: ScrollHandle,
    horizontal: bool,
    start: Pixels,
    extent: Pixels,
    thumb: Pixels,
    max: Pixels,
    grab: Pixels,
}
impl Drag {
    pub fn update(&self, pos: Point<Pixels>) {
        let mut offset = self.handle.offset();
        let target = if self.horizontal {
            &mut offset.x
        } else {
            &mut offset.y
        };
        let coord = if self.horizontal { pos.x } else { pos.y };
        let travel = self.extent - self.thumb;
        if travel > px(0.) {
            *target = -self.max * ((coord - self.start - self.grab) / travel).clamp(0., 1.);
            self.handle.set_offset(offset)
        }
    }
}
impl Workspace {
    pub(super) fn scrollbar(
        &self,
        handle: ScrollHandle,
        horizontal: bool,
        id: &'static str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let palette = self.palette;
        let data = Rc::new(Cell::new(None::<Drag>));
        let state = data.clone();
        let track = canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let max = handle.max_offset();
                let offset = handle.offset();
                let (extent, start, limit, offset) = if horizontal {
                    (bounds.size.width, bounds.origin.x, max.x, offset.x)
                } else {
                    (bounds.size.height, bounds.origin.y, max.y, offset.y)
                };
                if limit <= px(0.) || extent <= px(0.) {
                    state.set(None);
                    return;
                }
                let thumb = (extent * (extent / (extent + limit)))
                    .max(px(24.))
                    .min(extent);
                let origin = start + (extent - thumb) * (-offset / limit).clamp(0., 1.);
                let rect = if horizontal {
                    Bounds::new(point(origin, bounds.top() + px(1.)), size(thumb, px(5.)))
                } else {
                    Bounds::new(point(bounds.left() + px(1.), origin), size(px(5.), thumb))
                };
                w.paint_quad(fill(rect, rgb(palette.thumb)).corner_radii(px(3.)));
                state.set(Some(Drag {
                    handle,
                    horizontal,
                    start,
                    extent,
                    thumb,
                    max: limit,
                    grab: origin,
                }));
            },
        )
        .size_full();
        div()
            .id(id)
            .flex_none()
            .map(|d| {
                if horizontal {
                    d.h(px(8.)).w_full()
                } else {
                    d.w(px(8.)).h_full()
                }
            })
            .hover(move |s| s.bg(rgb(palette.hover)))
            .child(track)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(mut drag) = data.take() {
                        let inside = if horizontal {
                            e.position.x
                        } else {
                            e.position.y
                        } - drag.grab;
                        drag.grab = if inside >= px(0.) && inside <= drag.thumb {
                            inside
                        } else {
                            drag.thumb / 2.
                        };
                        drag.update(e.position);
                        this.scroll_drag = Some(drag);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
    }
}
