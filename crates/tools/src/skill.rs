//! dawai's instructions for agents. They're built in, so they always fit this dawai.

/// The whole file, as Claude Code keeps it.
pub const SKILL: &str = include_str!("../../../skills/dawai/SKILL.md");

/// The same for any other app: without the lines between the two `---` at the top, which only mean something to Claude Code.
pub fn instructions() -> &'static str {
    let top = SKILL.strip_prefix("---\n");
    top.and_then(|top| top.split_once("\n---\n"))
        .map_or(SKILL, |(_, text)| text.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_to_copy_starts_after_the_lines_for_claude_code() {
        assert!(SKILL.starts_with("---\nname: dawai\n"));
        let text = instructions();
        assert!(text.starts_with("# "), "{:.80}", text);
        assert!(SKILL.ends_with(text));
    }
}
