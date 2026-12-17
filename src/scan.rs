//! Finds the skills Claude Code can actually load, and names them the way
//! Claude calls them.
//!
//! | Where                                        | Name                      |
//! |----------------------------------------------|---------------------------|
//! | `<home>/skills/<dir>`                        | `<name>`                  |
//! | `<project>/.claude/skills/<dir>`             | `<name>`                  |
//! | `<home>/skills/synced/<id>/<dir>`            | `anthropic-skills:<name>` |
//! | installed plugin (`installed_plugins.json`)  | `<plugin>:<name>`         |
//! | `<home>/plugins/synced/<id>/<plugin>`        | `<plugin>:<name>`         |
//!
//! Plugin folders also hold cached marketplace copies and translations
//! (`docs/ja-JP/...`). Only `<installPath>/skills/` is read, so those are skipped.
//! Skills marked `disable-model-invocation: true` are skipped: Claude may not load them itself.

use crate::frontmatter;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Prefix Claude uses for skills synced from claude.ai.
const SYNCED_SKILLS_PREFIX: &str = "anthropic-skills";
/// How deep to look for SKILL.md inside a plugin's `skills/` folder.
const PLUGIN_SKILL_DEPTH: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    /// Name as Claude calls it, e.g. `ecc:docker-patterns`.
    pub id: String,
    /// Skill name without the plugin prefix.
    pub name: String,
    pub description: String,
    pub when_to_use: String,
    pub path: PathBuf,
}

pub struct Roots {
    /// The `.claude` folder (usually `~/.claude`).
    pub claude_home: PathBuf,
    /// Where the prompt was typed, for project skills.
    pub cwd: Option<PathBuf>,
}

impl Roots {
    /// `CLAUDE_CONFIG_DIR` if set, else `<home>/.claude`.
    pub fn from_env(cwd: Option<PathBuf>) -> Option<Self> {
        let claude_home = match std::env::var_os("CLAUDE_CONFIG_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => {
                let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
                PathBuf::from(home).join(".claude")
            }
        };
        Some(Roots { claude_home, cwd })
    }
}

/// All loadable skills. The first skill with a given name wins, in the order
/// personal, project, synced, plugins (personal beats project, as in Claude Code).
pub fn scan(roots: &Roots) -> Vec<Skill> {
    let home = &roots.claude_home;
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |skill: Option<Skill>| {
        if let Some(s) = skill {
            if seen.insert(s.id.clone()) {
                found.push(s);
            }
        }
    };

    let personal = home.join("skills");
    for dir in subdirs(&personal) {
        if dir_name(&dir) != "synced" {
            add(load(&dir, None));
        }
    }

    if let Some(cwd) = &roots.cwd {
        for root in project_roots(cwd) {
            if root.join(".claude") == *home {
                continue; // that is the personal folder, already read
            }
            for dir in subdirs(&root.join(".claude").join("skills")) {
                add(load(&dir, None));
            }
        }
    }

    for account in subdirs(&personal.join("synced")) {
        for dir in subdirs(&account) {
            add(load(&dir, Some(SYNCED_SKILLS_PREFIX)));
        }
    }

    for (install_path, fallback) in installed_plugins(home) {
        for s in plugin_skills(&install_path, &fallback) {
            add(Some(s));
        }
    }

    for account in subdirs(&home.join("plugins").join("synced")) {
        for plugin in subdirs(&account) {
            if plugin.join(".claude-plugin").join("plugin.json").is_file() {
                let fallback = dir_name(&plugin);
                for s in plugin_skills(&plugin, &fallback) {
                    add(Some(s));
                }
            }
        }
    }

    found
}

/// Reads one skill folder. `None` if it has no SKILL.md or is manual-only.
fn load(dir: &Path, prefix: Option<&str>) -> Option<Skill> {
    let bytes = fs::read(dir.join("SKILL.md")).ok()?;
    let fm = frontmatter::parse(&String::from_utf8_lossy(&bytes));
    if fm.disable_model_invocation {
        return None;
    }
    let name = fm.name.unwrap_or_else(|| dir_name(dir));
    let id = match prefix {
        Some(p) => format!("{p}:{name}"),
        None => name.clone(),
    };
    Some(Skill {
        id,
        name,
        description: fm.description.unwrap_or_default(),
        when_to_use: fm.when_to_use.unwrap_or_default(),
        path: dir.join("SKILL.md"),
    })
}

fn plugin_skills(root: &Path, fallback_name: &str) -> Vec<Skill> {
    let name = plugin_name(root).unwrap_or_else(|| fallback_name.to_string());
    let mut dirs = Vec::new();
    find_skill_dirs(&root.join("skills"), PLUGIN_SKILL_DEPTH, &mut dirs);
    dirs.iter().filter_map(|d| load(d, Some(&name))).collect()
}

fn find_skill_dirs(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    for sub in subdirs(dir) {
        if sub.join("SKILL.md").is_file() {
            out.push(sub);
        } else if depth > 1 {
            find_skill_dirs(&sub, depth - 1, out);
        }
    }
}

fn plugin_name(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(".claude-plugin").join("plugin.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("name")?.as_str().map(str::to_string)
}

/// (installPath, name from the record key) for each installed plugin.
fn installed_plugins(home: &Path) -> Vec<(PathBuf, String)> {
    let file = home.join("plugins").join("installed_plugins.json");
    let Ok(text) = fs::read_to_string(file) else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    let Some(plugins) = v.get("plugins").and_then(|p| p.as_object()) else { return Vec::new() };

    let mut out = Vec::new();
    for (key, entry) in plugins {
        let fallback = key.split('@').next().unwrap_or(key).to_string();
        // Newer files hold a list of installs per plugin; older ones a single object.
        let installs: Vec<&serde_json::Value> = match entry {
            serde_json::Value::Array(items) => items.iter().collect(),
            other => vec![other],
        };
        for install in installs {
            if let Some(path) = install.get("installPath").and_then(|p| p.as_str()) {
                out.push((PathBuf::from(path), fallback.clone()));
            }
        }
    }
    out
}

/// The prompt's folder and its parents up to the repository root.
/// Outside a repository, only the folder itself.
fn project_roots(cwd: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for dir in cwd.ancestors() {
        roots.push(dir.to_path_buf());
        if dir.join(".git").exists() {
            return roots;
        }
    }
    vec![cwd.to_path_buf()]
}

/// Sub-folders, skipping hidden ones like `.trash`. Sorted so results are stable.
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .filter(|p| !dir_name(p).starts_with('.'))
        .collect();
    dirs.sort();
    dirs
}

fn dir_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
