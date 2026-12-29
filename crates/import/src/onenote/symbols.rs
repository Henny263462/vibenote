use unicode_normalization::UnicodeNormalization;

const COMMANDS: &str = "α alpha β beta γ gamma δ delta ε varepsilon ϵ epsilon ζ zeta η eta θ theta ϑ vartheta ι iota κ kappa \
λ lambda μ mu ν nu ξ xi π pi ϖ varpi ρ rho ϱ varrho σ sigma ς varsigma τ tau υ upsilon φ varphi ϕ phi χ chi ψ psi ω omega \
Γ Gamma Δ Delta Θ Theta Λ Lambda Ξ Xi Π Pi Σ Sigma Υ Upsilon Φ Phi Ψ Psi Ω Omega \
∑ sum ∏ prod ∐ coprod ∫ int ∬ iint ∭ iiint ∮ oint ⋃ bigcup ⋂ bigcap ⋁ bigvee ⋀ bigwedge ⨁ bigoplus ⨂ bigotimes \
± pm ∓ mp × times ÷ div ⋅ cdot ∙ cdot · cdot ∘ circ ∗ ast ⊕ oplus ⊗ otimes ⊙ odot \
≤ leq ≥ geq ≠ neq ≈ approx ≡ equiv ≅ cong ∼ sim ≃ simeq ∝ propto ≪ ll ≫ gg ≔ coloneqq \
∈ in ∉ notin ∋ ni ⊂ subset ⊃ supset ⊆ subseteq ⊇ supseteq ∪ cup ∩ cap ∖ setminus ∅ emptyset \
∀ forall ∃ exists ∄ nexists ¬ neg ∧ wedge ∨ vee ⊢ vdash ⊨ models ⊥ perp ∥ parallel ∠ angle \
→ rightarrow ← leftarrow ↔ leftrightarrow ⇒ Rightarrow ⇐ Leftarrow ⇔ Leftrightarrow ↦ mapsto ↑ uparrow ↓ downarrow \
⇌ rightleftharpoons ⟶ longrightarrow ⟹ Longrightarrow ∞ infty ∂ partial ∇ nabla ℏ hbar ℓ ell ℜ Re ℑ Im ℵ aleph \
… ldots ⋯ cdots ⋮ vdots ⋱ ddots ′ prime ∎ blacksquare □ square △ triangle ∴ therefore ∵ because † dagger";

const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "coth", "arcsin", "arccos", "arctan", "ln", "lg", "log", "exp", "lim", "max",
    "min", "sup", "inf", "det", "dim", "ker", "gcd", "arg", "deg", "hom", "Pr",
];

pub fn command(letter: char) -> Option<&'static str> {
    let letter = if mathematical(letter) { normal(letter) } else { letter };
    let mut words = COMMANDS.split_ascii_whitespace();
    while let (Some(symbol), Some(name)) = (words.next(), words.next()) {
        if symbol.starts_with(letter) {
            return Some(name);
        }
    }
    None
}

pub fn function(word: &str) -> Option<String> {
    FUNCTIONS.contains(&word).then(|| format!("\\{word}"))
}

pub fn plain(letter: char) -> String {
    match letter {
        '−' | '–' => "-".into(),
        'ⅆ' => "d".into(),
        'ⅇ' => "e".into(),
        'ⅈ' => "i".into(),
        '⁄' | '∕' => "/".into(),
        '∶' => ":".into(),
        'ℂ' | 'ℕ' | 'ℙ' | 'ℚ' | 'ℝ' | 'ℤ' | '\u{1d538}'..='\u{1d56b}' => format!("\\mathbb{{{}}}", normal(letter)),
        'ä' | 'ö' | 'ü' | 'Ä' | 'Ö' | 'Ü' | 'ß' => format!("\\text{{{letter}}}"),
        letter if mathematical(letter) => normal(letter).into(),
        letter => letter.into(),
    }
}

fn mathematical(letter: char) -> bool {
    matches!(letter, '\u{1d400}'..='\u{1d7ff}' | 'ℎ')
}

fn normal(letter: char) -> char {
    std::iter::once(letter).nfkc().next().unwrap_or(letter)
}
