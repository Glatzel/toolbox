use std::path::PathBuf;
use std::sync::LazyLock;
use std::vec;

use assert_cmd::Command;
use rstest::rstest;

fn env_path() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(".pixi")
        .join("envs")
        .join("default")
        .to_string_lossy()
        .to_string()
}

fn test_file() -> String {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(".pixi")
            .join("envs")
            .join("default")
            .join("Library")
            .join("bin")
            .join("raw_r.dll")
            .into_string()
            .unwrap()
    }
    #[cfg(target_os = "linux")]
    {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(".pixi")
            .join("envs")
            .join("default")
            .join("lib")
            .join("libraw.so")
            .into_string()
            .unwrap()
    }
}
fn os() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "win"
    }

    #[cfg(target_os = "linux")]
    {
        "linux"
    }
}
fn filter() -> Vec<(&'static str, &'static str)> {
    static MANIFEST: LazyLock<String> = LazyLock::new(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .into_string()
            .unwrap()
            .replace("\\", "\\\\")
    });
    vec![
        (&MANIFEST, "[CARGO_MANIFEST_DIR]"),
        (r".\[31m", "[RED]"),
        (r".\[32m", "[GREEN]"),
        (r".\[34m", "[BLUE]"),
        (r".\[39m", ""),
    ]
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn test_limit(#[case] limit: usize) {
    let cmd = Command::new(assert_cmd::cargo_bin!("orc"))
        .env_clear()
        .env("PATH", env_path())
        .args(["-l", &limit.to_string()])
        .args([test_file()])
        .assert()
        .success();
    println!(
        "{}",
        String::from_utf8_lossy(cmd.get_output().stdout.as_slice())
    );
    insta::with_settings!({filters => filter()}, {
        insta::assert_snapshot!(
            format!("test_limit-{}-{}", limit, os()),
            String::from_utf8_lossy(cmd.get_output().stdout.as_slice())
        );
    });
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn test_limit_missing(#[case] limit: usize) {
    let cmd = Command::new(assert_cmd::cargo_bin!("orc"))
        .env_clear()
        .env("PATH", env_path())
        .args(["-l", &limit.to_string()])
        .args(["-s", "missing"])
        .args([test_file()])
        .assert()
        .success();
    println!(
        "{}",
        String::from_utf8_lossy(cmd.get_output().stdout.as_slice())
    );
    insta::with_settings!({filters => filter()
    }, {
        insta::assert_snapshot!(
            format!("test_limit_missing-{}-{}", limit, os()),
            String::from_utf8_lossy(cmd.get_output().stdout.as_slice())
        );
    });
}

#[test]
fn test_missing_input_returns_error() {
    Command::new(assert_cmd::cargo_bin!("orc"))
        .arg("non_existent_binary_12345.so")
        .assert()
        .failure();
}
