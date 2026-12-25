use std::fs;
use std::path::Path;
use tempfile::tempdir;
use zez::{
    create_editor_dir, create_editor_file, delete_editor_entry, detect_editor_language,
    detect_editor_language_label, list_editor_dir, read_editor_file, rename_editor_entry,
    search_editor_files, validate_entry_name, write_editor_file_atomic,
    DEFAULT_MAX_EDITOR_FILE_BYTES,
};

#[test]
fn test_detect_editor_language_and_label() {
    assert_eq!(detect_editor_language(Path::new("src/main.rs")), "rust");
    assert_eq!(detect_editor_language(Path::new("Cargo.toml")), "toml");
    assert_eq!(detect_editor_language(Path::new("app.tsx")), "tsx");
    assert_eq!(detect_editor_language(Path::new("index.ts")), "typescript");
    assert_eq!(detect_editor_language(Path::new("script.py")), "python");
    assert_eq!(detect_editor_language(Path::new("query.sql")), "sql");
    assert_eq!(detect_editor_language(Path::new("README.md")), "markdown");
    assert_eq!(detect_editor_language(Path::new("Dockerfile")), "bash");
    assert_eq!(detect_editor_language(Path::new("notes.unknown")), "text");
    assert_eq!(detect_editor_language_label("rust"), "Rust");
    assert_eq!(detect_editor_language_label("text"), "Düz Metin");
}

#[test]
fn test_validate_entry_name_guards() {
    assert!(validate_entry_name("main.rs").is_ok());
    assert!(validate_entry_name("").is_err());
    assert!(validate_entry_name("  ").is_err());
    assert!(validate_entry_name("..").is_err());
    assert!(validate_entry_name("a/b.rs").is_err());
    assert!(validate_entry_name("a\\b.rs").is_err());
}

#[test]
fn test_list_and_search_editor_dir_filters() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(root.join("target/debug.txt"), "skip").unwrap();
    fs::write(root.join(".env"), "SECRET=1").unwrap();
    fs::write(root.join("alpha.toml"), "[package]").unwrap();

    let entries = list_editor_dir(root, false, true).unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", "alpha.toml"]);

    let all_entries = list_editor_dir(root, true, false).unwrap();
    assert!(all_entries.iter().any(|e| e.name == ".git"));
    assert!(all_entries.iter().any(|e| e.name == "target"));
    assert!(all_entries.iter().any(|e| e.name == ".env"));

    let found = search_editor_files(root, "main.rs", 20, false, true).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "main.rs");

    let skipped = search_editor_files(root, "debug.txt", 20, false, true).unwrap();
    assert!(skipped.is_empty());
}

#[test]
fn test_read_write_rename_delete_lifecycle() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("notes/hello.rs");

    create_editor_file(&file).unwrap();
    assert!(create_editor_file(&file).is_err());

    write_editor_file_atomic(&file, "fn greet() {\n    println!(\"merhaba\");\n}\n").unwrap();
    let loaded = read_editor_file(&file, DEFAULT_MAX_EDITOR_FILE_BYTES).unwrap();
    assert_eq!(loaded.language, "rust");
    assert_eq!(loaded.line_count, 3);
    assert!(loaded.content.contains("merhaba"));

    // İkili (binary) dosya reddi
    let bin = dir.path().join("blob.bin");
    fs::write(&bin, [0u8, 159, 146, 150]).unwrap();
    assert!(read_editor_file(&bin, DEFAULT_MAX_EDITOR_FILE_BYTES).is_err());

    // Boyut sınırı reddi
    assert!(read_editor_file(&file, 8).is_err());

    let renamed = dir.path().join("notes/greet.rs");
    rename_editor_entry(&file, &renamed).unwrap();
    assert!(!file.exists());
    assert!(renamed.exists());

    let subdir = dir.path().join("empty_dir");
    create_editor_dir(&subdir).unwrap();
    assert!(subdir.is_dir());

    delete_editor_entry(&renamed).unwrap();
    assert!(!renamed.exists());
    delete_editor_entry(&subdir).unwrap();
    assert!(!subdir.exists());
}

#[test]
fn test_encoding_and_line_ending_roundtrip() {
    use zez::{
        convert_line_endings, decode_editor_bytes, detect_line_ending, encode_editor_text,
        write_editor_file_with_options, EditorEncoding, LineEnding,
    };

    let sample = "merhaba\nşğüöçıİ\n";
    for enc in EditorEncoding::ALL {
        let encoded = encode_editor_text(sample, *enc);
        let (decoded, detected) = decode_editor_bytes(&encoded).unwrap();
        assert_eq!(decoded, sample);
        // Saf UTF-8 olmayan Türkçe metinde Windows-1254 doğru algılanmalı.
        if *enc == EditorEncoding::Windows1254 {
            assert_eq!(detected, EditorEncoding::Windows1254);
        } else {
            assert_eq!(detected, *enc);
        }
    }

    let crlf = convert_line_endings("a\nb\nc", LineEnding::Crlf);
    assert_eq!(crlf, "a\r\nb\r\nc");
    assert_eq!(detect_line_ending(&crlf), LineEnding::Crlf);
    assert_eq!(
        detect_line_ending(&convert_line_endings(&crlf, LineEnding::Lf)),
        LineEnding::Lf
    );

    let dir = tempdir().unwrap();
    let f = dir.path().join("tr_bom.txt");
    write_editor_file_with_options(
        &f,
        "satır1\nsatır2",
        EditorEncoding::Utf8Bom,
        LineEnding::Crlf,
    )
    .unwrap();
    let loaded = read_editor_file(&f, DEFAULT_MAX_EDITOR_FILE_BYTES).unwrap();
    assert_eq!(loaded.encoding, EditorEncoding::Utf8Bom);
    assert_eq!(loaded.line_ending, LineEnding::Crlf);
}

