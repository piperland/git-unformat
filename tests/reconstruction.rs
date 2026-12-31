use git_unformat::engine::{Outcome, clean};
use std::path::Path;

fn check(name: &str, base: &str, mixed: &str, expected: &str) {
    assert_eq!(
        clean(Path::new(name), base, mixed),
        Outcome::Cleaned(expected.to_owned())
    );
}
#[test]
fn same_line_noise() {
    check(
        "a.js",
        "const answer=41;\n",
        "const answer = 42;\n",
        "const answer=42;\n",
    );
}
#[test]
fn typescript_annotation_and_edit() {
    check(
        "a.ts",
        "function f(v:number):boolean {\n  return v < 2;\n}\n",
        "function f( v: number ): boolean {\n    return v <= 2\n}\n\n",
        "function f(v:number):boolean {\n  return v <= 2;\n}\n",
    );
}
#[test]
fn preserve_meaningful_regex() {
    let a = "const expression=/a b/;\nconst n=1;\n";
    let mixed = "const expression = /ab/;\nconst n = 1;\n";
    check("a.js", a, mixed, "const expression=/ab/;\nconst n=1;\n");
}
#[test]
fn preserve_unicode_and_string_edit() {
    check(
        "a.js",
        "const பெயர்='தமிழ்';\nconst n=1;\n",
        "const பெயர் = \"தமிழ்!\";\nconst n = 1;\n",
        "const பெயர்=\"தமிழ்!\";\nconst n=1;\n",
    );
}
#[test]
fn comments_preserved_verbatim() {
    check(
        "a.js",
        "// old\nconst x=1;\nconst y=2;\n",
        "// new\nconst x = 1;\nconst y = 2;\n",
        "// new\nconst x=1;\nconst y=2;\n",
    );
}
#[test]
fn line_directive_not_relocated() {
    let base = "// @ts-ignore\nconst x:number='a';\n";
    let mixed = "// @ts-ignore\n\nconst x: number = 'b';\n";
    assert_ne!(
        clean(Path::new("a.ts"), base, mixed),
        Outcome::Cleaned(base.replace("'a'", "'b'"))
    );
}
#[test]
fn preserve_jsx_text_if_supported() {
    let base = "const el = <div>hello world</div>;\nconst x=1;\n";
    let mixed = "const el = <div>hello  world</div>;\nconst x = 1;\n";
    let result = clean(Path::new("a.jsx"), base, mixed);
    if let Outcome::Cleaned(s) = result {
        assert!(s.contains("hello  world"));
    }
}
#[test]
fn preserve_array_hole() {
    let base = "const a=[1,2];\nconst x=3;\n";
    let mixed = "const a = [1,,2];\nconst x = 3;\n";
    if let Outcome::Cleaned(s) = clean(Path::new("a.js"), base, mixed) {
        assert!(s.contains("[1,,2]") || s.contains("[1, ,2]") || s.contains("[1, , 2]"));
    }
}
#[test]
fn deterministic_operator_matrix() {
    for op in ["<", ">", "<=", ">=", "===", "!==", "==", "!=", "&&", "||"] {
        for next in ["<", ">=", "===", "!==", "&&", "||"] {
            if op == next {
                continue;
            }
            let base = format!("function check(a,b) {{\n  return a {op} b;\n}}\n");
            let target = format!("function check( a, b ) {{\n    return a {next} b\n}}\n\n");
            let expected = base.replace(op, next);
            check("matrix.js", &base, &target, &expected);
        }
    }
}

#[test]
fn generated_mixed_formatting_matrix() {
    let ops = [("<", "<="), (">", ">="), ("===", "!=="), ("&&", "||")];
    for seed in 0..256 {
        let (from, to) = ops[seed % ops.len()];
        let label = format!("value_{seed}");
        let base =
            format!("function check(x,y) {{\n  const {label}='label';\n  return x {from} y;\n}}\n");
        let mixed = format!(
            "function check( x, y ) {{\n    const {label} = \"label\";\n    return x {to} y\n}}\n\n"
        );
        let expected = base.replace(from, to);
        check("generated.js", &base, &mixed, &expected);
    }
}
