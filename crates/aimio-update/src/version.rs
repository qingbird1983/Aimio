//! 语义版本解析与比较（Q-062，ADR-0012）。
//!
//! 版本真源是发布 tag `vX.Y.Z`（里程碑制，standards/05）。只依赖三段整数 +
//! 可选 `-prerelease`；不引 semver crate——tag 格式受控，解析失败按"不是新版"
//! 处理（保守不弹更新）。

use std::cmp::Ordering;

/// 预发布标识：数字段按数值比较，字母段按字典序，数字段小于字母段（semver 规则）。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pre {
    Num(u64),
    Text(String),
}

/// 解析后的三段版本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// 预发布标识；外部只经 `parse` 构造，不直接改。
    pre: Vec<Pre>,
}

/// 解析 `vX.Y.Z[-pre]`（`v` 前缀可选；build 元数据 `+…` 忽略）。
pub fn parse(input: &str) -> Option<Version> {
    let trimmed = input.trim();
    let core = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let core = core.split('+').next()?;
    let (numbers, pre) = match core.split_once('-') {
        Some((numbers, pre)) => (numbers, Some(pre)),
        None => (core, None),
    };

    let mut parts = numbers.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }

    let mut pres = Vec::new();
    if let Some(pre) = pre {
        if pre.is_empty() {
            return None;
        }
        for item in pre.split('.') {
            if item.is_empty() {
                return None;
            }
            if let Ok(num) = item.parse() {
                pres.push(Pre::Num(num));
            } else if item.chars().all(|ch| ch.is_ascii_alphanumeric()) {
                pres.push(Pre::Text(item.to_owned()));
            } else {
                return None;
            }
        }
    }

    Some(Version {
        major,
        minor,
        patch,
        pre: pres,
    })
}

/// 语义比较：先三段数字，预发布版本小于正式版本，预发布之间逐标识符比较。
pub fn compare(a: &Version, b: &Version) -> Ordering {
    a.major
        .cmp(&b.major)
        .then(a.minor.cmp(&b.minor))
        .then(a.patch.cmp(&b.patch))
        .then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                for (x, y) in a.pre.iter().zip(b.pre.iter()) {
                    let ordering = match (x, y) {
                        (Pre::Num(x), Pre::Num(y)) => x.cmp(y),
                        (Pre::Text(x), Pre::Text(y)) => x.cmp(y),
                        (Pre::Num(_), Pre::Text(_)) => Ordering::Less,
                        (Pre::Text(_), Pre::Num(_)) => Ordering::Greater,
                    };
                    if ordering != Ordering::Equal {
                        return ordering;
                    }
                }
                a.pre.len().cmp(&b.pre.len())
            }
        })
}

/// `tag` 是否比 `current` 更新；任一解析失败都返回 `false`（保守不弹更新）。
pub fn is_newer(tag: &str, current: &str) -> bool {
    match (parse(tag), parse(current)) {
        (Some(tag), Some(current)) => compare(&tag, &current) == Ordering::Greater,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prefixed_and_bare_versions() {
        let v = parse("v0.2.0").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (0, 2, 0));
        assert!(v.pre.is_empty());
        assert_eq!(parse("1.2"), parse("1.2.0"));
        assert_eq!(parse("1.2.3+build.7"), parse("1.2.3"));
        assert_eq!(parse("V1.2.3"), None, "仅小写 v 是约定前缀");
        assert!(parse("release-1").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn parses_prerelease_identifiers() {
        let v = parse("0.3.0-beta.2").unwrap();
        assert_eq!(v.pre, vec![Pre::Text("beta".into()), Pre::Num(2)]);
        assert!(parse("0.3.0-beta..2").is_none());
        assert!(parse("0.3.0-").is_none());
        assert!(parse("0.3.0-bäta").is_none());
    }

    #[test]
    fn compares_numeric_fields() {
        let cases = [
            ("0.2.0", "0.1.0", Ordering::Greater),
            ("0.1.1", "0.1.0", Ordering::Greater),
            ("1.0.0", "0.9.9", Ordering::Greater),
            ("0.1.0", "0.1.0", Ordering::Equal),
            ("0.1", "0.1.0", Ordering::Equal),
            ("0.1.0", "0.2.0", Ordering::Less),
        ];
        for (a, b, expected) in cases {
            assert_eq!(
                compare(&parse(a).unwrap(), &parse(b).unwrap()),
                expected,
                "{a} vs {b}"
            );
        }
    }

    #[test]
    fn compares_prerelease_rules() {
        let cases = [
            ("0.3.0-alpha", "0.3.0", Ordering::Less, "预发布小于正式版"),
            ("0.3.0-alpha", "0.3.0-beta", Ordering::Less, "字母段字典序"),
            ("0.3.0-beta.2", "0.3.0-beta.1", Ordering::Greater, ""),
            (
                "0.3.0-beta.2",
                "0.3.0-beta.10",
                Ordering::Less,
                "数字段按数值比较",
            ),
            (
                "0.3.0-alpha.1",
                "0.3.0-alpha.beta",
                Ordering::Less,
                "数字段小于字母段",
            ),
            ("0.3.0-beta", "0.3.0-beta.1", Ordering::Less, "段数多者更大"),
        ];
        for case in cases {
            let expected = case.2;
            assert_eq!(
                compare(&parse(case.0).unwrap(), &parse(case.1).unwrap()),
                expected,
                "{} vs {}",
                case.0,
                case.1
            );
        }
    }

    #[test]
    fn is_newer_is_conservative_on_unparsable() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("latest", "0.1.0"), "tag 怪异时不报新版");
        assert!(!is_newer("v0.2.0", "not-a-version"));
    }
}
