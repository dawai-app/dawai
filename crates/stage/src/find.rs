//! Finds things by name that aren't in the song: for now, the nodes there are.
use translator::{About, about_nodes};

/// What was found, and which names nothing has.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// In the order they were asked for, each once.
    pub nodes: Vec<About>,
    pub not_found: Vec<String>,
}

/// By a node's id or its name, in full. Capitals don't matter.
pub fn find(names: &[&str]) -> Found {
    let all = about_nodes();
    let mut found = Found::default();
    for asked in names {
        let name = asked.trim().to_lowercase();
        match all
            .iter()
            .find(|one| one.id == name || one.name.to_lowercase() == name)
        {
            Some(one) if found.nodes.iter().any(|before| before.id == one.id) => {}
            Some(one) => found.nodes.push(one.clone()),
            None if found.not_found.iter().any(|before| before == asked) => {}
            None => found.not_found.push(asked.to_string()),
        }
    }
    found
}

impl Found {
    /// Every node there is, by id.
    pub fn every_node() -> Vec<About> {
        about_nodes()
    }
}
