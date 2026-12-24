//! CLI uçtan uca entegrasyon testleri (`assert_cmd` + `tempfile` + yerel mock sunucu).

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::fs;
use std::net::TcpListener;
use tempfile::tempdir;
use tokio::sync::watch;

fn zez_cmd() -> Command {
    assert_cmd::cargo::cargo_bin_cmd!("zez")
}

#[test]
fn cli_json_envelope_hash_and_error() {
    let ok_out = zez_cmd()
        .args(["--json", "hash", "--text", "abc"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: Value = serde_json::from_slice(&ok_out).expect("geçerli JSON");
    assert_eq!(v["ok"], true);
    assert_eq!(v["command"], "hash");
    assert!(v["text"]
        .as_str()
        .unwrap_or("")
        .contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));

    let err_out = zez_cmd()
        .args(["--json", "hash"])
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    let ev: Value = serde_json::from_slice(&err_out).expect("geçerli hata JSON");
    assert_eq!(ev["ok"], false);
    assert!(ev["error"].as_str().is_some());
}

#[test]
fn cli_encrypt_decrypt_roundtrip() {
    let dir = tempdir().unwrap();
    let plain = dir.path().join("secret.txt");
    let enc = dir.path().join("secret.zez");
    let dec = dir.path().join("secret_out.txt");
    fs::write(&plain, "gizli içerik 123").unwrap();

    zez_cmd()
        .args([
            "encrypt",
            plain.to_str().unwrap(),
            "-o",
            enc.to_str().unwrap(),
            "-p",
            "cok-guclu-parola",
        ])
        .assert()
        .success();

    assert_ne!(fs::read(&enc).unwrap(), "gizli içerik 123".as_bytes());

    zez_cmd()
        .args([
            "decrypt",
            enc.to_str().unwrap(),
            "-o",
            dec.to_str().unwrap(),
            "-p",
            "cok-guclu-parola",
        ])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&dec).unwrap(), "gizli içerik 123");
}

