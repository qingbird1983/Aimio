//! L3 列表标记纯函数（原 app `preview/md_list.rs::ordered_label`）。

/// 有序列表标记文本：层级 %3 → 十进制 / 小写字母 / 小写罗马数字。
pub fn ordered_label(ordinal: u32, level: usize) -> String {
    let n = ordinal.max(1);
    match level % 3 {
        1 => {
            let mut n = n;
            let mut out = String::new();
            while n > 0 {
                n -= 1;
                out.insert(0, (b'a' + (n % 26) as u8) as char);
                n /= 26;
            }
            format!("{out}.")
        }
        2 => {
            let mut n = n;
            let mut out = String::new();
            for (value, digit) in [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ] {
                while n >= value {
                    out.push_str(digit);
                    n -= value;
                }
            }
            format!("{out}.")
        }
        _ => format!("{n}."),
    }
}
