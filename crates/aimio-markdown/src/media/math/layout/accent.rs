//! 公式布局：重音、伸缩括号与矩阵网格。
//!
//! Adapted from plinth-typeset/src/math.rs (Apache-2.0, see licenses/plinth/).

use crate::scene::Rect;

use super::super::tex::{Accent, Font, Grid, Node};
use super::support::{drawn_delimiter, italic_letter, polyline, single_glyph};
use super::{Env, GLYPH_STRETCH, Laid, Level, Math, MathBox, MathItem, math_font};

impl Math<'_> {
    /// 在 `body` 上方或下方画重音 `accent`（横线、帽、波浪号、箭头、点、花括号等）。
    pub(super) fn accent(&mut self, accent: Accent, body: &Node, env: Env) -> Laid {
        let b = self.node(body, env).b;
        let (s, t) = (self.size(env.level), self.rule(env.level));
        let single = single_glyph(body);
        let skew = if italic_letter(body) { s * 0.06 } else { 0.0 };
        let cx = b.w / 2.0 + skew;
        let (asc, desc, bw) = (b.asc.max(s * 0.45), b.desc, b.w);
        let mut out = MathBox::default();
        out.put(b, 0.0, 0.0);
        let color = env.color;
        let top = -(asc + s * 0.1);
        let narrow = |w: f32| if single { s * 0.45 } else { w.max(s * 0.45) };
        match accent {
            Accent::Bar => {
                let w = if single { s * 0.45 } else { bw };
                let x = if single { cx - w / 2.0 } else { 0.0 };
                out.items.push(MathItem::Fill {
                    rect: Rect::new(x, top - t, w, t),
                    color,
                    radius: 0.0,
                });
                out.asc = out.asc.max(-top + t);
            }
            Accent::Underline => {
                let y = desc + s * 0.1;
                out.items.push(MathItem::Fill {
                    rect: Rect::new(0.0, y, bw, t),
                    color,
                    radius: 0.0,
                });
                out.desc = out.desc.max(y + t);
            }
            Accent::Hat | Accent::Check => {
                let w = narrow(bw.min(s * 3.0));
                let h = s * 0.13 + w * 0.04;
                let (base, peak) = if accent == Accent::Hat {
                    (top, top - h)
                } else {
                    (top - h, top)
                };
                out.items.push(MathItem::strokes(
                    polyline(&[(cx - w / 2.0, base), (cx, peak), (cx + w / 2.0, base)]),
                    t,
                    color,
                ));
                out.asc = out.asc.max(-top + h + t);
            }
            Accent::Tilde => {
                let w = narrow(bw.min(s * 3.0));
                let h = s * 0.07;
                let points: Vec<(f32, f32)> = (0..=12)
                    .map(|k| {
                        let f = k as f32 / 12.0;
                        let y = top - h - (f * std::f32::consts::TAU).sin() * h;
                        (cx - w / 2.0 + f * w, y)
                    })
                    .collect();
                out.items
                    .push(MathItem::strokes(polyline(&points), t * 1.1, color));
                out.asc = out.asc.max(-top + h * 2.0 + t);
            }
            Accent::Vec | Accent::LeftArrow => {
                let w = if single { s * 0.5 } else { bw };
                let (x0, x1) = if single {
                    (cx - w / 2.0, cx + w / 2.0)
                } else {
                    (0.0, bw)
                };
                let y = top - s * 0.08;
                let head = s * 0.13;
                let (tip, dir) = if accent == Accent::Vec {
                    (x1, -1.0)
                } else {
                    (x0, 1.0)
                };
                let mut strokes = polyline(&[(x0, y), (x1, y)]);
                strokes.extend(polyline(&[(tip, y), (tip + dir * head, y - head * 0.7)]));
                strokes.extend(polyline(&[(tip, y), (tip + dir * head, y + head * 0.7)]));
                out.items.push(MathItem::strokes(strokes, t, color));
                out.asc = out.asc.max(-y + head);
            }
            Accent::Dot | Accent::DDot | Accent::DDDot => {
                let r = s * 0.055;
                let y = top - r * 2.0;
                let xs: &[f32] = match accent {
                    Accent::Dot => &[0.0],
                    Accent::DDot => &[-s * 0.12, s * 0.12],
                    _ => &[-s * 0.22, 0.0, s * 0.22],
                };
                for dx in xs {
                    out.items.push(MathItem::Fill {
                        rect: Rect::new(cx + dx - r, y - r, r * 2.0, r * 2.0),
                        color,
                        radius: r,
                    });
                }
                out.asc = out.asc.max(-y + r);
            }
            Accent::Acute | Accent::Grave => {
                let dx = s * 0.09;
                let h = s * 0.16;
                let (from, to) = if accent == Accent::Acute {
                    ((cx - dx, top), (cx + dx, top - h))
                } else {
                    ((cx - dx, top - h), (cx + dx, top))
                };
                out.items
                    .push(MathItem::strokes(polyline(&[from, to]), t, color));
                out.asc = out.asc.max(-top + h + t);
            }
            Accent::Breve => {
                let w = narrow(bw.min(s * 3.0));
                let h = s * 0.12;
                let points: Vec<(f32, f32)> = (0..=8)
                    .map(|k| {
                        let f = k as f32 / 8.0;
                        let y = top - h * (1.0 - (f * std::f32::consts::PI).sin());
                        (cx - w / 2.0 + f * w, y)
                    })
                    .collect();
                out.items
                    .push(MathItem::strokes(polyline(&points), t, color));
                out.asc = out.asc.max(-top + h + t);
            }
            Accent::Ring => {
                let r = s * 0.07;
                let cy = top - r * 1.6;
                let points: Vec<(f32, f32)> = (0..=16)
                    .map(|k| {
                        let angle = k as f32 / 16.0 * std::f32::consts::TAU;
                        (cx + angle.cos() * r, cy + angle.sin() * r)
                    })
                    .collect();
                out.items
                    .push(MathItem::strokes(polyline(&points), t, color));
                out.asc = out.asc.max(-(cy - r) + t);
            }
            Accent::OverLeftRight => {
                let w = if single { s * 0.5 } else { bw };
                let (x0, x1) = if single {
                    (cx - w / 2.0, cx + w / 2.0)
                } else {
                    (0.0, bw)
                };
                let y = top - s * 0.08;
                let head = s * 0.13;
                let mut strokes = polyline(&[(x0, y), (x1, y)]);
                strokes.extend(polyline(&[(x0, y), (x0 + head, y - head * 0.7)]));
                strokes.extend(polyline(&[(x0, y), (x0 + head, y + head * 0.7)]));
                strokes.extend(polyline(&[(x1, y), (x1 - head, y - head * 0.7)]));
                strokes.extend(polyline(&[(x1, y), (x1 - head, y + head * 0.7)]));
                out.items.push(MathItem::strokes(strokes, t, color));
                out.asc = out.asc.max(-y + head);
            }
            Accent::UnderLeftArrow | Accent::UnderRightArrow | Accent::UnderLeftRight => {
                let w = if single { s * 0.5 } else { bw };
                let (x0, x1) = if single {
                    (cx - w / 2.0, cx + w / 2.0)
                } else {
                    (0.0, bw)
                };
                let y = desc + s * 0.14;
                let head = s * 0.13;
                let mut strokes = polyline(&[(x0, y), (x1, y)]);
                if matches!(accent, Accent::UnderLeftArrow | Accent::UnderLeftRight) {
                    strokes.extend(polyline(&[(x0, y), (x0 + head, y - head * 0.7)]));
                    strokes.extend(polyline(&[(x0, y), (x0 + head, y + head * 0.7)]));
                }
                if matches!(accent, Accent::UnderRightArrow | Accent::UnderLeftRight) {
                    strokes.extend(polyline(&[(x1, y), (x1 - head, y - head * 0.7)]));
                    strokes.extend(polyline(&[(x1, y), (x1 - head, y + head * 0.7)]));
                }
                out.items.push(MathItem::strokes(strokes, t, color));
                out.desc = out.desc.max(y + head * 0.7 + t);
            }
            Accent::OverBrace | Accent::UnderBrace => {
                let h = s * 0.25;
                let (y0, dir) = if accent == Accent::OverBrace {
                    (top, -1.0)
                } else {
                    (desc + s * 0.1, 1.0)
                };
                let mid = bw / 2.0;
                let points = [
                    (0.0, y0),
                    (h * 0.5, y0 + dir * h * 0.5),
                    (mid - h * 0.5, y0 + dir * h * 0.5),
                    (mid, y0 + dir * h),
                    (mid + h * 0.5, y0 + dir * h * 0.5),
                    (bw - h * 0.5, y0 + dir * h * 0.5),
                    (bw, y0),
                ];
                out.items
                    .push(MathItem::strokes(polyline(&points), t, color));
                if dir < 0.0 {
                    out.asc = out.asc.max(-(y0 - h) + t);
                } else {
                    out.desc = out.desc.max(y0 + h + t);
                }
            }
        }
        Laid::new(out, super::super::tex::Class::Ord)
    }

    /// 返回包住 `body` 的括号应有多高（逻辑像素）。
    ///
    /// 以数学轴为中心，允许比内容略矮（0.901 取自 TeX 的 delimiter factor）；矮的部分不超过
    /// 半个字号。
    pub(super) fn fence_height(&self, body: &MathBox, level: Level) -> f32 {
        let axis = self.axis(level);
        let delta = (body.asc - axis).max(body.desc + axis);
        (delta * 2.0 * 0.901).max(delta * 2.0 - self.size(level) * 0.5)
    }

    /// 高 `target` 的括号 `delim`：不高时用字，高一点的把字放大，再高的画出来。
    pub(super) fn delimiter(&mut self, delim: &str, target: f32, env: Env) -> MathBox {
        let s = self.size(env.level);
        if delim.is_empty() {
            return MathBox {
                w: s * 0.12,
                ..MathBox::default()
            };
        }
        let glyph = self.glyphs(delim, Font::Roman, env);
        let natural = glyph.asc + glyph.desc;
        if target <= natural * 1.1 || natural <= 0.0 {
            return glyph;
        }
        let axis = self.axis(env.level);
        let (top, bottom) = (-axis - target / 2.0, -axis + target / 2.0);
        let t = self.rule(env.level);
        let drawn = drawn_delimiter(delim, top, bottom, s, t);
        let Some((w, strokes, width)) = drawn.filter(|_| target > natural * GLYPH_STRETCH) else {
            // 放大字号，墨迹的中间对着数学轴。
            let f = (target / natural).min(GLYPH_STRETCH);
            let mut big = self.glyphs(
                delim,
                Font::Roman,
                Env {
                    level: env.level,
                    ..env
                },
            );
            let size = s * f;
            if let Some(MathItem::Text { size: sz, .. }) = big.items.first_mut() {
                *sz = size;
            }
            let kind = math_font(Font::Roman);
            let w = self.metrics.measure(kind, size, delim);
            let (asc, desc) = (glyph.asc * f, glyph.desc * f);
            let dy = (asc - desc) / 2.0 - axis;
            let mut out = MathBox::default();
            out.put(
                MathBox {
                    w,
                    asc,
                    desc,
                    items: big.items,
                },
                0.0,
                dy,
            );
            return out;
        };
        MathBox {
            w,
            asc: -top,
            desc: bottom,
            items: vec![MathItem::strokes(strokes, width, env.color)],
        }
    }

    /// 排 `\begin{matrix}` 这类网格，按 `grid.align` 对齐各列。
    pub(super) fn grid(&mut self, grid: &Grid, env: Env) -> MathBox {
        let level = if grid.display {
            env.level
        } else {
            match env.level {
                Level::Display => Level::Text,
                level => level,
            }
        };
        let cell_env = Env { level, ..env };
        let s = self.size(level);
        let aligned = !grid.gap;
        let cells: Vec<Vec<MathBox>> = grid
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .map(|(j, cell)| {
                        let nodes = match cell {
                            Node::Row(nodes) => nodes.as_slice(),
                            other => std::slice::from_ref(other),
                        };
                        // `aligned` 的第二、四……列接在 `&` 后面，开头的 `=` 左边也留空。
                        self.hlist(nodes, cell_env, aligned && j % 2 == 1)
                    })
                    .collect()
            })
            .collect();
        let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0f32; cols];
        for row in &cells {
            for (j, cell) in row.iter().enumerate() {
                widths[j] = widths[j].max(cell.w);
            }
        }
        let gap = |j: usize| {
            if j == 0 {
                0.0
            } else if !aligned {
                s
            } else if j.is_multiple_of(2) {
                s * 2.0
            } else {
                0.0
            }
        };
        let align = |j: usize| {
            if aligned {
                grid.align[j % grid.align.len().max(1)]
            } else {
                grid.align
                    .get(j)
                    .or(grid.align.last())
                    .copied()
                    .unwrap_or('c')
            }
        };
        let row_gap = if grid.display { s * 0.25 } else { s * 0.15 };
        let heights: Vec<(f32, f32)> = cells
            .iter()
            .map(|row| {
                row.iter().fold((s * 0.72, s * 0.3), |(a, d), c| {
                    (a.max(c.asc), d.max(c.desc))
                })
            })
            .collect();
        let total: f32 = heights.iter().map(|(a, d)| a + d).sum::<f32>()
            + row_gap * heights.len().saturating_sub(1) as f32;
        let axis = self.axis(level);
        let mut body = MathBox::default();
        let mut y = -axis - total / 2.0;
        for (row, &(a, d)) in cells.into_iter().zip(&heights) {
            let baseline = y + a;
            let mut x = 0.0;
            for (j, cell) in row.into_iter().enumerate() {
                x += gap(j);
                let room = widths[j] - cell.w;
                let dx = match align(j) {
                    'l' => 0.0,
                    'r' => room,
                    _ => room / 2.0,
                };
                body.put(cell, x + dx, baseline);
                x += widths[j];
            }
            y = baseline + d + row_gap;
        }
        body.w = (0..cols).map(|j| gap(j) + widths[j]).sum();
        body.asc = body.asc.max(axis + total / 2.0);
        body.desc = body.desc.max(total / 2.0 - axis);
        if grid.left.is_empty() && grid.right.is_empty() {
            return body;
        }
        let target = total + s * 0.2;
        let pad = s * 0.15;
        let left = if grid.left.is_empty() {
            MathBox::default()
        } else {
            self.delimiter(&grid.left, target, env)
        };
        let right = if grid.right.is_empty() {
            MathBox::default()
        } else {
            self.delimiter(&grid.right, target, env)
        };
        let mut out = MathBox::default();
        let lw = left.w;
        out.put(left, 0.0, 0.0);
        let bw = body.w;
        out.put(body, lw + pad, 0.0);
        out.put(right, lw + pad * 2.0 + bw, 0.0);
        out
    }
}
