# P-016 cpui 自定义字体栈上限 8，且字节字体不自动挑斜体/同族面

- 现象（Phase-3 W2，2026-12-15）：KaTeX 有 20 个 ttf（Main/Math/AMS/Caligraphic/Fraktur/
  SansSerif/Script/Size1-4/Typewriter），不能一字体一 `FontKind`；若依赖 `Font::italic()`
  或粗体权重自动挑同族文件，`FontSpec::Bytes` 只会合成倾斜/加粗，不会切到 KaTeX_Math-Italic。
- 根因：`cpui::FontSet::MAX_STACKS = 8`，`FontSet::add` 的返回值就是栈下标
  `FontKind::Custom(0..7)`；`FontSet` 的 `stacks` 按插入顺序固定，Bytes 字体主要按 listed
  fallback 链找缺字，不负责按语义选斜体/花体。
- 修复 / 预防：`preview/fonts.rs::document_fonts()` 按固定顺序注册 8 个栈并导出常量
  `MATH_MAIN..MATH_TYPEWRITER`；解析器 `Font` 变体直接映射到对应栈（`math_font()`），
  `\mathbb/\mathcal/\mathfrak` 不再转 Unicode 数学字母（KaTeX 字体按 ASCII 码位出各体字形，
  ttf cmap 已核实）；`\text/\mathsf` 走系统 UI 字体。插入新自定义栈会改变下标，必须同步常量表
  与单测 `bundled_katex_font_loads_and_measures_in_cpui`（8 栈逐一量字形）。
- 复发记录：无。
