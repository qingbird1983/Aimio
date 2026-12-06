use gpui_kit::gpui::*;

use super::dom::*;
use super::engine::Engine;
use super::{Item, register_svg};

impl Engine<'_> {
    pub(super) fn borders(
        &self,
        items: &mut Vec<Item>,
        [x0, y0, x1, y1]: [f32; 4],
        bw: [f32; 4],
        bs: [u8; 4],
        color: Hsla,
    ) {
        let w = x1 - x0;
        let h = y1 - y0;
        let rects = [
            (x0, y0, w, bw[0]),
            (x1 - bw[1], y0, bw[1], h),
            (x0, y1 - bw[2], w, bw[2]),
            (x0, y0, bw[3], h),
        ];
        for (i, (x, y, rw, rh)) in rects.into_iter().enumerate() {
            if bw[i] <= 0. || rw <= 0. || rh <= 0. {
                continue;
            }
            if bs[i] == 2 {
                // Dashes three border-widths long.
                let horizontal = i % 2 == 0;
                let total = if horizontal { rw } else { rh };
                let dash = (bw[i] * 3.).max(2.);
                let mut t = 0.;
                while t < total {
                    let l = dash.min(total - t);
                    let (dx, dy, dw, dh) = if horizontal {
                        (t, 0., l, rh)
                    } else {
                        (0., t, rw, l)
                    };
                    items.push(Item::Rect {
                        x: x + dx,
                        y: y + dy,
                        w: dw,
                        h: dh,
                        color,
                    });
                    t += dash * 2.;
                }
            } else {
                items.push(Item::Rect {
                    x,
                    y,
                    w: rw,
                    h: rh,
                    color,
                });
            }
        }
    }

    /// `.katex svg { position: absolute; width: 100%; height: inherit }`.
    pub(super) fn svg(
        &self,
        s: &El,
        cx: &Ctx,
        cb: [f32; 4],
        parent_h: Option<f32>,
        clip: Option<[f32; 4]>,
        items: &mut Vec<Item>,
    ) {
        let fs = cx.fs;
        let cbw = cb[2] - cb[0];
        let w = s
            .style("width")
            .and_then(|v| len(v, fs, Some(cbw)))
            .unwrap_or(cbw);
        let h = parent_h
            .or_else(|| s.attr("height").and_then(|v| len(v, fs, None)))
            .unwrap_or(cb[3] - cb[1]);
        if w <= 0. || h <= 0. {
            return;
        }
        let (x, y) = (cb[0], cb[1]);
        let vb: Option<Vec<f32>> = s.attr("viewBox").map(|v| {
            v.split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect()
        });
        let mut body = String::new();
        for k in s.els() {
            body.push('<');
            body.push_str(&k.name);
            for (a, v) in &k.attrs {
                // Lengths in em (stroke widths) resolve against the svg font size.
                let v = match len(v, fs, None) {
                    Some(n) if v.ends_with("em") => format!("{n}"),
                    _ => v.clone(),
                };
                body.push_str(&format!(" {a}=\"{}\"", v.replace('"', "&quot;")));
            }
            if k.name == "line" {
                body.push_str(" stroke=\"black\"");
            }
            body.push_str("/>");
        }
        let (rect, view) = match vb {
            Some(vb) if vb.len() == 4 && vb[2] > 0. && vb[3] > 0. => {
                let par = s.attr("preserveAspectRatio").unwrap_or("xMidYMid meet");
                let (sx, sy, ox, oy) = if par.starts_with("none") {
                    (w / vb[2], h / vb[3], 0., 0.)
                } else {
                    let sc = if par.contains("slice") {
                        (w / vb[2]).max(h / vb[3])
                    } else {
                        (w / vb[2]).min(h / vb[3])
                    };
                    let fx = if par.contains("xMin") {
                        0.
                    } else if par.contains("xMax") {
                        1.
                    } else {
                        0.5
                    };
                    let fy = if par.contains("YMin") {
                        0.
                    } else if par.contains("YMax") {
                        1.
                    } else {
                        0.5
                    };
                    (sc, sc, fx * (w - vb[2] * sc), fy * (h - vb[3] * sc))
                };
                // Visible part: the svg viewport, clipped by an overflow:hidden parent.
                let mut r = [x, y, x + w, y + h];
                if let Some(c) = clip {
                    r = [
                        r[0].max(c[0]),
                        r[1].max(c[1]),
                        r[2].min(c[2]),
                        r[3].min(c[3]),
                    ];
                }
                if r[2] - r[0] <= 0.01 || r[3] - r[1] <= 0.01 {
                    return;
                }
                let ux = vb[0] + (r[0] - x - ox) / sx;
                let uy = vb[1] + (r[1] - y - oy) / sy;
                let view = [ux, uy, (r[2] - r[0]) / sx, (r[3] - r[1]) / sy];
                (r, view)
            }
            _ => ([x, y, x + w, y + h], [0., 0., w, h]),
        };
        let markup = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"none\">{body}</svg>",
            rect[2] - rect[0],
            rect[3] - rect[1],
            view[0],
            view[1],
            view[2],
            view[3],
        );
        items.push(Item::Svg {
            x: rect[0],
            y: rect[1],
            w: rect[2] - rect[0],
            h: rect[3] - rect[1],
            path: register_svg(markup),
            color: cx.color,
        });
    }

    /// `.vlist-t`: an inline-table whose first row's cell (`.vlist`, bottom
    /// aligned, height H) holds zero-height blocks shifted by `top`; each
    /// block's baseline sits `top + pstrut` below the table baseline.
    pub(super) fn vlist(&mut self, e: &El, cx: &Ctx) -> Bx {
        let rows: Vec<&El> = e.els().filter(|r| r.has("vlist-r")).collect();
        fn cell(r: &El, fs: f32) -> Option<(Option<f32>, &El)> {
            r.els()
                .find(|c| c.has("vlist"))
                .map(|c| (c.style("height").and_then(|v| len(v, fs, None)), c))
        }
        let mut out = Bx {
            lines: true,
            ..Default::default()
        };
        let Some((h, cell1)) = rows.first().and_then(|r| cell(r, cx.fs)) else {
            return out;
        };
        out.h = h.unwrap_or(0.);
        out.d = rows
            .get(1)
            .and_then(|r| cell(r, cx.fs))
            .and_then(|(d, _)| d)
            .unwrap_or(0.);
        struct Entry {
            ml: f32,
            mr: f32,
            y: f32,
            cx: Ctx,
            b: Bx,
        }
        let lay = |eng: &mut Self, w: &El, wcx: &Ctx| -> (f32, Bx) {
            let mut flow = Bx::default();
            let mut pstrut = 0.;
            for k in &w.kids {
                match k {
                    N::El(c) if c.has("pstrut") => {
                        pstrut = c
                            .style("height")
                            .and_then(|v| len(v, wcx.fs, None))
                            .unwrap_or(0.);
                    }
                    N::El(c) => {
                        let b = eng.el(c, wcx, &w.class, true);
                        flow.append(b);
                    }
                    N::Text(t) => eng.text(t, wcx, &mut flow),
                }
            }
            (pstrut, flow)
        };
        let mut entries = vec![];
        let wrappers: Vec<&El> = cell1.els().collect();
        for w in &wrappers {
            let mut wcx = cx.clone();
            self.apply(w, &cell1.class, &mut wcx);
            let fs = wcx.fs;
            let top = w.style("top").and_then(|v| len(v, fs, None)).unwrap_or(0.);
            let ml = w
                .style("margin-left")
                .and_then(|v| len(v, fs, None))
                .unwrap_or(0.);
            let mr = w
                .style("margin-right")
                .and_then(|v| len(v, fs, None))
                .unwrap_or(0.);
            let (pstrut, b) = lay(self, w, &wcx);
            entries.push(Entry {
                ml,
                mr,
                y: top + pstrut,
                cx: wcx,
                b,
            });
        }
        let cell_w = entries
            .iter()
            .fold(0f32, |a, en| a.max(en.ml + en.b.w + en.mr));
        for (en, w) in entries.iter_mut().zip(&wrappers) {
            if en.b.pct {
                en.cx.cb = Some(cell_w - en.ml - en.mr);
                en.b = lay(self, w, &en.cx).1;
            }
            let x = en.ml + en.cx.align * (cell_w - en.ml - en.mr - en.b.w);
            for mut it in std::mem::take(&mut en.b.items) {
                it.shift(x, en.y);
                out.items.push(it);
            }
        }
        out.w = cell_w;
        out
    }
}
