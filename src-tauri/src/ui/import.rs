use super::*;
use std::{path::Path, time::Duration};
use wiztree_diff_lib::runtime::new_id;

fn valid_csv(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
}

impl Workspace {
    fn accept(&mut self, side: usize, files: &[PathBuf], cx: &mut Context<Self>) {
        if self.job.is_some() || self.picking {
            return;
        }
        match files {
            [path] if valid_csv(path) => {
                self.paths[side] = Some(path.clone());
                self.notice = None;
            }
            _ => self.notice = Some("请在每个区域一次选择一个 CSV 文件。".into()),
        }
        cx.notify()
    }
    fn choose(&mut self, side: usize, w: &Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.picking {
            return;
        }
        self.picking = true;
        let prompt = rfd::AsyncFileDialog::new()
            .set_parent(w)
            .set_title(["选择之前 CSV", "选择之后 CSV"][side])
            .add_filter("WizTree CSV", &["csv"])
            .pick_file();
        cx.spawn(async move |this, cx| {
            let result = prompt.await;
            let _ = this.update(cx, |this, cx| {
                this.picking = false;
                if let Some(file) = result {
                    this.accept(side, &[file.path().to_owned()], cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn start(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() || self.picking {
            return;
        }
        let [Some(before), Some(after)] = self.paths.clone() else {
            return;
        };
        let id = new_id();
        let control = match self.service.start_job(&id) {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(message(e));
                cx.notify();
                return;
            }
        };
        self.job = Some(id.clone());
        self.notice = None;
        self.cancelling = false;
        cx.notify();
        let service = self.service.clone();
        let progress_id = id.clone();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            if !this
                .update(cx, |this, cx| {
                    if this.job.as_ref() != Some(&progress_id) {
                        return false;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            {
                break;
            }
        })
        .detach();
        let worker = cx.background_executor().spawn(async move {
            let status = service.run_import(id.clone(), control, &before, &after)?;
            match status.state.as_str() {
                "ready" => Ok(Some(service.comparison(&id)?.summary.clone())),
                "cancelled" => Ok(None),
                _ => Err(status
                    .error
                    .unwrap_or_else(|| ApiError::new("IMPORT", "导入失败"))),
            }
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                this.job = None;
                this.cancelling = false;
                match result {
                    Ok(Some(summary)) => this.publish(summary, cx),
                    Ok(None) => this.notice = Some("已取消比较".into()),
                    Err(e) => this.notice = Some(message(e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = &self.job {
            if let Err(e) = self.service.cancel_job(id) {
                self.notice = Some(message(e))
            } else {
                self.cancelling = true
            }
            cx.notify()
        }
    }

    fn picker(&self, i: usize, compact: bool, cx: &Context<Self>) -> Stateful<Div> {
        let palette = self.palette;
        let caption = ["之前 CSV", "之后 CSV"][i];
        let path = self.paths[i].as_ref();
        let file = path
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        let tooltip = path
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| format!("选择或拖入{caption}"));
        let enabled = self.job.is_none();
        let accent = [palette.accent, palette.gain][i];
        let heading = row()
            .gap_2()
            .flex_none()
            .child(div().size(px(7.)).rounded_full().bg(rgb(accent)))
            .child(
                label(caption, if compact { palette.sub } else { palette.text })
                    .font_weight(FontWeight::SEMIBOLD),
            );
        let name = label(
            file.unwrap_or_else(|| "选择文件或拖入 CSV".into()),
            if path.is_some() {
                palette.text
            } else {
                palette.muted
            },
        )
        .truncate()
        .min_w_0();
        let content = if compact {
            row().gap_3().h(px(34.)).px_3().child(heading).child(name)
        } else {
            col()
                .p_5()
                .gap_3()
                .h(px(116.))
                .justify_center()
                .child(heading)
                .child(name)
        };
        content
            .id(("picker", i))
            .min_w_0()
            .flex_1()
            .border_1()
            .rounded(px(5.))
            .bg(rgb(palette.panel))
            .border_color(rgb(palette.edge))
            .role(Role::Button)
            .aria_label(tooltip.clone())
            .tooltip(palette.tip(tooltip))
            .when(enabled, |d| {
                d.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(move |s| s.border_color(rgb(accent)).bg(rgb(palette.hover)))
                    .focus_visible(move |s| s.border_color(rgb(palette.accent)))
                    .on_click(cx.listener(move |this, _, w, cx| this.choose(i, w, cx)))
                    .drag_over::<ExternalPaths>(move |s, _, _, _| {
                        s.bg(rgb(palette.selected))
                            .border_color(rgb(palette.accent))
                    })
                    .on_drop(cx.listener(move |this, files: &ExternalPaths, _, cx| {
                        this.accept(i, files.paths(), cx)
                    }))
            })
    }
    pub(super) fn inputs(&self, compact: bool, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let busy = self.job.is_some();
        let enabled = !busy && self.paths.iter().all(Option::is_some);
        let pickers = row()
            .gap_2()
            .min_w_0()
            .child(self.picker(0, compact, cx))
            .child(
                palette
                    .button("swap", "⇄")
                    .font_family("Segoe UI Symbol")
                    .text_size(px(19.))
                    .aria_label("交换之前和之后")
                    .tooltip(palette.tip("交换之前和之后"))
                    .when(!busy, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| {
                            this.paths.swap(0, 1);
                            this.notice = None;
                            cx.notify()
                        }))
                    })
                    .when(busy, |d| d.opacity(0.45).tab_stop(false)),
            )
            .child(self.picker(1, compact, cx));
        let action = if busy {
            palette
                .button(
                    "cancel",
                    if self.cancelling {
                        "正在取消…"
                    } else {
                        "取消任务"
                    },
                )
                .bg(rgb(palette.hover))
                .text_color(rgb(palette.loss))
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            palette
                .primary("start", "开始比较")
                .when(enabled, |d| {
                    d.on_click(cx.listener(|this, _, _, cx| this.start(cx)))
                })
                .when(!enabled, |d| {
                    d.opacity(0.45).tab_stop(false).cursor_default()
                })
        }
        .w(px(108.))
        .h(px(34.));
        if compact {
            row()
                .gap_3()
                .px_4()
                .py_2()
                .flex_none()
                .border_b_1()
                .border_color(rgb(palette.edge))
                .child(pickers.flex_1())
                .child(action)
        } else {
            col().gap_4().child(pickers).child(
                row()
                    .justify_between()
                    .child(label(
                        "支持 UTF-8 树形导出，需包含完整路径和原始字节。",
                        palette.muted,
                    ))
                    .child(action),
            )
        }
    }
    pub(super) fn progress(&self) -> Option<Div> {
        let palette = self.palette;
        let j = self.service.job(self.job.as_deref()?).ok()?;
        let title = match j.phase.as_str() {
            "before" => "读取之前 CSV",
            "after" => "读取之后 CSV",
            _ => "匹配路径并汇总",
        };
        let read = value(&j.bytes_read);
        let total = value(&j.total_bytes);
        let known = j.phase != "finalizing" && total > 0;
        let pct = if known {
            (read * 100 / total).clamp(0, 100)
        } else {
            0
        };
        Some(
            col()
                .flex_none()
                .gap_1()
                .px_4()
                .py_2()
                .bg(rgb(palette.panel))
                .child(
                    row()
                        .gap_4()
                        .child(label(title, palette.accent))
                        .child(label(format!("{} 条记录", count(j.rows)), palette.sub))
                        .when(known, |r| {
                            r.child(number(
                                format!("{} / {}    {pct}%", bytes(read), bytes(total)),
                                palette.sub,
                            ))
                        }),
                )
                .when(known, |d| {
                    d.child(
                        div().h(px(3.)).bg(rgb(palette.edge)).child(
                            div()
                                .bg(rgb(palette.accent))
                                .h_full()
                                .w(relative(pct as f32 / 100.)),
                        ),
                    )
                }),
        )
    }
    pub(super) fn empty(&self, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        col().flex_1().items_center().justify_center().child(
            col()
                .w(px(720.))
                .gap_6()
                .child(
                    row().gap_4().child(logo(17.)).child(
                        col()
                            .gap_1()
                            .child(
                                label("比较磁盘快照", palette.text)
                                    .text_size(px(25.))
                                    .line_height(px(34.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(label(
                                "选择两次 WizTree 导出，查看哪些文件占用了更多空间。",
                                palette.sub,
                            )),
                    ),
                )
                .child(self.inputs(false, cx))
                .child(
                    label("仅在本机读取所选 CSV，退出后清空工作区。", palette.muted)
                        .text_size(px(12.)),
                ),
        )
    }
}
