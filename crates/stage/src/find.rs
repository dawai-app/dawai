//! Finds things by name that aren't in the song: for now, the nodes and the note tools there are.
use note_tools::{Setting, Tool, tools};
use translator::{About, AboutSetting, about_nodes};

/// A note tool, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutTool {
    pub id: &'static str,
    /// As it's asked for: `octave up`.
    pub name: String,
    pub about: &'static str,
    /// The id of its main setting, if it has one, and a value of that for an example.
    pub amount: Option<(&'static str, String)>,
    pub settings: Vec<AboutSetting>,
}

/// What was found, and which names nothing has.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// In the order they were asked for, each once.
    pub nodes: Vec<About>,
    /// The same. A node and a tool can have one name, and then both are here.
    pub tools: Vec<AboutTool>,
    pub not_found: Vec<String>,
}

/// By an id or a name, in full. Capitals don't matter.
pub fn find(names: &[&str]) -> Found {
    let all = about_nodes();
    let mut found = Found::default();
    for asked in names {
        let name = asked.trim().to_lowercase();
        let mut nodes = all.iter();
        let node = nodes.find(|one| one.id == name || one.name.to_lowercase() == name);
        let tool = Tool::find(&name).map(about);
        if node.is_none() && tool.is_none() {
            add(&mut found.not_found, asked.to_string());
        }
        if let Some(node) = node
            && found.nodes.iter().all(|before| before.id != node.id)
        {
            found.nodes.push(node.clone());
        }
        if let Some(tool) = tool {
            add(&mut found.tools, tool);
        }
    }
    found
}

fn add<T: PartialEq>(all: &mut Vec<T>, one: T) {
    if !all.contains(&one) {
        all.push(one);
    }
}

fn about(tool: &'static Tool) -> AboutTool {
    let example = || {
        let (id, value) = (tool.amount?, tool.example.as_ref()?);
        Some((id, tool.setting(id)?.written(value)))
    };
    AboutTool {
        id: tool.id,
        name: tool.called(),
        about: tool.help,
        amount: example(),
        settings: tool.settings.iter().map(setting).collect(),
    }
}

fn setting(setting: &Setting) -> AboutSetting {
    AboutSetting {
        id: setting.id,
        range: setting.range(),
        start: format!("Starts at {}", setting.written(&setting.start)),
        help: setting.help,
        fast: false,
    }
}

impl Found {
    /// Every node there is, by id.
    pub fn every_node() -> Vec<About> {
        about_nodes()
    }

    /// Every note tool there is, by id.
    pub fn every_tool() -> Vec<AboutTool> {
        tools().iter().map(about).collect()
    }
}
