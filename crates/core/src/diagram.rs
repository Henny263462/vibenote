use mermaid_svg::{ParseError, RenderError, Theme, render_with};
use std::borrow::Cow;
use vibenote_lang::{t, tf};

pub const LANGUAGE: &str = "mermaid";
const LONGEST: usize = 20_000;

pub struct Look {
    pub text: String,
    pub quiet: String,
    pub back: String,
    pub fill: String,
    pub edge: String,
    pub group: String,
    pub line: String,
    pub note: String,
    pub soft: Vec<String>,
    pub strong: Vec<String>,
}

pub const KINDS: &[(&str, &str)] = &[
    ("diagram.flow", "Flowchart"),
    ("diagram.sequence", "Sequence diagram"),
    ("diagram.mind", "Mind map"),
    ("diagram.time", "Timeline"),
    ("diagram.plan", "Schedule"),
    ("diagram.state", "State diagram"),
    ("diagram.class", "Class diagram"),
];

impl Look {
    pub fn paper() -> Self {
        let list = |colors: [&str; 6]| colors.map(String::from).to_vec();
        Self {
            text: "#1c1f23".into(),
            quiet: "#6b727b".into(),
            back: "#ffffff".into(),
            fill: "#e9f1fc".into(),
            edge: "#2f7de1".into(),
            group: "#f5f7f9".into(),
            line: "#c5cbd3".into(),
            note: "#fff3d6".into(),
            soft: list(["#d3e5f9", "#fde3d6", "#ccf1ea", "#fcedcc", "#fce5ee", "#e1dbf9"]),
            strong: list(["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#6a4ce2"]),
        }
    }

    fn theme(&self) -> Theme {
        let own = |text: &String| Cow::Owned(text.clone());
        let list = |colors: &[String]| Cow::Owned(colors.iter().map(own).collect());
        let fills = [0, 1, 2, 3].map(|index: usize| self.soft.get(index).map(own).unwrap_or_default());
        Theme {
            fg: own(&self.text),
            fg_muted: own(&self.quiet),
            bg: own(&self.back),
            actor_fill: own(&self.fill),
            actor_stroke: own(&self.edge),
            lifeline: own(&self.line),
            arrow_stroke: own(&self.quiet),
            note_fill: own(&self.note),
            note_stroke: own(&self.line),
            activation_fill: own(&self.fill),
            activation_stroke: own(&self.edge),
            frame_label_fill: own(&self.group),
            flow_node_fill: own(&self.fill),
            flow_node_stroke: own(&self.edge),
            flow_edge_stroke: own(&self.quiet),
            flow_label_bg: own(&self.back),
            flow_cluster_fill: own(&self.group),
            flow_cluster_stroke: own(&self.line),
            cscale_palette: list(&self.soft),
            pie_palette: list(&self.soft),
            git_palette: list(&self.strong),
            xychart_palette: list(&self.strong),
            pie_stroke: Some(own(&self.back)),
            quadrant_default_fills: fills,
            font_family: "Inter, sans-serif".into(),
            ..Theme::default_theme()
        }
    }
}

pub fn is_diagram(language: &str) -> bool {
    language.trim().eq_ignore_ascii_case(LANGUAGE)
}

pub fn draw(text: &str, look: &Look) -> Result<String, String> {
    if text.len() > LONGEST {
        return Err(t("The diagram is too long").into());
    }
    let work = || render_with(text, &look.theme());
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(svg)) => Ok(svg),
        Ok(Err(RenderError::Parse(ParseError::Syntax { line, .. }))) => Err(tf("Line {} of the diagram is not right", &[&line])),
        Ok(Err(RenderError::Parse(ParseError::UnknownDiagramType(_)))) => Err(t("The first line names no known diagram").into()),
        Ok(Err(RenderError::Parse(ParseError::Empty))) => Err(t("The diagram is still empty").into()),
        _ => Err(t("The diagram cannot be drawn").into()),
    }
}

pub fn sample(kind: &str) -> Option<String> {
    let (start, end, idea) = (t("Start"), t("End"), t("Idea"));
    let year = crate::now().year();
    let body = match kind {
        "diagram.flow" => format!("flowchart TD\n    A[{start}] --> B{{{}}}\n    B -->|{}| C[{end}]\n    B -->|{}| A", t("Done?"), t("Yes"), t("No")),
        "diagram.sequence" => format!("sequenceDiagram\n    A->>B: {}\n    B-->>A: {}", t("Question"), t("Answer")),
        "diagram.mind" => format!("mindmap\n  root(({}))\n    {idea} 1\n      {}\n    {idea} 2", t("Topic"), t("Detail")),
        "diagram.time" => format!("timeline\n    title {}\n    {} : {start}\n    {year} : {end}", t("Timeline"), year - 1),
        "diagram.plan" => {
            let (day, work) = (crate::now().strftime("%Y-%m-%d"), t("Step"));
            format!(
                "gantt\n    title {}\n    dateFormat YYYY-MM-DD\n    section {}\n    {work} 1 :a, {day}, 5d\n    {work} 2 :after a, 3d",
                t("Schedule"),
                t("Project")
            )
        }
        "diagram.state" => format!("stateDiagram-v2\n    [*] --> {start}\n    {start} --> {end}\n    {end} --> [*]"),
        "diagram.class" => format!("classDiagram\n    {0} <|-- {1}\n    {0} : +{2}\n    {1} : +{3}", t("Animal"), t("Duck"), t("age"), t("color")),
        _ => return None,
    };
    Some(format!("```{LANGUAGE}\n{body}\n```"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inner(text: &str) -> &str {
        text.trim_start_matches("```mermaid\n").trim_end_matches("\n```")
    }

    #[test]
    fn draws_every_sample() {
        for (kind, title) in KINDS {
            let text = sample(kind).unwrap();
            let svg = draw(inner(&text), &Look::paper()).unwrap_or_else(|error| panic!("{kind} {error}"));
            assert!(svg.starts_with("<svg") && svg.contains("Inter"), "{kind}");
            assert!(vibenote_lang::known(title));
        }
    }

    #[test]
    fn names_the_wrong_line() {
        let look = Look::paper();
        assert_eq!(draw("sequenceDiagram\n    A->>B: x\n    quark", &look).unwrap_err(), tf("Line {} of the diagram is not right", &[&3]));
        assert!(draw("", &look).is_err() && draw("quark", &look).is_err());
    }
}
