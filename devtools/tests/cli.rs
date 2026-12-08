use std::{fs, process::Command};

#[test]
fn release_check_validates_tag_version_and_notes_without_an_interpreter() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("src")).unwrap();
    fs::create_dir_all(root.path().join("docs/releases")).unwrap();
    fs::write(
        root.path().join("Cargo.toml"),
        "[package]\nname = 'micu-image-mcp'\nversion = '0.4.1'\n",
    )
    .unwrap();
    fs::write(root.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(root.path().join("docs/releases/v0.4.1.md"), "Release\n").unwrap();
    let run = |tag: &str| {
        Command::new(env!("CARGO_BIN_EXE_micu-devtools"))
            .args(["release-check", "--root"])
            .arg(root.path())
            .args(["--tag", tag])
            .output()
            .unwrap()
    };
    assert!(run("v0.4.1").status.success());
    assert!(!run("v0.4.2").status.success());
    assert!(!run("v0.4.1+build").status.success());
    fs::remove_file(root.path().join("docs/releases/v0.4.1.md")).unwrap();
    assert!(!run("v0.4.1").status.success());
}

#[test]
fn source_audit_rejects_interpreter_files_and_embedded_workflows() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        Command::new("git")
            .arg("init")
            .arg(root.path())
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::write(root.path().join("main.rs"), "fn main() {}\n").unwrap();
    assert!(micu_devtools::repository::source_audit(root.path()).is_ok());
    fs::write(root.path().join("hidden.py"), "pass\n").unwrap();
    assert!(micu_devtools::repository::source_audit(root.path()).is_err());
    fs::remove_file(root.path().join("hidden.py")).unwrap();
    for (name, contents) in [
        ("run.sh", "#!/bin/sh\npython legacy_runner.py\n"),
        ("probe", "#!/usr/bin/env python3.13\n"),
        ("run.ps1", "& 'C:/Python313/python.exe' legacy_runner.py\n"),
    ] {
        let path = root.path().join(name);
        fs::write(&path, contents).unwrap();
        assert!(
            micu_devtools::repository::source_audit(root.path()).is_err(),
            "{name}"
        );
        fs::remove_file(path).unwrap();
    }
    fs::create_dir_all(root.path().join(".github/workflows")).unwrap();
    fs::write(
        root.path().join(".github/workflows/test.yml"),
        "shell: python\n",
    )
    .unwrap();
    assert!(micu_devtools::repository::source_audit(root.path()).is_err());
}

#[test]
fn concurrency_fixture_releases_late_requests_after_observing_five_overlapping_requests()
-> micu_devtools::Result<()> {
    use std::io::{Read, Write};
    let api = micu_devtools::mock::MockMicu::new()?;
    let send = || -> micu_devtools::Result<()> {
        let address = api.http.url.strip_prefix("http://").unwrap();
        let mut stream = std::net::TcpStream::connect(address)?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
        let body = r#"{"prompt":"[scenario:concurrency_five] fixture"}"#;
        write!(
            stream,
            "POST /v1/images/generations HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            micu_devtools::mock::FIXTURE_KEY,
            body.len()
        )?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response)?;
        assert!(response.starts_with(b"HTTP/1.1 200"));
        Ok(())
    };
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..5).map(|_| scope.spawn(send)).collect();
        for job in jobs {
            job.join().expect("fixture request worker")?;
        }
        Ok::<_, micu_devtools::Error>(())
    })?;
    let began = std::time::Instant::now();
    send()?;
    assert!(began.elapsed() < std::time::Duration::from_secs(1));
    assert!(api.metrics().max_active >= 5);
    assert_eq!(api.requests().len(), 6);
    Ok(())
}

#[test]
fn partial_http_request_lines_are_reported_instead_of_treated_as_unused_connections()
-> micu_devtools::Result<()> {
    use std::io::{Read, Write};
    let api = micu_devtools::mock::MockMicu::new()?;
    let mut stream = std::net::TcpStream::connect(api.http.url.trim_start_matches("http://"))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    stream.write_all(b"POST /v1/images/generations HTTP/1.1")?;
    stream.shutdown(std::net::Shutdown::Write)?;
    assert_eq!(stream.read_to_end(&mut Vec::new())?, 0);
    let began = std::time::Instant::now();
    while api.http.errors().is_empty() && began.elapsed() < std::time::Duration::from_secs(1) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(api.requests().is_empty());
    assert_eq!(api.http.errors().len(), 1);
    Ok(())
}

#[test]
fn bursty_persistent_http_clients_do_not_starve_fixture_connection_workers()
-> micu_devtools::Result<()> {
    let api = micu_devtools::mock::MockMicu::new()?;
    // Connection pools may open then discard a socket without sending an HTTP request.
    for _ in 0..3 {
        drop(std::net::TcpStream::connect(
            api.http.url.trim_start_matches("http://"),
        )?);
    }
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(5))
        .build()?;
    let barrier = std::sync::Barrier::new(20);
    let send = || -> micu_devtools::Result<()> {
        barrier.wait();
        let response = client
            .post(format!("{}/v1/images/generations", api.http.url))
            .bearer_auth(micu_devtools::mock::FIXTURE_KEY)
            .json(&serde_json::json!({"prompt":"[scenario:concurrency_five] fixture"}))
            .send()?;
        assert!(response.status().is_success());
        assert_eq!(response.headers()["connection"], "close");
        assert!(!response.bytes()?.is_empty());
        Ok(())
    };
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..20).map(|_| scope.spawn(send)).collect();
        for job in jobs {
            job.join().expect("burst request worker")?;
        }
        Ok::<_, micu_devtools::Error>(())
    })?;
    assert!(api.metrics().max_active >= 5);
    assert_eq!(api.requests().len(), 20);
    assert!(api.http.errors().is_empty(), "{:?}", api.http.errors());
    Ok(())
}
