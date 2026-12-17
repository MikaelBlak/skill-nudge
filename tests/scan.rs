//! Builds a fake `.claude` folder on disk and checks which skills are found.

use skill_nudge::scan::{Roots, scan};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("skill-nudge-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn skill(dir: &Path, frontmatter: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("SKILL.md"), format!("---\n{frontmatter}\n---\nbody\n")).unwrap();
}

fn plugin_json(root: &Path, name: &str) {
    fs::create_dir_all(root.join(".claude-plugin")).unwrap();
    fs::write(
        root.join(".claude-plugin").join("plugin.json"),
        format!("{{\"name\":\"{name}\"}}"),
    )
    .unwrap();
}

fn fake_home() -> (PathBuf, PathBuf) {
    let base = temp_dir("scan");
    let home = base.join(".claude");

    // Personal skills
    skill(&home.join("skills/pdf-tools"), "name: pdf-tools\ndescription: Work with PDFs.");
    skill(&home.join("skills/no-name"), "description: Name comes from the folder.");
    skill(&home.join("skills/.trash/old/x"), "name: old\ndescription: Deleted.");
    skill(&home.join("skills/hidden"), "name: hidden\ndescription: Manual only.\ndisable-model-invocation: true");

    // Synced claude.ai skills
    skill(&home.join("skills/synced/abc-123/docx"), "name: docx\ndescription: Word documents.");

    // An installed plugin, with a translated copy that must be ignored
    let install = home.join("plugins/cache/ecc/ecc/1.0.0");
    plugin_json(&install, "ecc");
    skill(&install.join("skills/git-workflow"), "name: git-workflow\ndescription: Git branching and commits.");
    skill(&install.join("docs/ja-JP/skills/git-workflow"), "name: git-workflow\ndescription: Japanese copy.");
    let record = serde_json::json!({
        "version": 2,
        "plugins": { "ecc@ecc": [ { "scope": "user", "installPath": install.to_string_lossy() } ] }
    });
    fs::write(home.join("plugins/installed_plugins.json"), record.to_string()).unwrap();

    // A marketplace copy that is NOT installed
    skill(&home.join("plugins/marketplaces/other/skills/zzz"), "name: zzz\ndescription: Not installed.");

    // A synced plugin
    let synced = home.join("plugins/synced/user-1/plug-9");
    plugin_json(&synced, "superpowers");
    skill(&synced.join("skills/brainstorming"), "name: brainstorming\ndescription: Shape ideas.");

    // A project with its own skill
    let project = base.join("work/app");
    fs::create_dir_all(project.join(".git")).unwrap();
    skill(&project.join(".claude/skills/release-notes"), "name: release-notes\ndescription: Write release notes.");
    let sub = project.join("src");
    fs::create_dir_all(&sub).unwrap();

    (home, sub)
}

fn ids(cwd: Option<PathBuf>, home: &Path) -> Vec<String> {
    let mut ids: Vec<String> = scan(&Roots { claude_home: home.to_path_buf(), cwd })
        .into_iter()
        .map(|s| s.id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn finds_every_kind_of_skill_with_claude_names() {
    let (home, cwd) = fake_home();
    assert_eq!(
        ids(Some(cwd), &home),
        vec![
            "anthropic-skills:docx",
            "ecc:git-workflow",
            "no-name",
            "pdf-tools",
            "release-notes",
            "superpowers:brainstorming",
        ]
    );
}

#[test]
fn uses_the_real_copy_not_the_translation() {
    let (home, _) = fake_home();
    let skills = scan(&Roots { claude_home: home, cwd: None });
    let git = skills.iter().find(|s| s.id == "ecc:git-workflow").unwrap();
    assert_eq!(git.description, "Git branching and commits.");
}

#[test]
fn no_project_skills_without_cwd() {
    let (home, _) = fake_home();
    assert!(!ids(None, &home).contains(&"release-notes".to_string()));
}

#[test]
fn missing_home_gives_empty_list() {
    let home = temp_dir("empty").join("does-not-exist");
    assert!(scan(&Roots { claude_home: home, cwd: None }).is_empty());
}
