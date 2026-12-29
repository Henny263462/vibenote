use super::*;

fn typed(text: &str) -> String {
    let mut editor = Editor::new("");
    editor.write(text);
    editor.settle();
    editor.latex()
}

#[test]
fn keeps_formulas() {
    for text in [
        "\\frac{a+b}{2}",
        "\\sqrt[3]{x}+\\sqrt{2}",
        "x_{1}^{2}+y^{2}",
        "\\sum_{i=0}^{n}i",
        "\\lim_{x\\to 0}\\frac{1}{x}",
        "\\left( a+b\\right)^{2}",
        "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}",
        "\\text{if }x>0",
        "\\mathbb{R}\\setminus\\{0\\}",
        "\\foo{a}{b}+1",
        "\\alpha\\beta x",
        "\\int f(x)\\,dx",
    ] {
        let once = write(&read(text));
        assert_eq!(write(&read(&once)), once, "{text}");
        assert_eq!(once.replace(' ', ""), text.replace(' ', ""));
    }
    for text in ["a & b", "\\frac{a", "50% of", "{a \\over b}"] {
        assert_eq!(write(&read(text)), text);
    }
}

#[test]
fn types_like_a_person() {
    for (keys, wanted) in [
        ("a/b", "\\frac{a}{b}"),
        ("1+(a+b)/2", "1+\\frac{a+b}{2}"),
        ("wurzel(2x) +1", "\\sqrt{2x}+1"),
        ("sqrt x+1", "\\sqrt{x+1}"),
        ("x^2 +y_1 ", "x^{2}+y_{1}"),
        ("x_1^2", "x_{1^{2}}"),
        ("x_1 ^2", "x_{1}^{2}"),
        ("pi*r²", "\\pi\\cdot r^{2}"),
        ("sin(x)", "\\sin\\left( x\\right)"),
        ("a<=b", "a\\le b"),
        ("sum _i=0 ^n i", "\\sum_{i=0}^{n}i"),
        ("\\alpha +1", "\\alpha+1"),
        ("1/2 +1/4 = ", "\\frac{1}{2}+\\frac{1}{4}=0.75"),
        ("a->b", "a\\to b"),
    ] {
        assert_eq!(typed(keys), wanted, "{keys}");
    }
}

#[test]
fn moves_and_erases() {
    let mut editor = Editor::new("");
    editor.put("\\frac{}{}");
    editor.write("a");
    assert!(editor.tab(false));
    editor.write("b");
    assert!(editor.rise(false));
    editor.write("2");
    assert_eq!(editor.latex(), "\\frac{a2}{b}");
    editor.edge(false);
    assert!(editor.erase(false));
    assert_eq!(editor.latex(), "a2b");
    editor.all();
    editor.put("\\sqrt{}");
    assert_eq!(editor.latex(), "\\sqrt{a2b}");
    assert_eq!(editor.place.path, []);
}

#[test]
fn grows_tables() {
    let mut editor = Editor::new("");
    editor.put("\\begin{pmatrix} & \\\\ & \\end{pmatrix}");
    editor.write("1");
    editor.grow(true);
    editor.write("2");
    editor.grow(false);
    editor.write("3");
    assert_eq!(editor.latex().replace(' ', ""), "\\begin{pmatrix}1&2&\\\\3&&\\\\&&\\end{pmatrix}");
}

#[test]
fn finds_the_formula_at_the_cursor() {
    let text = "a $x^2$ b\n$$\nE=m\n$$\n$$a+b$$";
    assert_eq!(around(text, 4), Some(Found { whole: 2..7, inner: 3..6, display: false }));
    assert_eq!(around(text, 0), None);
    assert_eq!(around(text, 14).map(|found| &text[found.inner]), Some("E=m"));
    assert_eq!(around(text, 25).map(|found| (&text[found.inner], found.display)), Some(("a+b", true)));
    assert_eq!(around("$$\n\n$$", 3).map(|found| found.inner), Some(2..4));
}