#[test]
fn cli_csv_bits_fake_snippet_and_pipe() {
    zez_cmd()
        .args([
            "--json",
            "csv",
            "ad,sehir\nAli,Ankara\nAyse,Izmir",
            "--filter",
            "Ankara",
            "--as-json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Ankara"));

    zez_cmd()
        .args(["bits", "0x0F", "--op", "and", "--operand", "0x05"])
        .assert()
        .success()
        .stdout(predicate::str::contains("5"));

    zez_cmd()
        .args(["fake", "email", "-c", "3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("@ornek.com.tr"));

    zez_cmd()
        .args([
            "snippet",
            "curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com/api",
            "--lang",
            "python",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("import requests"));

    zez_cmd()
        .args([
            "pipe",
            r#"{"users":[{"email":"ali@ornek.com"}]}"#,
            "--step",
            "jq:users[0].email",
            "--step",
            "hash:sha256",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("3"));
}

#[test]
fn cli_tree_sync_replace_and_env_diff() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.txt"), "merhaba dunya").unwrap();
    fs::write(src.join(".env.a"), "KEY1=1\nKEY2=2\n").unwrap();
    fs::write(src.join(".env.b"), "KEY1=1\nKEY2=9\nKEY3=3\n").unwrap();

    zez_cmd()
        .args(["tree", src.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("a.txt"));

    zez_cmd()
        .args([
            "sync",
            src.to_str().unwrap(),
            dst.to_str().unwrap(),
            "--apply",
        ])
        .assert()
        .success();
    assert!(dst.join("a.txt").exists());

    zez_cmd()
        .args([
            "replace",
            dst.to_str().unwrap(),
            "-f",
            "merhaba",
            "-r",
            "selam",
            "--apply",
        ])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(dst.join("a.txt")).unwrap(),
        "selam dunya"
    );

    zez_cmd()
        .args([
            "env-diff",
            src.join(".env.a").to_str().unwrap(),
            src.join(".env.b").to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("KEY3"));
}

#[test]
fn cli_plugin_validate_and_wasm_sandbox() {
    let dir = tempdir().unwrap();
    let manifest = dir.path().join("plugin.json");
    fs::write(
        &manifest,
        r#"{"id":"demo","name":"Demo","command":"demo.wasm","runtime":"wasm","permissions":[]}"#,
    )
    .unwrap();

    zez_cmd()
        .args(["plugin", "validate", manifest.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Manifest geçerli"));

    let wasm_bytes = wat::parse_str(
        r#"(module
            (func (export "add") (param i32 i32) (result i32)
                local.get 0
                local.get 1
                i32.add))"#,
    )
    .unwrap();
    let wasm_path = dir.path().join("add.wasm");
    fs::write(&wasm_path, wasm_bytes).unwrap();

    zez_cmd()
        .args([
            "--json",
            "plugin",
            "run-wasm",
            wasm_path.to_str().unwrap(),
            "--func",
            "add",
            "19",
            "23",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("42"));
}

#[test]
fn cli_request_headers_bench_against_local_serve() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("hello.txt"), "yerel-sunucu-yaniti").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let (tx, rx) = watch::channel(false);
    let serve_dir = dir.path().to_path_buf();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _ = rt.block_on(zez::run_serve(serve_dir, "127.0.0.1", port, rx, |_| {}));
    });
    std::thread::sleep(std::time::Duration::from_millis(150));

    let url = format!("http://127.0.0.1:{}/hello.txt", port);
    zez_cmd()
        .args(["request", "--url", &url])
        .assert()
        .success()
        .stdout(predicate::str::contains("yerel-sunucu-yaniti"));

    zez_cmd()
        .args(["headers", &url])
        .assert()
        .success()
        .stdout(predicate::str::contains("200"));

    zez_cmd()
        .args(["bench", &url, "-n", "4", "-c", "2"])
        .assert()
        .success();

    let _ = tx.send(true);
    let _ = handle.join();
}

#[test]
fn cli_vector_local_ingest_dir_and_query() {
    let dir = tempdir().unwrap();
    let docs = dir.path().join("notes");
    fs::create_dir_all(&docs).unwrap();
    fs::write(docs.join("a.md"), "Rust bellek güvenliği rehberi").unwrap();
    fs::write(docs.join("b.txt"), "Yerel SQLite vektör arama").unwrap();
    let db = dir.path().join("local.db");

    let out = zez_cmd()
        .args([
            "--json",
            "vector",
            "local-ingest-dir",
            "--db",
            db.to_str().unwrap(),
            "--replace-source",
            "notlar",
            docs.to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: Value = serde_json::from_slice(&out).expect("geçerli JSON");
    assert_eq!(v["ok"], true);
    assert_eq!(v["data"]["files_indexed"], 2);

    zez_cmd()
        .args([
            "vector",
            "local-ask",
            "--db",
            db.to_str().unwrap(),
            "--context-only",
            "--rerank",
            "notlar",
            "SQLite vektör",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Yerel SQLite vektör arama"));
}

#[test]
fn cli_plugin_init_wasm_and_pipe_workflow() {
    let dir = tempdir().unwrap();

    // plugin init-wasm -> validate -> run-wasm (sample WASM add: 17 + 25 = 42)
    zez_cmd()
        .args(["plugin", "init-wasm", "--dir", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("sample-wasm-plugin"));

    let plugin_dir = dir.path().join("sample-wasm-plugin");
    let manifest = plugin_dir.join("plugin.json");
    let wasm = plugin_dir.join("plugin.wasm");
    assert!(wasm.is_file());

    zez_cmd()
        .args(["plugin", "validate", manifest.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Manifest geçerli"));

    zez_cmd()
        .args([
            "--json",
            "plugin",
            "run-wasm",
            wasm.to_str().unwrap(),
            "--func",
            "run",
            "17",
            "25",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("42"));

    // pipe --workflow (JSON & YAML)
    let wf_json = dir.path().join("wf.json");
    fs::write(
        &wf_json,
        r#"{"name":"demo","input":"{\"user\":{\"name\":\"zez\"}}","steps":["jq:user.name","upper"]}"#,
    )
    .unwrap();
    zez_cmd()
        .args(["pipe", "--workflow", wf_json.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("ZEZ"));

    let wf_yaml = dir.path().join("wf.yaml");
    fs::write(
        &wf_yaml,
        "name: yaml-demo\ninput: merhaba\nsteps:\n  - upper\n",
    )
    .unwrap();
    zez_cmd()
        .args(["pipe", "--workflow", wf_yaml.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("MERHABA"));
}
