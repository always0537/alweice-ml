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

fn find<'a>(workflows: &'a [Workflow], file: &str) -> &'a Workflow {
    workflows
        .iter()
        .find(|workflow| workflow.file == file)
        .unwrap()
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

    let release = find(&workflows, "release.yml");
    let draft = &release.yaml["jobs"]["draft"];
    assert_eq!(draft["environment"].as_str(), Some("release"));
    let signing: Vec<&Yaml> = steps(draft)
        .iter()
        .filter(|step| !step["env"]["UPDATE_SIGNING_KEY"].is_badvalue())
        .collect();
    let [step] = signing[..] else {
        panic!("{} steps get the key", signing.len());
    };
    assert_eq!(
        step["env"],
        yaml("UPDATE_SIGNING_KEY: ${{ secrets.UPDATE_SIGNING_KEY }}")
    );
    assert!(step["uses"].is_badvalue());
    assert_eq!(
        step["run"].as_str(),
        Some(r#"target/debug/xtask release sign files "${GITHUB_REF_NAME#v}""#)
    );
}

#[test]
fn a_step_that_can_hang_stops_before_its_job() {
    let workflows = workflows();
    for file in ["ci.yml", "installer.yml"] {
        for (name, job) in jobs(&find(&workflows, file).yaml) {
            let mut sum = 0;
            for step in steps(job) {
                let action = step["uses"].as_str().unwrap_or_default();
                let short = action.starts_with("actions/checkout@")
                    || action.starts_with("actions/upload-artifact@")
                    || ["Read the version", "Record the hash of the installer"]
                        .contains(&step["name"].as_str().unwrap_or_default());
                match step["timeout-minutes"].as_i64() {
                    Some(minutes) => sum += minutes,
                    None => assert!(short, "{file}, {name}: {step:?} has no time limit"),
                }
            }
            let limit = job["timeout-minutes"].as_i64().unwrap();
            assert!(sum < limit, "{file}, {name}: {sum} of {limit} minutes");
        }
    }
}

#[test]
fn only_small_pull_requests_test_less_and_only_main_saves_the_cache() {
    let workflows = workflows();
    let ci = find(&workflows, "ci.yml");
    let steps = steps(&ci.yaml["jobs"]["check"]);

    let tests = steps
        .iter()
        .find(|step| step["run"].as_str() == Some("cargo xtask ci"))
        .unwrap();
    assert_eq!(
        tests["env"]["ML_TEST_BASE"].as_str(),
        Some(
            "${{ github.event_name == 'pull_request' && !startsWith(github.head_ref, 'prd/') && 'HEAD^1' || '' }}"
        )
    );
    let checkout = &steps[0]["with"];
    assert_eq!(checkout["fetch-depth"].as_i64(), Some(2));

    let cache = steps
        .iter()
        .find(|step| {
            step["uses"]
                .as_str()
                .is_some_and(|action| action.starts_with("Swatinem/rust-cache@"))
        })
        .unwrap();
    assert_eq!(
        cache["with"]["save-if"].as_str(),
        Some("${{ github.ref == 'refs/heads/main' }}")
    );
}

#[test]
fn the_installer_is_tested_when_it_can_change_and_for_every_release() {
    let workflows = workflows();
    let installer = &find(&workflows, "installer.yml").yaml;
    let paths: Vec<&str> = installer["on"]["pull_request"]["paths"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();
    let root = workspace_root().unwrap();
    for path in &paths {
        let found = root.join(path.trim_end_matches("/**"));
        assert!(found.exists(), "{path} does not exist");
    }
    for too_much in ["crates/ml-app/**", "crates/ml-ui/**", "xtask/**"] {
        assert!(!paths.contains(&too_much), "{too_much}");
    }
    for needed in ["installer/**", "crates/ml-update/**", "Cargo.toml"] {
        assert!(paths.contains(&needed), "{needed}");
    }

    let release = &find(&workflows, "release.yml").yaml["jobs"];
    for (job, needs) in [("installer", "ci"), ("draft", "installer")] {
        assert_eq!(release[job]["needs"].as_str(), Some(needs));
    }
    for (job, file) in [("ci", "ci.yml"), ("installer", "installer.yml")] {
        let uses = format!("./.github/workflows/{file}");
        assert_eq!(release[job]["uses"].as_str(), Some(uses.as_str()));
        assert!(release[job]["if"].is_badvalue());
    }
}
