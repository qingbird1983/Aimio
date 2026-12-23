//! 公式布局：分式、根号、上下标、上下限与可扩展箭头。
//!
//! Adapted from plinth-typeset/src/math.rs (Apache-2.0, see licenses/plinth/).

use crate::scene::Rect;

use super::super::tex::{Accent, Arrow, Class, Node};
use super::support::{italic_letter, polyline};
use super::{Env, Laid, Level, Line, Math, MathBox, MathItem};

impl Math<'_> {
    /// 排分式 `num / den`；`bar` 为假时排成 `\binom` 的无横线形式（两边加圆括号）。
    pub(super) fn frac(
        &mut self,
        num: &Node,
        den: &Node,
        bar: bool,
        force: Option<bool>,
        env: Env,
    ) -> Laid {
        let level = match (force, env.level) {
            (Some(true), _) => Level::Display,
            (Some(false), Level::Display) => Level::Text,
            (_, level) => level,
        };
        let inner = Env {
            level: level.frac(),
            ..env
        };
        let n = self.node(num, inner).b;
        let d = self.node(den, inner).b;
        let (s, t, axis) = (self.size(level), self.rule(level), self.axis(level));
        let display = level == Level::Display;
        let pad = s * 0.12;
        // 上下留白取自 TeX 的分数参数（单位 em）：display 上 0.677/下 0.686，其余 0.394/0.345。
        let w = n.w.max(d.w) + pad * 2.0;
        let (mut u, mut v) = if display {
            (s * 0.677, s * 0.686)
        } else {
            (s * 0.394, s * 0.345)
        };
        if bar {
            let gap = if display { t * 3.0 } else { t };
            u = u.max(axis + t / 2.0 + gap + n.desc);
            v = v.max(d.asc - axis + t / 2.0 + gap);
        } else {
            let clear = if display { t * 7.0 } else { t * 3.0 };
            let gap = (u - n.desc) - (d.asc - v);
            if gap < clear {
                u += (clear - gap) / 2.0;
                v += (clear - gap) / 2.0;
            }
        }
        let mut out = MathBox::default();
        let (nw, dw) = (n.w, d.w);
        out.put(n, (w - nw) / 2.0, -u);
        out.put(d, (w - dw) / 2.0, v);
        out.w = w;
        if bar {
            out.items.push(MathItem::Fill {
                rect: Rect::new(pad / 2.0, -axis - t / 2.0, w - pad, t),
                color: env.color,
                radius: 0.0,
            });
            out.asc = out.asc.max(axis + t);
        }
        if !bar {
            // `\binom`：两边加圆括号。
            let target = self.fence_height(&out, level);
            let env = Env { level, ..env };
            let left = self.delimiter("(", target, env);
            let right = self.delimiter(")", target, env);
            let mut wrapped = MathBox::default();
            let lw = left.w;
            wrapped.put(left, 0.0, 0.0);
            wrapped.put(out, lw, 0.0);
            let x = wrapped.w;
            wrapped.put(right, x, 0.0);
            return Laid::new(wrapped, Class::Ord);
        }
        Laid::new(out, Class::Ord)
    }

    /// 排根号 `body`；`index` 是开方次数（`\sqrt[3]` 里的 `3`）。
    pub(super) fn sqrt(&mut self, index: Option<&Node>, body: &Node, env: Env) -> Laid {
        let b = self.node(body, env).b;
        let (s, t) = (self.size(env.level), self.rule(env.level));
        let phi = if env.level == Level::Display {
            s * 0.25
        } else {
            t
        };
        let clearance = t + phi / 4.0;
        let body_top = b.asc.max(s * 0.45);
        let top = -(body_top + clearance) - t / 2.0;
        let bottom = b.desc.max(s * 0.05) + s * 0.05;
        let h = bottom - top;
        let rw = (s * 0.42 + h * 0.12).min(s * 0.9);
        // 开方次数：小两级，放在根号左上，宽了就把根号往右挪。
        let index = index.map(|i| {
            self.node(
                i,
                Env {
                    level: Level::Tiny,
                    ..env
                },
            )
            .b
        });
        let shift = index.as_ref().map_or(0.0, |i| (i.w - rw * 0.55).max(0.0));
        let x = |v: f32| v + shift;
        let p0 = (x(0.0), top + h * 0.62);
        let p1 = (x(rw * 0.22), top + h * 0.54);
        let p2 = (x(rw * 0.5), bottom);
        let p3 = (x(rw), top);
        let end = x(rw) + s * 0.08 + b.w + s * 0.06;
        let mut out = MathBox::default();
        let body_x = x(rw) + s * 0.08;
        out.put(b, body_x, 0.0);
        out.items.push(MathItem::strokes(
            polyline(&[p0, p1, p2, p3, (end, p3.1)]),
            t,
            env.color,
        ));
        out.items
            .push(MathItem::strokes(polyline(&[p1, p2]), t * 1.9, env.color));
        if let Some(i) = index {
            let y = top + h * 0.5 - i.desc;
            let ix = x(rw * 0.55) - i.w;
            out.put(i, ix, y);
        }
        out.w = out.w.max(end);
        out.asc = out.asc.max(-top + t);
        out.desc = out.desc.max(bottom);
        Laid::new(out, Class::Ord)
    }

    /// 排上下标：`base` 后面接上标 `sup`、下标 `sub`。
    pub(super) fn scripts(
        &mut self,
        base: &Node,
        sup: Option<&Node>,
        sub: Option<&Node>,
        env: Env,
    ) -> Laid {
        // 大运算符、`\overbrace` 这类的上下标放在正上下方。
        let stacked = match base {
            Node::Op(_, _, limits) => limits.unwrap_or(env.level == Level::Display),
            Node::Accent(Accent::OverBrace | Accent::UnderBrace, _) => true,
            _ => false,
        };
        let laid = self.node(base, env);
        let s = self.size(env.level);
        if stacked {
            let gap = s * 0.15;
            return Laid::new(self.limits(laid.b, sup, sub, gap, env), laid.class);
        }
        let b = laid.b;
        let script = Env {
            level: env.level.script(),
            ..env
        };
        let ss = self.size(script.level);
        let t = self.rule(env.level);
        let up = sup.map(|n| self.node(n, script).b);
        let down = sub.map(|n| self.node(n, script).b);
        let mut u = 0.0;
        let mut v = 0.0;
        // 上标至少抬起、下标至少下沉的比例（相对字号）取自 TeX 的上下标参数。
        if let Some(up) = &up {
            let min = if env.level == Level::Display {
                0.413
            } else {
                0.363
            };
            u = (b.asc - ss * 0.38).max(s * min).max(up.desc + s * 0.11);
        }
        if let Some(down) = &down {
            v = (b.desc + ss * 0.05).max(s * 0.15).max(down.asc - s * 0.36);
        }
        if let (Some(up), Some(down)) = (&up, &down) {
            v = v.max(s * 0.247);
            let gap = (u - up.desc) - (down.asc - v);
            if gap < t * 4.0 {
                v += t * 4.0 - gap;
                let psi = s * 0.36 - (u - up.desc);
                if psi > 0.0 {
                    u += psi;
                    v -= psi;
                }
            }
        }
        // 斜体字母右上角往外伸，上标往右挪一点。
        let kern = if italic_letter(base) { s * 0.05 } else { 0.0 };
        let bw = b.w;
        let mut out = MathBox::default();
        out.put(b, 0.0, 0.0);
        let mut right: f32 = bw;
        if let Some(up) = up {
            right = right.max(bw + kern + up.w);
            out.put(up, bw + kern, -u);
        }
        if let Some(down) = down {
            right = right.max(bw + down.w);
            out.put(down, bw, v);
        }
        out.w = right + s * 0.05;
        Laid::new(out, laid.class)
    }

    /// 上下限放在 `base` 的正上方、正下方（`\sum_{i=1}^n`、`\overset`）。
    pub(super) fn limits(
        &mut self,
        base: MathBox,
        over: Option<&Node>,
        under: Option<&Node>,
        gap: f32,
        env: Env,
    ) -> MathBox {
        let script = Env {
            level: env.level.script(),
            ..env
        };
        let over = over.map(|n| self.node(n, script).b);
        let under = under.map(|n| self.node(n, script).b);
        self.stack_boxes(base, over, under, gap, env)
    }

    fn stack_boxes(
        &self,
        base: MathBox,
        over: Option<MathBox>,
        under: Option<MathBox>,
        gap: f32,
        env: Env,
    ) -> MathBox {
        let s = self.size(env.level);
        let w = base
            .w
            .max(over.as_ref().map_or(0.0, |b| b.w))
            .max(under.as_ref().map_or(0.0, |b| b.w));
        let (base_asc, base_desc, bw) = (base.asc, base.desc, base.w);
        let mut out = MathBox::default();
        out.put(base, (w - bw) / 2.0, 0.0);
        if let Some(o) = over {
            let y = -(base_asc + gap.max(s * 0.2 - o.desc) + o.desc);
            let ow = o.w;
            out.put(o, (w - ow) / 2.0, y);
            out.asc += s * 0.05;
        }
        if let Some(u) = under {
            let y = base_desc + gap.max(s * 0.6 - u.asc).min(s * 0.4) + u.asc;
            let uw = u.w;
            out.put(u, (w - uw) / 2.0, y);
            out.desc += s * 0.05;
        }
        out.w = w;
        out
    }

    /// `\xrightarrow[下]{上}` 这类可随标签伸缩的关系箭头。
    pub(super) fn extensible_arrow(
        &mut self,
        arrow: Arrow,
        over: &Node,
        under: Option<&Node>,
        env: Env,
    ) -> Laid {
        let script = Env {
            level: env.level.script(),
            ..env
        };
        let over = self.node(over, script).b;
        let under = under.map(|node| self.node(node, script).b);
        let size = self.size(env.level);
        let width = (size * 1.35).max(over.w.max(under.as_ref().map_or(0.0, |b| b.w)) + size * 0.5);
        let axis = -self.axis(env.level);
        let head = size * 0.24;
        let half = size * 0.12;
        let inset = self.rule(env.level) / 2.0;
        let right = width - inset;
        let mut strokes: Vec<Line> = Vec::new();
        let mut shaft = |y| {
            strokes.push(Line {
                x0: inset,
                y0: y,
                x1: right,
                y1: y,
            });
        };
        let single = matches!(
            arrow,
            Arrow::Left | Arrow::Right | Arrow::Both | Arrow::Mapsto
        );
        if single {
            shaft(axis);
        } else {
            shaft(axis - half);
            shaft(axis + half);
        }
        let mut tip = |x, y, inward, upper, lower| {
            if upper {
                strokes.push(Line {
                    x0: x,
                    y0: y,
                    x1: x + inward * head,
                    y1: y - half,
                });
            }
            if lower {
                strokes.push(Line {
                    x0: x,
                    y0: y,
                    x1: x + inward * head,
                    y1: y + half,
                });
            }
        };
        match arrow {
            Arrow::Right | Arrow::Mapsto => tip(right, axis, -1.0, true, true),
            Arrow::Left => tip(inset, axis, 1.0, true, true),
            Arrow::Both | Arrow::DoubleBoth => {
                tip(inset, axis, 1.0, true, true);
                tip(right, axis, -1.0, true, true);
            }
            Arrow::DoubleRight => tip(right, axis, -1.0, true, true),
            Arrow::DoubleLeft => tip(inset, axis, 1.0, true, true),
            Arrow::RightLeft | Arrow::RightLeftHarpoons => {
                let full = arrow == Arrow::RightLeft;
                tip(right, axis - half, -1.0, true, full);
                tip(inset, axis + half, 1.0, full, true);
            }
            Arrow::LeftRight | Arrow::LeftRightHarpoons => {
                let full = arrow == Arrow::LeftRight;
                tip(inset, axis - half, 1.0, true, full);
                tip(right, axis + half, -1.0, full, true);
            }
            Arrow::Equal => {}
        }
        if arrow == Arrow::Mapsto {
            strokes.push(Line {
                x0: inset,
                y0: axis - half,
                x1: inset,
                y1: axis + half,
            });
        }
        let extent = if single { half } else { half * 2.0 };
        let base = MathBox {
            w: width,
            asc: -axis + extent + inset,
            desc: (axis + extent + inset).max(0.0),
            items: vec![MathItem::strokes(strokes, 2.0 * inset, env.color)],
        };
        Laid::new(
            self.stack_boxes(base, Some(over), under, size * 0.1, env),
            Class::Rel,
        )
    }
}
