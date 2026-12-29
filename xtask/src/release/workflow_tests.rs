//! The workflow of a release cannot run on a pull request, so these tests keep
//! what protects the private key and the repo.

use std::fs;

use yaml_rust2::{Yaml, YamlLoader};

use crate::workspace_root;

struct Workflow {
    file: String,
    text: String,
    yaml: Yaml,
}

fn workflows() -> Vec<Workflow> {
    let folder = workspace_root().unwrap().join(".github/workflows");
    let workflows: Vec<Workflow> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let text = fs::read_to_string(entry.path()).unwrap();
            Workflow {
                file: entry.file_name().into_string().unwrap(),
                yaml: yaml(&text),
                text,
            }
        })
        .collect();
    assert!(workflows.iter().any(|found| found.file == "release.yml"));
    workflows
}

fn yaml(text: &str) -> Yaml {
    let mut documents = YamlLoader::load_from_str(text).unwrap();
    assert_eq!(documents.len(), 1);
    documents.remove(0)
}

fn jobs(workflow: &Yaml) -> Vec<(&str, &Yaml)> {
    let jobs = workflow["jobs"].as_hash().unwrap();
    jobs.iter()
        .map(|(name, job)| (name.as_str().unwrap(), job))
        .collect()
}

/// Empty for a job that calls another workflow.
fn steps(job: &Yaml) -> &[Yaml] {
    job["steps"].as_vec().map_or(&[], Vec::as_slice)
}

fn is_pinned(action: &str) -> bool {
    action.starts_with("./")
        || action.split_once('@').is_some_and(|(_, commit)| {
            commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

#[test]
fn actions_are_pinned_to_a_commit() {
    for Workflow { file, yaml, .. } in workflows() {
        for (name, job) in jobs(&yaml) {
            for user in steps(job).iter().chain([job]) {
                if !user["uses"].is_badvalue() {
                    let action = user["uses"].as_str().unwrap();
                    assert!(is_pinned(action), "{file}, {name}: {action}");
                }
            }
        }
    }
}

#[test]
fn only_the_draft_may_write() {
    for Workflow {
        file, yaml: found, ..
    } in workflows()
    {
        assert_eq!(found["permissions"], yaml("contents: read"), "{file}");
        for (name, job) in jobs(&found) {
            if (file.as_str(), name) == ("release.yml", "draft") {
                assert_eq!(job["permissions"], yaml("contents: write"));
            } else {
                assert!(job["permissions"].is_badvalue(), "{file}, {name}");
            }
        }
    }
}

#[test]
fn only_the_signing_step_gets_the_private_key() {
    let workflows = workflows();
    let count: usize = workflows
        .iter()
        .map(|workflow| workflow.text.matches("secrets.UPDATE_SIGNING_KEY").count())
        .sum();
    assert_eq!(count, 1);

    let release = workflows
        .iter()
        .find(|workflow| workflow.file == "release.yml")
        .unwrap();
    let draft = &release.yaml["jobs"]["draft"];
    assert_eq!(draft["environment"].as_str(), Some("release"));
    let signing: Vec<&Yaml> = steps(draft)
        .iter()
        .filter(|step| !step["env"]["UPDATE_SIGNING_KEY"].is_badvalue())
        .collect();
    let [step] = signing[..] else {
        panic!("{} steps get the key", signing.len());
    };
    // The whole `env`, so that the step does not get the token of GitHub too.
    assert_eq!(
        step["env"],
        yaml("UPDATE_SIGNING_KEY: ${{ secrets.UPDATE_SIGNING_KEY }}")
    );
    assert!(step["uses"].is_badvalue());
    // The whole command, so that nothing else runs next to the key.
    assert_eq!(
        step["run"].as_str(),
        Some(r#"target/debug/xtask release sign files "${GITHUB_REF_NAME#v}""#)
    );
}
