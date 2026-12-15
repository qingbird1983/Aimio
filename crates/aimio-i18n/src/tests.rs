//! catalog 校验与 `t!` 行为测试。
//!
//! catalog 校验直接调用 crate 内私有函数，因此测试放在 crate 内。

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast;

use super::*;

/// 一个 catalog 里每条消息的 id 与用到的变量。
type Messages = BTreeMap<String, BTreeSet<String>>;

fn pattern_vars(pattern: &ast::Pattern<&str>, vars: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            expression_vars(expression, vars);
        }
    }
}

fn expression_vars(expression: &ast::Expression<&str>, vars: &mut BTreeSet<String>) {
    match expression {
        ast::Expression::Select { selector, variants } => {
            inline_vars(selector, vars);
            for variant in variants {
                pattern_vars(&variant.value, vars);
            }
        }
        ast::Expression::Inline(inline) => inline_vars(inline, vars),
    }
}

fn inline_vars(inline: &ast::InlineExpression<&str>, vars: &mut BTreeSet<String>) {
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_owned());
        }
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                inline_vars(argument, vars);
            }
            for argument in &arguments.named {
                inline_vars(&argument.value, vars);
            }
        }
        ast::InlineExpression::Placeable { expression } => expression_vars(expression, vars),
        _ => {}
    }
}

/// 解析一种语言的全部文件；语法错误直接让测试失败。
fn messages(locale: Locale) -> Messages {
    let mut all = Messages::new();
    for (file, source) in catalog::sources(locale) {
        let resource = fluent_syntax::parser::parse(source)
            .unwrap_or_else(|(_, errors)| panic!("{}/{file}.ftl：{errors:?}", locale.tag()));
        for entry in resource.body {
            let ast::Entry::Message(message) = entry else {
                continue;
            };
            let name = message.id.name;
            let mut vars = BTreeSet::new();
            if let Some(value) = &message.value {
                pattern_vars(value, &mut vars);
            }
            for attribute in &message.attributes {
                pattern_vars(&attribute.value, &mut vars);
            }
            assert!(
                all.insert(name.to_owned(), vars).is_none(),
                "{}/{file}.ftl：重复的消息 id {name}",
                locale.tag()
            );
        }
    }
    all
}

#[test]
fn every_language_defines_the_same_messages_with_the_same_variables() {
    let source = messages(Locale::SOURCE);
    assert!(!source.is_empty());
    for locale in Locale::ALL {
        if locale == Locale::SOURCE {
            continue;
        }
        let other = messages(locale);
        assert_eq!(
            other.keys().collect::<BTreeSet<_>>(),
            source.keys().collect::<BTreeSet<_>>(),
            "{} 与源语言的 id 集合不一致",
            locale.tag()
        );
        for (id, expected) in &source {
            assert_eq!(other[id], *expected, "{}：{id} 的变量不一致", locale.tag());
        }
    }
}

#[test]
fn lookup_and_language_switch() {
    set_locale(Locale::ZhCn);
    assert_eq!(t!("menu-save"), "保存");
    assert!(t!("commands-translate-progress", done = 1_i64, total = 2_i64).contains('1'));

    set_locale(Locale::EnUs);
    assert_eq!(t!("menu-save"), "Save");
    // 源语言没有的 id 原样返回，不退化成空串。
    assert_eq!(t!("no-such-message"), "no-such-message");
    // 动态 id 与宏共用同一 catalog。
    assert_eq!(tr("menu-save"), "Save");

    set_locale(Locale::ZhCn);
}
