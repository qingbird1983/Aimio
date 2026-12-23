//! 饼图布局与绘制项：扇区多边形、标题、图例（色块 + 名称 + showData 数值）。

use crate::media::diagram::Rect;
use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;

use super::layout::{DrawItem, push_centered_block, single_line, wrap_text};
use super::parse::Pie;

pub(super) fn layout_pie(
    pie: &Pie,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
    let dc = &colors.diagram;
    let radius = spec.pie_radius;
    let mut items: Vec<DrawItem> = Vec::new();
    let title_block = pie
        .title
        .as_deref()
        .filter(|title| !title.is_empty())
        .map(|title| wrap_text(title, spec.font_size * 1.1, 320.0, system));
    let title_h = title_block
        .as_ref()
        .map_or(0.0, |block| block.height + 10.0);
    let center_y = title_h + radius;
    let legend_x = radius * 2.0 + 24.0;
    let total: f64 = pie.slices.iter().map(|(_, value)| *value).sum();
    let mut legend_items: Vec<DrawItem> = Vec::new();
    let mut legend_height = 0.0f32;
    let mut max_legend_width = 0.0f32;
    for (index, (name, value)) in pie.slices.iter().enumerate() {
        let swatch = spec.legend_swatch;
        let row_h = (spec.font_size * 1.6).max(swatch + 8.0);
        let y = index as f32 * row_h;
        let color = dc.palette[index % dc.palette.len()];
        legend_items.push(DrawItem::Fill {
            rect: Rect::new(legend_x, y + 4.0, swatch, swatch),
            radius: 2.0,
            color,
        });
        let label_text = if pie.show_data {
            format!("{name}: {}", format_value(*value))
        } else {
            name.clone()
        };
        let block = single_line(&label_text, spec.font_size, system);
        max_legend_width = max_legend_width.max(block.width);
        let legend_offset =
            super::layout::baseline_offset(spec.font_size, block.line_height, system);
        if let Some((line, _)) = block.lines.first() {
            legend_items.push(DrawItem::Text {
                x: legend_x + swatch + 8.0,
                baseline: y + 4.0 + legend_offset - 1.0,
                text: line.clone(),
                size: spec.font_size,
                color: colors.text,
                bold: false,
                background: None,
            });
        }
        legend_height = y + row_h;
    }
    let natural_width = legend_x + spec.legend_swatch + 8.0 + max_legend_width + 8.0;
    let natural_height = center_y + radius + 4.0;
    let total_width = natural_width.max(radius * 2.0 + 2.0);
    if let Some(block) = &title_block {
        push_centered_block(
            &mut items,
            block,
            total_width / 2.0,
            block.height / 2.0,
            colors.text,
            true,
            None,
            system,
        );
    }
    // 扇区：从 12 点顺时针。
    if total > 0.0 {
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for (index, (_, value)) in pie.slices.iter().enumerate() {
            let portion = (*value / total) as f32;
            let sweep = portion * std::f32::consts::TAU;
            if sweep <= f32::EPSILON {
                continue;
            }
            let steps = ((portion * 48.0).ceil() as usize).max(3);
            let mut points = Vec::with_capacity(steps + 1);
            points.push((radius, center_y));
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let a = angle + sweep * t;
                points.push((radius + radius * a.cos(), center_y + radius * a.sin()));
            }
            items.push(DrawItem::Polygon {
                points,
                color: dc.palette[index % dc.palette.len()],
            });
            angle += sweep;
        }
    } else {
        // 数值全 0：画空圆描边占位。
        let points: Vec<(f32, f32)> = (0..32)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 32.0;
                (radius + radius * a.cos(), center_y + radius * a.sin())
            })
            .collect();
        items.push(DrawItem::Lines {
            lines: super::layout::segments(&points, true),
            width: 1.25,
            color: dc.node_border,
        });
    }
    items.extend(legend_items);
    let height = natural_height.max(title_h + legend_height + 4.0);
    (items, total_width, height)
}

fn format_value(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.2}")
    }
}