#[test]
fn test_format_editor_content_modes() {
    use zez::{format_editor_content, LineEnding};

    let (json_out, _) =
        format_editor_content("{\"a\":1,\"b\":[2,3]}", "json", LineEnding::Lf).unwrap();
    assert!(json_out.contains("  \"a\": 1"));

    let (toml_out, _) =
        format_editor_content("[pkg]\nname=\"zez\"", "toml", LineEnding::Crlf).unwrap();
    assert!(toml_out.contains("\r\n"));
    assert!(toml_out.contains("name = \"zez\""));

    let (html_out, _) =
        format_editor_content("<div><span>hi</span></div>", "html", LineEnding::Lf).unwrap();
    assert!(
        html_out.contains("  <span>hi</span>") || html_out.contains("  <span>\n    hi\n  </span>")
    );

    let (ws_out, _) =
        format_editor_content("let x = 1;   \n\n\n\nlet y = 2;\t", "rust", LineEnding::Lf).unwrap();
    assert_eq!(ws_out, "let x = 1;\n\n\nlet y = 2;\n");
}

#[test]
fn test_terminal_shells_cd_and_streaming() {
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};
    use zez::{
        detect_available_shells, resolve_cd_command, run_terminal_command_streaming,
        TerminalStreamEvent,
    };

    let shells = detect_available_shells();
    assert!(!shells.is_empty());

    let dir = tempdir().unwrap();
    let sub = dir.path().join("sub");
    fs::create_dir_all(&sub).unwrap();
    assert_eq!(
        resolve_cd_command(dir.path(), "cd sub").unwrap().unwrap(),
        zez::resolve_absolute_path(&sub)
    );
    assert!(resolve_cd_command(dir.path(), "cd sub && echo hi").is_none());
    assert!(resolve_cd_command(dir.path(), "cd olmayan")
        .unwrap()
        .is_err());

    let events = Arc::new(Mutex::new(Vec::<TerminalStreamEvent>::new()));
    let ev_clone = events.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    run_terminal_command_streaming(
        &shells[0],
        dir.path(),
        "echo ZEZ_TERM_OK",
        cancel,
        move |ev| {
            ev_clone.lock().unwrap().push(ev);
        },
    )
    .unwrap();

    let collected = events.lock().unwrap();
    assert!(collected.iter().any(|ev| match ev {
        TerminalStreamEvent::Stdout(line) => line.contains("ZEZ_TERM_OK"),
        _ => false,
    }));
    assert!(collected.iter().any(|ev| matches!(
        ev,
        TerminalStreamEvent::Finished {
            cancelled: false,
            ..
        }
    )));
}

#[test]
fn test_vscode_launch_jsonc_and_plans() {
    use zez::{parse_vscode_launch_json, resolve_launch_plan, strip_jsonc, LaunchAction};

    let go_jsonc = r#"{
        // Use IntelliSense to learn about possible attributes.
        /* Block comment with "quote" */
        "version": "0.2.0",
        "configurations": [
            {
                "name": "Launch Package",
                "type": "go",
                "request": "launch",
                "mode": "auto",
                "program": "cmd/api/main.go",
                "args": ["--url", "https://example.com/a//b",],
            },
            {
                "name": "Debug: GUI",
                "type": "lldb",
                "request": "launch",
                "cargo": {
                    "args": ["build", "-p", "zez-gui"],
                },
                "cwd": "${workspaceFolder}",
            }
        ],
    }"#;

    let clean = strip_jsonc(go_jsonc);
    assert!(!clean.contains("IntelliSense"));
    assert!(clean.contains("https://example.com/a//b"));
    let configs = parse_vscode_launch_json(go_jsonc).unwrap();
    assert_eq!(configs.len(), 2);

    let root = if cfg!(windows) {
        Path::new("D:/demo")
    } else {
        Path::new("/demo")
    };
    let go_run = resolve_launch_plan(&configs[0], LaunchAction::Run, root, None).unwrap();
    assert_eq!(
        go_run.command,
        "go run cmd/api/main.go --url https://example.com/a//b"
    );
    let go_build = resolve_launch_plan(&configs[0], LaunchAction::Build, root, None).unwrap();
    assert_eq!(go_build.command, "go build cmd/api/main.go");

    let cargo_build = resolve_launch_plan(&configs[1], LaunchAction::Build, root, None).unwrap();
    assert_eq!(cargo_build.command, "cargo build -p zez-gui");
    let cargo_run = resolve_launch_plan(&configs[1], LaunchAction::Run, root, None).unwrap();
    assert_eq!(cargo_run.command, "cargo run -p zez-gui");
    assert_eq!(cargo_run.cwd, root);

    // Göreli proje kökünde `${workspaceFolder}` iki kez birleştirilmemeli (Linux/Windows uyumu).
    let rel_root = Path::new("demo");
    let rel_run = resolve_launch_plan(&configs[1], LaunchAction::Run, rel_root, None).unwrap();
    assert_eq!(rel_run.cwd, rel_root);
}
