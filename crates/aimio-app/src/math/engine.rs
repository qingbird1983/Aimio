use gpui_kit::gpui::*;

use super::dom::*;
use super::{Item, Math, SIZES};

pub(super) struct Engine<'a> {
    pub(super) ts: &'a WindowTextSystem,
    /// The `katexEqnNo` counter.
    pub(super) eqno: u32,
}

impl Engine<'_> {
    pub(super) fn root(&mut self, root: &El, display: bool, fs: f32, color: Hsla) -> Math {
        let cx = Ctx {
            fs,
            family: "KaTeX_Main",
            bold: false,
            italic: false,
            color,
            align: 0.,
            cb: None,
        };
        // The root strut of `.katex` (KaTeX_Main, line-height 1.2).
        let (asc_min, desc_min) = ((0.903 + 0.0125) * fs, (0.272 + 0.0125) * fs);
        let Some(html) = root.find("katex-html") else {
            return Math {
                width: 0.,
                ascent: asc_min,
                depth: desc_min,
                items: vec![],
                tag: None,
            };
        };
        let mut lines = vec![Bx::default()];
        let mut tag = None;
        for k in html.els() {
            if k.has("newline") {
                lines.push(Bx::default());
            } else if k.has("tag") {
                let b = self.el(k, &cx, &html.class, false);
                tag = Some(Box::new(Math {
                    width: b.w,
                    ascent: b.h,
                    depth: b.d,
                    items: b.items,
                    tag: None,
                }));
            } else {
                let b = self.el(k, &cx, &html.class, false);
                lines.last_mut().unwrap().append(b);
            }
        }
        let width = lines.iter().fold(0f32, |a, l| a.max(l.w));
        let align = if display { 0.5 } else { 0. };
        let mut items = vec![];
        let mut y = 0.;
        let mut ascent = 0.;
        let mut depth = 0.;
        for (i, mut l) in lines.into_iter().enumerate() {
            let (h, d) = (l.h.max(asc_min), l.d.max(desc_min));
            if i == 0 {
                ascent = h;
            } else {
                y += depth + h;
            }
            depth = d;
            let dx = align * (width - l.w);
            for it in &mut l.items {
                it.shift(dx, y);
            }
            items.append(&mut l.items);
        }
        Math {
            width,
            ascent,
            depth: y + depth,
            items,
            tag,
        }
    }

    pub(super) fn apply(&self, e: &El, parent: &[String], cx: &mut Ctx) {
        if e.has("sizing") || e.has("fontsize-ensurer") {
            let num = |p: &str| {
                e.class
                    .iter()
                    .find_map(|c| c.strip_prefix(p)?.parse::<usize>().ok())
            };
            if let (Some(a), Some(b)) = (num("reset-size"), num("size"))
                && (1..=11).contains(&a)
                && (1..=11).contains(&b)
            {
                cx.fs *= SIZES[b - 1] / SIZES[a - 1];
            }
        }
        for (cls, fam, bold, italic) in FONT_RULES {
            if e.any(cls) {
                if let Some(f) = fam {
                    cx.family = f;
                }
                if let Some(b) = bold {
                    cx.bold = *b;
                }
                if let Some(i) = italic {
                    cx.italic = *i;
                }
            }
        }
        if e.has("delimsizing") {
            for (c, f) in [
                ("size1", "KaTeX_Size1"),
                ("size2", "KaTeX_Size2"),
                ("size3", "KaTeX_Size3"),
                ("size4", "KaTeX_Size4"),
            ] {
                if e.has(c) {
                    cx.family = f;
                }
            }
        }
        if parent.iter().any(|c| c == "delim-size1") {
            cx.family = "KaTeX_Size1";
        } else if parent.iter().any(|c| c == "delim-size4") {
            cx.family = "KaTeX_Size4";
        }
        if e.has("op-symbol") {
            if e.has("small-op") {
                cx.family = "KaTeX_Size1";
            } else if e.has("large-op") {
                cx.family = "KaTeX_Size2";
            }
        }
        if let Some(c) = e.style("color").and_then(css_color) {
            cx.color = c;
        }
        if e.any(&["msupsub", "svg-align", "cd-label-left"]) {
            cx.align = 0.;
        } else if e.any(&["x-arrow", "mover", "munder"]) {
            cx.align = 0.5;
        } else if e.has("cd-label-right") {
            cx.align = 1.;
        }
        if e.has("vlist-t") {
            let p = |c: &str| parent.iter().any(|x| x == c);
            if p("mfrac") || p("op-limits") || p("accent") || p("col-align-c") {
                cx.align = 0.5;
            } else if p("col-align-l") {
                cx.align = 0.;
            } else if p("col-align-r") {
                cx.align = 1.;
            }
        }
    }

    pub(super) fn text(&mut self, t: &str, cx: &Ctx, out: &mut Bx) {
        if t.is_empty() {
            return;
        }
        let fallbacks = if cfg!(target_os = "windows") {
            vec!["Microsoft YaHei".into(), "PingFang SC".into()]
        } else if cfg!(target_os = "macos") {
            vec!["PingFang SC".into()]
        } else {
            vec!["Noto Sans CJK SC".into(), "PingFang SC".into()]
        };
        let font = Font {
            family: cx.family.into(),
            features: FontFeatures::default(),
            fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
            weight: if cx.bold {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            },
            style: if cx.italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
        };
        let run = TextRun {
            len: t.len(),
            font,
            color: cx.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = self
            .ts
            .shape_line(SharedString::from(t.to_string()), px(cx.fs), &[run], None);
        let (asc, desc) = (f32::from(line.ascent), f32::from(line.descent));
        // The inline box of `line-height: 1.2`.
        let half = (1.2 * cx.fs - asc - desc) / 2.;
        let w = f32::from(line.width);
        out.items.push(Item::Text {
            x: out.w,
            y: 0.,
            line,
        });
        out.w += w;
        out.h = out.h.max(asc + half);
        out.d = out.d.max(desc + half);
        out.lines = true;
    }

    pub(super) fn el(&mut self, e: &El, pcx: &Ctx, parent: &[String], atomic: bool) -> Bx {
        let mut cx = pcx.clone();
        self.apply(e, parent, &mut cx);
        if e.name == "svg" || e.has("vlist-s") || e.has("mathml") {
            return Bx::default();
        }
        if e.has("vlist-t") {
            return self.vlist(e, &cx);
        }
        let fs = cx.fs;
        let ib = atomic || e.any(INLINE_BLOCK);
        let block = e.has("overlay");

        // Margins, padding and borders.
        let (mut ml, mut mr) = (0., 0.);
        if e.has("root") && parent.iter().any(|c| c == "sqrt") {
            (ml, mr) = (0.277_777_8 * fs, -0.555_555_6 * fs);
        }
        if e.has("angl") {
            mr = 0.03889 * fs;
        }
        if e.has("cancel-lap") {
            (ml, mr) = (-0.2 * fs, -0.2 * fs);
        }
        if let Some(m) = e.style("margin") {
            let s = sides(m);
            ml = len(s[3], fs, cx.cb).unwrap_or(0.);
            mr = len(s[1], fs, cx.cb).unwrap_or(0.);
        }
        if let Some(v) = e.style("margin-left").and_then(|v| len(v, fs, cx.cb)) {
            ml = v;
        }
        if let Some(v) = e.style("margin-right").and_then(|v| len(v, fs, cx.cb)) {
            mr = v;
        }
        let (mut pl, mut pr) = (0., 0.);
        for (c, l, r) in [
            ("x-arrow-pad", 0.5, 0.5),
            ("cd-arrow-pad", 0.27778, 0.55556),
            ("boxpad", 0.3, 0.3),
            ("cancel-pad", 0.2, 0.2),
            ("anglpad", 0.03889, 0.03889),
        ] {
            if e.has(c) {
                (pl, pr) = (l * fs, r * fs);
            }
        }
        if let Some(v) = e.style("padding-left").and_then(|v| len(v, fs, cx.cb)) {
            pl = v;
        }
        if let Some(v) = e.style("padding-right").and_then(|v| len(v, fs, cx.cb)) {
            pr = v;
        }
        // [top, right, bottom, left] widths and styles (0 none, 1 solid, 2 dashed).
        let mut bw = [0f32; 4];
        let mut bs = [0u8; 4];
        let mut border_box = false;
        if e.any(&["frac-line", "overline-line", "underline-line", "hline"]) {
            bs[2] = 1;
        }
        if e.has("hdashline") {
            bs[2] = 2;
        }
        if e.has("rule") {
            bs = [1; 4];
        }
        if e.any(&["fbox", "fcolorbox"]) {
            bw = [0.04 * fs; 4];
            bs = [1; 4];
            border_box = true;
        }
        if e.has("sout") {
            bw[2] = 0.08 * fs;
            bs[2] = 1;
        }
        if e.has("angl") {
            bw[0] = 0.049 * fs;
            bw[1] = 0.049 * fs;
            bs[0] = 1;
            bs[1] = 1;
            border_box = true;
        }
        let style_of = |v: &str| match v {
            "solid" => 1,
            "dashed" => 2,
            _ => 0,
        };
        if let Some(v) = e.style("border-style") {
            let s = sides(v);
            for i in 0..4 {
                bs[i] = style_of(s[i]);
            }
        }
        if let Some(v) = e.style("border-width") {
            let s = sides(v);
            for i in 0..4 {
                bw[i] = len(s[i], fs, None).unwrap_or(0.);
            }
        }
        let mut bcolor = cx.color;
        if let Some(c) = e.style("border-color").and_then(css_color) {
            bcolor = c;
        }
        for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
            if let Some(v) = e
                .style(&format!("border-{side}-width"))
                .and_then(|v| len(v, fs, None))
            {
                bw[i] = v;
            }
            if let Some(v) = e.style(&format!("border-{side}-style")) {
                bs[i] = style_of(v);
            }
        }
        for i in 0..4 {
            bw[i] = if bs[i] == 0 { 0. } else { snap(bw[i]) };
        }

        // In-flow children.
        let lap = e.any(&["llap", "rlap", "clap"]);
        let mut flow = Bx::default();
        if e.has("eqn-num") {
            // `.eqn-num::before { counter-increment: katexEqnNo; content: "(" counter(katexEqnNo) ")" }`
            self.eqno += 1;
            self.text(&format!("({})", self.eqno), &cx, &mut flow);
        }
        for k in &e.kids {
            match k {
                N::Text(t) => self.text(t, &cx, &mut flow),
                N::El(c) => {
                    if c.name == "svg" || c.any(ABS) || (lap && c.has("inner")) {
                        continue;
                    }
                    let b = self.el(c, &cx, &e.class, false);
                    let is_block = c.has("overlay");
                    let lines = flow.lines;
                    flow.append(b);
                    if is_block {
                        flow.lines = lines;
                    }
                }
            }
        }
        let content_lines = flow.lines;
        if lap && let Some(inner) = e.els().find(|c| c.has("inner")) {
            let mut b = self.el(inner, &cx, &e.class, false);
            let dx = if e.has("llap") {
                -b.w
            } else if e.has("clap") {
                -b.w / 2.
            } else {
                0.
            };
            for it in &mut b.items {
                it.shift(flow.w + dx, 0.);
            }
            flow.items.append(&mut b.items);
            flow.h = flow.h.max(b.h);
            flow.d = flow.d.max(b.d);
        }

        // Width.
        let mut pct = flow.pct;
        let mut cw = flow.w;
        if ib || block {
            let hpad = pl + pr + bw[1] + bw[3];
            let mut width = e.style("width").and_then(|v| len(v, fs, cx.cb));
            if e.style("width").is_some_and(|v| v.ends_with('%')) && cx.cb.is_none() {
                pct = true;
            }
            if width.is_none() && e.any(FULL_WIDTH) {
                match cx.cb {
                    Some(w) => width = Some(if border_box { w } else { w - hpad }),
                    None => pct = true,
                }
            }
            if e.has("thinbox") {
                width = Some(0.);
            }
            if e.has("nulldelimiter") {
                width = Some(0.12 * fs);
            }
            if let Some(w) = width {
                cw = if border_box && !e.any(FULL_WIDTH) {
                    w - hpad
                } else {
                    w
                };
                if border_box && e.any(FULL_WIDTH) {
                    cw = w - hpad;
                }
            } else if pct && e.any(FULL_WIDTH) {
                cw = 0.;
            }
            let mut minw = e
                .style("min-width")
                .and_then(|v| len(v, fs, cx.cb))
                .unwrap_or(0.);
            if e.has("vertical-separator") {
                minw = minw.max(1.);
            }
            cw = cw.max(minw);
        }
        if e.has("accent-body") && !e.has("accent-full") {
            cw = 0.;
        }
        if lap || (e.has("mtr-glue") && ib) {
            cw = 0.;
        }

        // Vertical extent.
        let (mut top, mut bottom) = if (ib || block) && !content_lines {
            let mut hgt = e
                .style("height")
                .and_then(|v| len(v, fs, None))
                .unwrap_or(flow.h);
            if e.any(&[
                "frac-line",
                "overline-line",
                "underline-line",
                "hline",
                "hdashline",
                "rule",
            ]) {
                hgt = hgt.max(1.);
            }
            let total = if border_box {
                hgt.max(bw[0] + bw[2])
            } else {
                hgt + bw[0] + bw[2]
            };
            (-total, 0.)
        } else {
            (-flow.h, flow.d)
        };
        let x0 = ml;
        let x1 = ml + bw[3] + pl + cw + pr + bw[1];
        let content_x = ml + bw[3] + pl;
        let mut items = vec![];
        if let Some(c) = e.style("background-color").and_then(css_color) {
            items.push(Item::Rect {
                x: x0,
                y: top,
                w: x1 - x0,
                h: bottom - top,
                color: c,
            });
        }
        for mut it in flow.items {
            it.shift(content_x, 0.);
            items.push(it);
        }
        self.borders(&mut items, [x0, top, x1, bottom], bw, bs, bcolor);

        // Absolutely positioned children: SVGs and stretchy pieces.
        let pad_box = [ml + bw[3], top + bw[0], x1 - bw[1], bottom - bw[2]];
        let clip = e.any(&["hide-tail", "stretchy"]).then_some(pad_box);
        let own_h = e.style("height").and_then(|v| len(v, fs, None));
        for c in e.els() {
            if c.name == "svg" {
                self.svg(c, &cx, pad_box, own_h, clip, &mut items);
            } else if c.any(ABS) {
                let pw = pad_box[2] - pad_box[0];
                let (f, at) = if c.has("halfarrow-left") {
                    (0.502, 0.)
                } else if c.has("halfarrow-right") {
                    (0.502, 1.)
                } else if c.has("brace-left") {
                    (0.251, 0.)
                } else if c.has("brace-center") {
                    (0.5, -1.)
                } else {
                    (0.251, 1.)
                };
                let w = pw * f;
                let x = if at < 0. {
                    pad_box[0] + pw * 0.25
                } else {
                    pad_box[0] + at * (pw - w)
                };
                let mut ccx = cx.clone();
                self.apply(c, &e.class, &mut ccx);
                let h = c.style("height").and_then(|v| len(v, ccx.fs, None));
                let r = [x, pad_box[1], x + w, pad_box[1] + h.unwrap_or(0.)];
                for s in c.els().filter(|s| s.name == "svg") {
                    self.svg(s, &ccx, r, h, Some(r), &mut items);
                }
            }
        }

        // vertical-align shifts the baseline; position: relative offsets paint only.
        let mut v = e
            .style("vertical-align")
            .and_then(|v| len(v, fs, None))
            .unwrap_or(0.);
        if !ib && !block && e.style("vertical-align").is_none() {
            v = 0.;
        }
        let dx = e
            .style("left")
            .and_then(|v| len(v, fs, cx.cb))
            .or_else(|| e.style("right").and_then(|v| len(v, fs, cx.cb)).map(|r| -r))
            .unwrap_or(0.);
        let dy = e
            .style("top")
            .and_then(|v| len(v, fs, None))
            .or_else(|| e.style("bottom").and_then(|v| len(v, fs, None)).map(|b| -b))
            .unwrap_or(0.);
        if v != 0. || dx != 0. || dy != 0. {
            for it in &mut items {
                it.shift(dx, dy - v);
            }
        }
        top -= v;
        bottom -= v;
        Bx {
            w: x1 + mr,
            h: -top,
            d: bottom,
            items,
            lines: ib || block || content_lines || ml != 0. || mr != 0. || pl != 0. || pr != 0.,
            pct,
        }
    }
}
