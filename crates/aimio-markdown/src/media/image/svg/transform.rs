//! SVG `transform` 属性解析（自 `geom.rs` 拆出，源文件 600 行上限，standards/08 §4）。

use super::SvgError;
use super::geom::{Mat, parse_numbers};

pub(crate) fn transform_of(node: &roxmltree::Node<'_, '_>) -> Result<Option<Mat>, SvgError> {
    let Some(raw) = node.attribute("transform") else {
        return Ok(None);
    };
    let mut mat = Mat::IDENTITY;
    let bytes = raw.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b',') {
            at += 1;
        }
        if at >= bytes.len() {
            break;
        }
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_alphabetic() {
            at += 1;
        }
        let name = &raw[start..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] != b'(' {
            return Err(SvgError::Invalid(format!("transform {name}")));
        }
        let close = raw[at..]
            .find(')')
            .map(|i| at + i)
            .ok_or_else(|| SvgError::Invalid("transform paren".into()))?;
        let args = parse_numbers(&raw[at + 1..close])?;
        at = close + 1;
        let local = match name {
            "translate" => {
                let tx = args.first().copied().unwrap_or(0.0);
                let ty = args.get(1).copied().unwrap_or(0.0);
                Mat {
                    e: tx,
                    f: ty,
                    ..Mat::IDENTITY
                }
            }
            "scale" => {
                let sx = args.first().copied().unwrap_or(1.0);
                let sy = args.get(1).copied().unwrap_or(sx);
                Mat {
                    a: sx,
                    d: sy,
                    ..Mat::IDENTITY
                }
            }
            "rotate" => {
                let deg = args.first().copied().unwrap_or(0.0).to_radians();
                let (cos, sin) = (deg.cos(), deg.sin());
                let rot = Mat {
                    a: cos,
                    b: sin,
                    c: -sin,
                    d: cos,
                    ..Mat::IDENTITY
                };
                if let (Some(cx), Some(cy)) = (args.get(1).copied(), args.get(2).copied()) {
                    let to = Mat {
                        e: cx,
                        f: cy,
                        ..Mat::IDENTITY
                    };
                    let back = Mat {
                        e: -cx,
                        f: -cy,
                        ..Mat::IDENTITY
                    };
                    to.mul(rot).mul(back)
                } else {
                    rot
                }
            }
            "matrix" if args.len() >= 6 => Mat {
                a: args[0],
                b: args[1],
                c: args[2],
                d: args[3],
                e: args[4],
                f: args[5],
            },
            _ => return Err(SvgError::Unsupported(format!("transform {name}"))),
        };
        mat = mat.mul(local);
    }
    Ok(Some(mat))
}
