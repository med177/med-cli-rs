//! Kod editörü için kalıcı oturumlu LSP istemci yardımcıları (`rust-analyzer`, `gopls`,
//! `pyright-langserver`, `typescript-language-server`) ve çevrimdışı yerel RAG indeksleme.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Boşta kalan LSP oturumlarının temiz kapatılacağı varsayılan süre.
pub const DEFAULT_LSP_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// Arka arkaya gelen `didChange` bildirimlerinin birleştirileceği varsayılan debounce süresi.
pub const DEFAULT_LSP_DID_CHANGE_DEBOUNCE: Duration = Duration::from_millis(120);

/// Maksimum kabul edilen LSP mesaj boyutu (bozuk `Content-Length` koruması).
const MAX_LSP_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// Kapanışta `shutdown` yanıtı bekleme süresi.
const LSP_SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(300);

/// `exit` bildirimi sonrası sürecin kendiliğinden kapanması için bekleme süresi.
const LSP_EXIT_GRACE_PERIOD: Duration = Duration::from_millis(150);

/// Desteklenen bir LSP sunucusu tanımı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspServerSpec {
    pub language: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub install_hint: &'static str,
}

/// LSP `Definition` / `Hover` sorgu türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LspQueryKind {
    Definition,
    Hover,
}

/// LSP yanıt sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspQueryResult {
    Location {
        path: PathBuf,
        line_1: u32,
        col_1: u32,
    },
    HoverText(String),
    Empty,
}

/// İç kullanım için oturum başlatma komutu (testlerde sahte LSP sunucusunu çalıştırmayı sağlar).
#[derive(Debug, Clone)]
struct LspServerCommand {
    language: String,
    program: String,
    args: Vec<String>,
    check_installed: bool,
    install_hint: String,
    env: Vec<(String, String)>,
}

impl LspServerCommand {
    fn from_spec(spec: &LspServerSpec) -> Self {
        Self {
            language: spec.language.to_string(),
            program: spec.program.to_string(),
            args: spec.args.iter().map(|s| (*s).to_string()).collect(),
            check_installed: true,
            install_hint: spec.install_hint.to_string(),
            env: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LspSessionKey {
    root_dir: PathBuf,
    language: String,
}

struct OpenDocState {
    version: i32,
    last_content: String,
}

#[derive(Clone)]
struct PendingDidChange {
    file_uri: String,
    language_id: String,
    content: String,
    due_at: Instant,
}

enum SessionError {
    Closed(String),
    Other(anyhow::Error),
}

impl SessionError {
    fn into_anyhow(self) -> anyhow::Error {
        match self {
            Self::Closed(msg) => anyhow::anyhow!("{}", msg),
            Self::Other(e) => e,
        }
    }

    fn is_closed(&self) -> bool {
        matches!(self, Self::Closed(_))
    }
}

struct LspSession {
    root_dir: PathBuf,
    cmd: LspServerCommand,
    init_lock: Mutex<bool>,
    alive: AtomicBool,
    in_flight: AtomicUsize,
    next_id: Mutex<i64>,
    docs: Mutex<HashMap<String, OpenDocState>>,
    writer: Mutex<Option<BufWriter<ChildStdin>>>,
    pending: Mutex<HashMap<i64, mpsc::Sender<std::result::Result<Value, String>>>>,
    child: Mutex<Option<Child>>,
}

struct InFlightGuard(Arc<LspSession>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.in_flight.fetch_sub(1, Ordering::AcqRel);
    }
}

struct SessionEntry {
    session: Arc<LspSession>,
    last_activity: Instant,
}

struct ManagerInner {
    sessions: HashMap<LspSessionKey, SessionEntry>,
    pending_changes: HashMap<(LspSessionKey, String), PendingDidChange>,
    idle_timeout: Duration,
    did_change_debounce: Duration,
    worker_started: bool,
}

struct LspSessionManager {
    inner: Mutex<ManagerInner>,
    cv: Condvar,
}

fn global_lsp_manager() -> &'static Arc<LspSessionManager> {
    static MANAGER: OnceLock<Arc<LspSessionManager>> = OnceLock::new();
    MANAGER.get_or_init(|| {
        LspSessionManager::new(DEFAULT_LSP_IDLE_TIMEOUT, DEFAULT_LSP_DID_CHANGE_DEBOUNCE)
    })
}

fn normalize_root_key(path: &Path) -> PathBuf {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(target_os = "windows")]
    {
        let s = canon.to_string_lossy();
        let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
        PathBuf::from(stripped.to_lowercase())
    }
    #[cfg(not(target_os = "windows"))]
    {
        canon
    }
}

fn clean_root_path(path: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

fn make_session_key(root: &Path, server_language: &str) -> LspSessionKey {
    LspSessionKey {
        root_dir: normalize_root_key(root),
        language: server_language.to_string(),
    }
}

impl LspSession {
    fn new(root_dir: PathBuf, cmd: LspServerCommand) -> Self {
        Self {
            root_dir,
            cmd,
            init_lock: Mutex::new(false),
            alive: AtomicBool::new(false),
            in_flight: AtomicUsize::new(0),
            next_id: Mutex::new(1),
            docs: Mutex::new(HashMap::new()),
            writer: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            child: Mutex::new(None),
        }
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    fn is_ready(&self) -> bool {
        self.is_alive() && *self.init_lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn alloc_id(&self) -> i64 {
        let mut id = self.next_id.lock().unwrap_or_else(|e| e.into_inner());
        let cur = *id;
        *id += 1;
        cur
    }

    fn send_json(&self, payload: &Value) -> std::result::Result<(), SessionError> {
        let mut guard = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let Some(writer) = guard.as_mut() else {
            return Err(SessionError::Closed("LSP oturumu kapalı.".to_string()));
        };
        write_lsp_message(writer, payload).map_err(|e| {
            self.alive.store(false, Ordering::Release);
            SessionError::Closed(format!("LSP yazma hatası: {}", e))
        })
    }

    fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> std::result::Result<Value, SessionError> {
        let id = self.alloc_id();
        let (tx, rx) = mpsc::channel();
        {
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            pending.insert(id, tx);
        }
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        if let Err(err) = self.send_json(&msg) {
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            pending.remove(&id);
            return Err(err);
        }
        match rx.recv_timeout(timeout) {
            Ok(Ok(val)) => Ok(val),
            Ok(Err(err)) => Err(SessionError::Closed(err)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                pending.remove(&id);
                Err(SessionError::Other(anyhow::anyhow!(
                    "LSP '{}' isteği zaman aşımına uğradı ({}).",
                    method,
                    self.cmd.program
                )))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                pending.remove(&id);
                Err(SessionError::Closed(format!(
                    "LSP bağlantısı kapandı ({}).",
                    self.cmd.program
                )))
            }
        }
    }

    fn ensure_initialized(self: &Arc<Self>, timeout: Duration) -> Result<bool> {
        let mut ready = self.init_lock.lock().unwrap_or_else(|e| e.into_inner());
        if *ready && self.is_alive() {
            return Ok(false);
        }
        if *ready && !self.is_alive() {
            bail!("LSP oturumu sonlandı ({}).", self.cmd.program);
        }

        let mut command = Command::new(&self.cmd.program);
        command
            .args(&self.cmd.args)
            .current_dir(&self.root_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (k, v) in &self.cmd.env {
            command.env(k, v);
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }

        let mut child = command
            .spawn()
            .with_context(|| format!("LSP sunucusu başlatılamadı: {}", self.cmd.program))?;
        let stdin = child.stdin.take().context("LSP stdin alınamadı")?;
        let stdout = child.stdout.take().context("LSP stdout alınamadı")?;

        *self.writer.lock().unwrap_or_else(|e| e.into_inner()) = Some(BufWriter::new(stdin));
        *self.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
        self.alive.store(true, Ordering::Release);

        let reader_session = Arc::clone(self);
        std::thread::Builder::new()
            .name(format!("zez-lsp-rd-{}", self.cmd.language))
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    match read_lsp_message(&mut reader) {
                        Ok(msg) => {
                            let has_method = msg.get("method").is_some();
                            let id_val = msg.get("id").cloned();
                            if has_method {
                                // Sunucudan istemciye gelen isteklerde yanıt vermezsek bazı sunucular kilitlenir.
                                if let Some(req_id) = id_val {
                                    let _ = reader_session.send_json(&json!({
                                        "jsonrpc": "2.0",
                                        "id": req_id,
                                        "result": Value::Null,
                                    }));
                                }
                                continue;
                            }
                            if let Some(id) = id_val.and_then(|v| v.as_i64()) {
                                let tx = reader_session
                                    .pending
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .remove(&id);
                                if let Some(tx) = tx {
                                    let _ = tx.send(Ok(msg));
                                }
                            }
                        }
                        Err(e) => {
                            let err_msg = e.to_string();
                            reader_session.alive.store(false, Ordering::Release);
                            let waiters: Vec<_> = reader_session
                                .pending
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .drain()
                                .map(|(_, tx)| tx)
                                .collect();
                            for tx in waiters {
                                let _ = tx.send(Err(err_msg.clone()));
                            }
                            break;
                        }
                    }
                }
            })
            .context("LSP okuyucu iş parçacığı başlatılamadı")?;

        let root_uri = path_to_file_uri(&self.root_dir);
        let init_res = self.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": root_uri,
                "capabilities": {
                    "textDocument": {
                        "synchronization": {
                            "didSave": true
                        }
                    }
                }
            }),
            timeout,
        );
        if let Err(err) = init_res {
            self.shutdown_gracefully();
            return Err(err.into_anyhow());
        }
        if let Err(err) = self.send_json(&json!({
            "jsonrpc": "2.0",
            "method": "initialized",
            "params": {}
        })) {
            self.shutdown_gracefully();
            return Err(err.into_anyhow());
        }

        *ready = true;
        Ok(true)
    }

    fn sync_document_now(
        &self,
        file_uri: &str,
        language_id: &str,
        content: &str,
    ) -> std::result::Result<(), SessionError> {
        if !self.is_alive() {
            return Err(SessionError::Closed("LSP oturumu kapalı.".to_string()));
        }
        let mut docs = self.docs.lock().unwrap_or_else(|e| e.into_inner());
        match docs.get_mut(file_uri) {
            None => {
                self.send_json(&json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/didOpen",
                    "params": {
                        "textDocument": {
                            "uri": file_uri,
                            "languageId": language_id,
                            "version": 1,
                            "text": content
                        }
                    }
                }))?;
                docs.insert(
                    file_uri.to_string(),
                    OpenDocState {
                        version: 1,
                        last_content: content.to_string(),
                    },
                );
            }
            Some(doc) if doc.last_content != content => {
                let next_ver = doc.version + 1;
                self.send_json(&json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/didChange",
                    "params": {
                        "textDocument": {
                            "uri": file_uri,
                            "version": next_ver
                        },
                        "contentChanges": [{ "text": content }]
                    }
                }))?;
                doc.version = next_ver;
                doc.last_content = content.to_string();
            }
            Some(_) => {}
        }
        Ok(())
    }

    fn notify_did_save(
        &self,
        file_uri: &str,
        language_id: &str,
        content: &str,
    ) -> std::result::Result<(), SessionError> {
        self.sync_document_now(file_uri, language_id, content)?;
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {
                "textDocument": { "uri": file_uri },
                "text": content
            }
        }))
    }

    fn notify_did_close(&self, file_uri: &str) -> std::result::Result<(), SessionError> {
        let mut docs = self.docs.lock().unwrap_or_else(|e| e.into_inner());
        if docs.remove(file_uri).is_none() {
            return Ok(());
        }
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": {
                "textDocument": { "uri": file_uri }
            }
        }))
    }

    fn shutdown_gracefully(&self) {
        let was_alive = self.alive.swap(false, Ordering::AcqRel);
        if was_alive {
            let _ = self.request("shutdown", Value::Null, LSP_SHUTDOWN_TIMEOUT);
            let _ = self.send_json(&json!({ "jsonrpc": "2.0", "method": "exit" }));
        }
        // `stdin` kapatıldığında sunucu EOF görüp temiz şekilde sonlanabilir.
        *self.writer.lock().unwrap_or_else(|e| e.into_inner()) = None;

        let waiters: Vec<_> = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
            .map(|(_, tx)| tx)
            .collect();
        for tx in waiters {
            let _ = tx.send(Err("LSP oturumu kapatıldı.".to_string()));
        }

        let mut child_opt = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut child) = child_opt.take() {
            let deadline = Instant::now() + LSP_EXIT_GRACE_PERIOD;
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(15));
                    }
                    _ => break,
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl LspSessionManager {
    fn new(idle_timeout: Duration, did_change_debounce: Duration) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(ManagerInner {
                sessions: HashMap::new(),
                pending_changes: HashMap::new(),
                idle_timeout,
                did_change_debounce,
                worker_started: false,
            }),
            cv: Condvar::new(),
        })
    }

    fn ensure_worker_locked(self: &Arc<Self>, inner: &mut ManagerInner) {
        if inner.worker_started {
            return;
        }
        inner.worker_started = true;
        let mgr = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("zez-lsp-mgr".to_string())
            .spawn(move || mgr.worker_loop());
        if spawned.is_err() {
            inner.worker_started = false;
        }
    }

    fn worker_loop(self: Arc<Self>) {
        loop {
            let mut due_changes: Vec<(Arc<LspSession>, PendingDidChange)> = Vec::new();
            let mut to_shutdown: Vec<Arc<LspSession>> = Vec::new();

            {
                let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if inner.sessions.is_empty() {
                        inner.pending_changes.clear();
                        inner.worker_started = false;
                        return;
                    }

                    let now = Instant::now();
                    let due_keys: Vec<(LspSessionKey, String)> = inner
                        .pending_changes
                        .iter()
                        .filter(|(_, p)| p.due_at <= now)
                        .map(|(k, _)| k.clone())
                        .collect();
                    for k in due_keys {
                        if let Some(pending) = inner.pending_changes.remove(&k) {
                            if let Some(entry) = inner.sessions.get_mut(&k.0) {
                                if entry.session.is_alive() {
                                    entry.last_activity = now;
                                    due_changes.push((Arc::clone(&entry.session), pending));
                                }
                            }
                        }
                    }

                    let idle_timeout = inner.idle_timeout;
                    let expired_keys: Vec<LspSessionKey> = inner
                        .sessions
                        .iter()
                        .filter(|(_, entry)| {
                            let dead = !entry.session.is_alive();
                            let busy = entry.session.in_flight.load(Ordering::Acquire) > 0;
                            let idle =
                                now.saturating_duration_since(entry.last_activity) >= idle_timeout;
                            dead && !busy || (!busy && idle)
                        })
                        .map(|(k, _)| k.clone())
                        .collect();
                    for k in expired_keys {
                        if let Some(entry) = inner.sessions.remove(&k) {
                            inner.pending_changes.retain(|(sk, _), _| sk != &k);
                            to_shutdown.push(entry.session);
                        }
                    }

                    if !due_changes.is_empty() || !to_shutdown.is_empty() {
                        break;
                    }

                    let next_change_due = inner.pending_changes.values().map(|p| p.due_at).min();
                    let next_idle_due = inner
                        .sessions
                        .values()
                        .filter(|e| e.session.in_flight.load(Ordering::Acquire) == 0)
                        .map(|e| e.last_activity + idle_timeout)
                        .min();
                    let next_due = match (next_change_due, next_idle_due) {
                        (Some(a), Some(b)) => a.min(b),
                        (Some(a), None) | (None, Some(a)) => a,
                        (None, None) => now + Duration::from_secs(30),
                    };
                    let wait = next_due.saturating_duration_since(now);
                    if wait.is_zero() {
                        // Kısa bir tur tekrar kontrol et.
                        std::thread::yield_now();
                        continue;
                    }
                    let (new_guard, _) = self
                        .cv
                        .wait_timeout(inner, wait)
                        .unwrap_or_else(|e| e.into_inner());
                    inner = new_guard;
                }
            }

            for (session, pending) in due_changes {
                if session.is_ready() {
                    let _ = session.sync_document_now(
                        &pending.file_uri,
                        &pending.language_id,
                        &pending.content,
                    );
                }
            }
            for session in to_shutdown {
                session.shutdown_gracefully();
            }
        }
    }

    fn get_or_create_session(
        self: &Arc<Self>,
        key: &LspSessionKey,
        root: &Path,
        cmd: &LspServerCommand,
    ) -> Result<(Arc<LspSession>, bool)> {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = inner.sessions.get_mut(key) {
                if entry.session.is_alive() {
                    entry.last_activity = Instant::now();
                    return Ok((Arc::clone(&entry.session), true));
                }
                let dead = inner.sessions.remove(key).map(|e| e.session);
                inner.pending_changes.retain(|(sk, _), _| sk != key);
                drop(inner);
                if let Some(s) = dead {
                    s.shutdown_gracefully();
                }
            }
        }

        // Yeni oturum başlatmadan önce yalnızca bir kez kurulu mu kontrol et.
        if cmd.check_installed && !is_program_installed(&cmd.program) {
            bail!(
                "'{}' sistemde bulunamadı. Kurulum: {}",
                cmd.program,
                cmd.install_hint
            );
        }

        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = inner.sessions.get_mut(key) {
            if entry.session.is_alive() {
                entry.last_activity = Instant::now();
                return Ok((Arc::clone(&entry.session), true));
            }
        }
        let session = Arc::new(LspSession::new(clean_root_path(root), cmd.clone()));
        inner.sessions.insert(
            key.clone(),
            SessionEntry {
                session: Arc::clone(&session),
                last_activity: Instant::now(),
            },
        );
        self.ensure_worker_locked(&mut inner);
        self.cv.notify_all();
        Ok((session, false))
    }

    fn remove_if_same(&self, key: &LspSessionKey, session: &Arc<LspSession>) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner
            .sessions
            .get(key)
            .is_some_and(|e| Arc::ptr_eq(&e.session, session))
        {
            inner.sessions.remove(key);
            inner.pending_changes.retain(|(sk, _), _| sk != key);
            self.cv.notify_all();
        }
    }

    fn touch(&self, key: &LspSessionKey) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = inner.sessions.get_mut(key) {
            entry.last_activity = Instant::now();
        }
    }

    fn clear_pending_change(&self, key: &LspSessionKey, file_uri: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .pending_changes
            .remove(&(key.clone(), file_uri.to_string()));
    }

    #[allow(clippy::too_many_arguments)]
    fn query(
        self: &Arc<Self>,
        root: &Path,
        file: &Path,
        language_id: &str,
        cmd: &LspServerCommand,
        content: &str,
        line_0: u32,
        col_0: u32,
        kind: LspQueryKind,
        timeout: Duration,
    ) -> Result<LspQueryResult> {
        let key = make_session_key(root, &cmd.language);
        let file_uri = path_to_file_uri(file);
        let method = match kind {
            LspQueryKind::Definition => "textDocument/definition",
            LspQueryKind::Hover => "textDocument/hover",
        };
        let deadline = Instant::now() + timeout;

        for attempt in 0..2 {
            let (session, was_warm) = self.get_or_create_session(&key, root, cmd)?;
            session.in_flight.fetch_add(1, Ordering::AcqRel);
            let _guard = InFlightGuard(Arc::clone(&session));

            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                bail!("LSP sorgusu zaman aşımına uğradı.");
            }

            if let Err(err) = session.ensure_initialized(rem) {
                drop(_guard);
                self.remove_if_same(&key, &session);
                session.shutdown_gracefully();
                if was_warm && attempt == 0 {
                    continue;
                }
                return Err(err);
            }

            self.clear_pending_change(&key, &file_uri);
            if let Err(err) = session.sync_document_now(&file_uri, language_id, content) {
                drop(_guard);
                self.remove_if_same(&key, &session);
                session.shutdown_gracefully();
                if was_warm && attempt == 0 && err.is_closed() {
                    continue;
                }
                return Err(err.into_anyhow());
            }

            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                self.touch(&key);
                bail!("LSP sorgusu zaman aşımına uğradı.");
            }

            match session.request(
                method,
                json!({
                    "textDocument": { "uri": file_uri },
                    "position": { "line": line_0, "character": col_0 }
                }),
                rem,
            ) {
                Ok(msg) => {
                    self.touch(&key);
                    let res = msg.get("result").cloned().unwrap_or(Value::Null);
                    return Ok(parse_lsp_query_result(kind, &res));
                }
                Err(err) => {
                    let closed = err.is_closed();
                    if closed {
                        drop(_guard);
                        self.remove_if_same(&key, &session);
                        session.shutdown_gracefully();
                        if was_warm && attempt == 0 {
                            continue;
                        }
                    } else {
                        self.touch(&key);
                    }
                    return Err(err.into_anyhow());
                }
            }
        }

        bail!("LSP sorgusu yeniden başlatma sonrası başarısız oldu.")
    }

    fn queue_did_change(
        self: &Arc<Self>,
        root: &Path,
        file: &Path,
        server_language: &str,
        language_id: &str,
        content: &str,
    ) {
        let key = make_session_key(root, server_language);
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = inner.sessions.get_mut(&key) else {
            return;
        };
        if !entry.session.is_alive() {
            return;
        }
        let now = Instant::now();
        entry.last_activity = now;
        let file_uri = path_to_file_uri(file);
        let due_at = now + inner.did_change_debounce;
        inner.pending_changes.insert(
            (key, file_uri.clone()),
            PendingDidChange {
                file_uri,
                language_id: language_id.to_string(),
                content: content.to_string(),
                due_at,
            },
        );
        self.ensure_worker_locked(&mut inner);
        self.cv.notify_all();
    }

    fn notify_did_save(
        &self,
        root: &Path,
        file: &Path,
        server_language: &str,
        language_id: &str,
        content: &str,
    ) {
        let key = make_session_key(root, server_language);
        let file_uri = path_to_file_uri(file);
        let session = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner
                .pending_changes
                .remove(&(key.clone(), file_uri.clone()));
            let Some(entry) = inner.sessions.get_mut(&key) else {
                return;
            };
            if !entry.session.is_alive() {
                return;
            }
            entry.last_activity = Instant::now();
            Arc::clone(&entry.session)
        };
        if session.is_ready()
            && session
                .notify_did_save(&file_uri, language_id, content)
                .is_err()
        {
            self.remove_if_same(&key, &session);
            session.shutdown_gracefully();
        }
    }

    fn notify_did_close(&self, root: &Path, file: &Path, server_language: &str) {
        let key = make_session_key(root, server_language);
        let file_uri = path_to_file_uri(file);
        let session = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner
                .pending_changes
                .remove(&(key.clone(), file_uri.clone()));
            let Some(entry) = inner.sessions.get_mut(&key) else {
                return;
            };
            if !entry.session.is_alive() {
                return;
            }
            entry.last_activity = Instant::now();
            Arc::clone(&entry.session)
        };
        if session.is_ready() {
            let _ = session.notify_did_close(&file_uri);
        }
    }

    fn shutdown_session(&self, root: &Path, server_language: &str) {
        let key = make_session_key(root, server_language);
        let removed = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.pending_changes.retain(|(sk, _), _| sk != &key);
            let s = inner.sessions.remove(&key).map(|e| e.session);
            self.cv.notify_all();
            s
        };
        if let Some(session) = removed {
            session.shutdown_gracefully();
        }
    }

    fn shutdown_all(&self) {
        let sessions: Vec<Arc<LspSession>> = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.pending_changes.clear();
            let list = inner.sessions.drain().map(|(_, e)| e.session).collect();
            self.cv.notify_all();
            list
        };
        for session in sessions {
            session.shutdown_gracefully();
        }
    }

    fn active_count(&self) -> usize {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .sessions
            .values()
            .filter(|e| e.session.is_alive())
            .count()
    }

    fn has_active_session(&self, root: &Path, server_language: &str) -> bool {
        {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.sessions.is_empty() {
                return false;
            }
        }
        let key = make_session_key(root, server_language);
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .sessions
            .get(&key)
            .is_some_and(|e| e.session.is_alive())
    }
}

/// Verilen dil kimliği için uygun LSP sunucusu tanımını döner.
pub fn lsp_server_spec_for_language(language: &str) -> Option<LspServerSpec> {
    match language {
        "rust" => Some(LspServerSpec {
            language: "rust",
            program: "rust-analyzer",
            args: &[],
            install_hint: "rustup component add rust-analyzer",
        }),
        "go" => Some(LspServerSpec {
            language: "go",
            program: "gopls",
            args: &[],
            install_hint: "go install golang.org/x/tools/gopls@latest",
        }),
        "python" => Some(LspServerSpec {
            language: "python",
            program: "pyright-langserver",
            args: &["--stdio"],
            install_hint: "npm i -g pyright",
        }),
        "javascript" | "typescript" | "tsx" => Some(LspServerSpec {
            language: "typescript",
            program: "typescript-language-server",
            args: &["--stdio"],
            install_hint: "npm i -g typescript-language-server typescript",
        }),
        _ => None,
    }
}

fn is_program_installed(program: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("where")
            .arg(program)
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("which")
            .arg(program)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
}

/// Verilen LSP sunucusunun sistem `PATH`'inde bulunup bulunmadığını kontrol eder.
pub fn is_lsp_server_installed(spec: &LspServerSpec) -> bool {
    is_program_installed(spec.program)
}

/// Yerel dosya yolunu `file://` URI biçimine çevirir.
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    if stripped.starts_with('/') {
        format!("file://{}", stripped)
    } else {
        format!("file:///{}", stripped)
    }
}

/// `file://` URI dizgisini yerel `PathBuf` değerine çevirir.
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let decoded = crate::tools::devtools::url_decode(rest).unwrap_or_else(|_| rest.to_string());
    #[cfg(target_os = "windows")]
    {
        let trimmed = decoded.strip_prefix('/').unwrap_or(&decoded);
        if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' {
            return Some(PathBuf::from(trimmed.replace('/', "\\")));
        }
    }
    Some(PathBuf::from(decoded))
}

fn write_lsp_message<W: Write>(writer: &mut W, payload: &Value) -> Result<()> {
    let body = serde_json::to_vec(payload)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer.write_all(header.as_bytes())?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> Result<Value> {
    let mut content_len: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            bail!("LSP bağlantısı beklenmedik şekilde kapandı.");
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("Content-Length") {
                content_len = v.trim().parse::<usize>().ok();
            }
        }
    }
    let len = content_len.context("LSP Content-Length başlığı eksik.")?;
    if len > MAX_LSP_MESSAGE_BYTES {
        bail!("LSP mesaj boyutu sınırı aşıldı ({} bayt).", len);
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    let val: Value = serde_json::from_slice(&buf)?;
    Ok(val)
}

/// Bir dosyadaki `(line_0, col_0)` konumu için `(root_dir, language)` anahtarlı uzun ömürlü
/// LSP oturumunu kullanarak sorgu çalıştırır.
#[allow(clippy::too_many_arguments)]
pub fn run_lsp_query(
    root: &Path,
    file: &Path,
    language: &str,
    content: &str,
    line_0: u32,
    col_0: u32,
    kind: LspQueryKind,
    timeout: Duration,
) -> Result<LspQueryResult> {
    let Some(spec) = lsp_server_spec_for_language(language) else {
        bail!("Bu dil ({}) için tanımlı LSP sunucusu yok.", language);
    };
    let cmd = LspServerCommand::from_spec(&spec);
    global_lsp_manager().query(
        root, file, language, &cmd, content, line_0, col_0, kind, timeout,
    )
}

/// Etkin bir LSP oturumu varsa debounce'lu `textDocument/didChange` bildirimi kuyruğa alır.
/// Oturum yoksa hiçbir süreç başlatmaz ve bellek ayırmadan döner.
pub fn notify_lsp_did_change(root: &Path, file: &Path, language: &str, content: &str) {
    if let Some(spec) = lsp_server_spec_for_language(language) {
        global_lsp_manager().queue_did_change(root, file, spec.language, language, content);
    }
}

/// Etkin bir LSP oturumu varsa bekleyen `didChange` değişikliklerini hemen boşaltır ve
/// `textDocument/didSave` bildirimi gönderir.
pub fn notify_lsp_did_save(root: &Path, file: &Path, language: &str, content: &str) {
    if let Some(spec) = lsp_server_spec_for_language(language) {
        global_lsp_manager().notify_did_save(root, file, spec.language, language, content);
    }
}

/// Etkin bir LSP oturumu varsa açık belge için `textDocument/didClose` bildirimi gönderir.
pub fn notify_lsp_did_close(root: &Path, file: &Path, language: &str) {
    if let Some(spec) = lsp_server_spec_for_language(language) {
        global_lsp_manager().notify_did_close(root, file, spec.language);
    }
}

/// Belirli `(root, language)` LSP oturumunu temiz şekilde kapatır.
pub fn shutdown_lsp_session(root: &Path, language: &str) {
    if let Some(spec) = lsp_server_spec_for_language(language) {
        global_lsp_manager().shutdown_session(root, spec.language);
    }
}

/// Tüm etkin LSP oturumlarını temiz şekilde kapatır (uygulama çıkışı için).
pub fn shutdown_all_lsp_sessions() {
    global_lsp_manager().shutdown_all();
}

/// Canlı durumdaki LSP oturum sayısını döner.
pub fn active_lsp_session_count() -> usize {
    global_lsp_manager().active_count()
}

/// Verilen `(root, language)` için canlı bir LSP oturumu bulunup bulunmadığını döner.
pub fn has_active_lsp_session(root: &Path, language: &str) -> bool {
    lsp_server_spec_for_language(language)
        .is_some_and(|spec| global_lsp_manager().has_active_session(root, spec.language))
}

/// LSP `result` JSON nesnesini sade `LspQueryResult` tipine dönüştürür.
pub fn parse_lsp_query_result(kind: LspQueryKind, result: &Value) -> LspQueryResult {
    match kind {
        LspQueryKind::Definition => {
            let loc = if let Some(arr) = result.as_array() {
                arr.first()
            } else if result.is_object() {
                Some(result)
            } else {
                None
            };
            let Some(loc) = loc else {
                return LspQueryResult::Empty;
            };
            let uri = loc
                .get("uri")
                .or_else(|| loc.get("targetUri"))
                .and_then(|v| v.as_str());
            let range = loc
                .get("range")
                .or_else(|| loc.get("targetSelectionRange"))
                .or_else(|| loc.get("targetRange"));
            let line = range
                .and_then(|r| r.pointer("/start/line"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32
                + 1;
            let col = range
                .and_then(|r| r.pointer("/start/character"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32
                + 1;
            match uri.and_then(file_uri_to_path) {
                Some(path) => LspQueryResult::Location {
                    path,
                    line_1: line,
                    col_1: col,
                },
                None => LspQueryResult::Empty,
            }
        }
        LspQueryKind::Hover => {
            let Some(contents) = result.get("contents") else {
                return LspQueryResult::Empty;
            };
            if let Some(s) = contents.as_str() {
                return LspQueryResult::HoverText(s.to_string());
            }
            if let Some(val) = contents.get("value").and_then(|v| v.as_str()) {
                return LspQueryResult::HoverText(val.to_string());
            }
            if let Some(arr) = contents.as_array() {
                let joined = arr
                    .iter()
                    .filter_map(|item| {
                        item.as_str()
                            .or_else(|| item.get("value").and_then(|v| v.as_str()))
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if !joined.is_empty() {
                    return LspQueryResult::HoverText(joined);
                }
            }
            LspQueryResult::Empty
        }
    }
}

/// Yerel SQLite RAG (`LocalVectorDb`) ile proje klasörünü çevrimdışı (API anahtarsız) indeksler
/// ve BM25 hibrit araması yapar.
pub fn query_editor_project_rag(
    root: &Path,
    question: &str,
    reindex: bool,
    limit: usize,
) -> Result<Vec<crate::tools::vector::RagSourceHit>> {
    use crate::tools::editor::list_editor_files_recursive;
    use crate::tools::files::{run_hash_text, HashAlgorithm};
    use crate::tools::vector::chunk_text;
    use crate::tools::vector_roadmap::LocalVectorDb;

    if !root.is_dir() {
        bail!("Proje klasörü bulunamadı: {}", root.display());
    }
    let key_hex: String = run_hash_text(&root.display().to_string(), HashAlgorithm::Sha256, None)
        .digest
        .chars()
        .take(12)
        .collect();
    let db_dir = std::env::temp_dir().join("zez_editor_rag");
    std::fs::create_dir_all(&db_dir)?;
    let db_path = db_dir.join(format!("proj_{}.db", key_hex));

    let mut db = LocalVectorDb::open(&db_path)?;
    let collection = "project";
    let existing = db.list_sources(collection)?;

    if reindex || existing.is_empty() {
        let allowed_ext = [
            "rs", "go", "py", "js", "ts", "tsx", "jsx", "md", "txt", "toml", "json", "yaml", "yml",
            "html", "css", "sql",
        ];
        let files = list_editor_files_recursive(root, 400, false, true)?;
        for entry in files {
            if entry.size > 256 * 1024 {
                continue;
            }
            let ext = entry
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .unwrap_or_default();
            if !allowed_ext.contains(&ext.as_str()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&entry.path) else {
                continue;
            };
            let rel = entry
                .path
                .strip_prefix(root)
                .unwrap_or(&entry.path)
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(chunks) = chunk_text(&text, 800, 100, Some(&rel)) else {
                continue;
            };
            let texts: Vec<String> = chunks.into_iter().map(|c| c.text).collect();
            if !texts.is_empty() {
                db.upsert_chunks(collection, &rel, &texts, None, true)?;
            }
        }
    }

    if question.trim().is_empty() {
        return Ok(Vec::new());
    }
    db.search_hybrid(collection, question, None, limit, 0.0, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_mock_lsp_bin(dir: &Path) -> PathBuf {
        let src = dir.join("mock_lsp.rs");
        let bin = dir.join(if cfg!(windows) {
            "mock_lsp.exe"
        } else {
            "mock_lsp"
        });
        let code = r##"
use std::io::{self, BufRead, BufReader, BufWriter, Write};

fn read_msg<R: BufRead>(r: &mut R) -> Option<String> {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            if k.eq_ignore_ascii_case("Content-Length") {
                len = v.trim().parse().ok()?;
            }
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn write_msg<W: Write>(w: &mut W, body: &str) {
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let _ = w.write_all(header.as_bytes());
    let _ = w.write_all(body.as_bytes());
    let _ = w.flush();
}

fn extract_str<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{}\":\"", key);
    let start = s.find(&pat)? + pat.len();
    let end = s[start..].find('"')? + start;
    Some(&s[start..end])
}

fn extract_id(s: &str) -> String {
    if let Some(pos) = s.find("\"id\":") {
        let rest = s[pos + 5..].trim_start();
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        if end > 0 {
            return rest[..end].to_string();
        }
    }
    "0".to_string()
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut r = BufReader::new(stdin.lock());
    let mut w = BufWriter::new(stdout.lock());
    let (mut init_c, mut open_c, mut chg_c, mut save_c, mut close_c, mut q_c) = (0, 0, 0, 0, 0, 0);
    let mut last_text = String::new();

    while let Some(msg) = read_msg(&mut r) {
        let method = extract_str(&msg, "method").unwrap_or("");
        match method {
            "initialize" => {
                init_c += 1;
                let id = extract_id(&msg);
                // Sunucudan istemciye istek: istemci kilitlenmeden yanıtlamalı.
                write_msg(&mut w, r#"{"jsonrpc":"2.0","id":9001,"method":"workspace/configuration","params":{"items":[]}}"#);
                write_msg(&mut w, &format!(r#"{{"jsonrpc":"2.0","id":{},"result":{{"capabilities":{{"hoverProvider":true}}}}}}"#, id));
            }
            "textDocument/didOpen" => {
                open_c += 1;
                if let Some(t) = extract_str(&msg, "text") {
                    last_text = t.to_string();
                }
            }
            "textDocument/didChange" => {
                chg_c += 1;
                if let Some(t) = extract_str(&msg, "text") {
                    last_text = t.to_string();
                }
            }
            "textDocument/didSave" => {
                save_c += 1;
                if let Some(t) = extract_str(&msg, "text") {
                    last_text = t.to_string();
                }
            }
            "textDocument/didClose" => {
                close_c += 1;
            }
            "textDocument/hover" => {
                q_c += 1;
                let id = extract_id(&msg);
                let summary = format!(
                    "init={} open={} change={} save={} close={} q={} text={}",
                    init_c, open_c, chg_c, save_c, close_c, q_c, last_text
                );
                write_msg(&mut w, &format!(r#"{{"jsonrpc":"2.0","id":{},"result":{{"contents":{{"kind":"plaintext","value":"{}"}}}}}}"#, id, summary));
            }
            "shutdown" => {
                let id = extract_id(&msg);
                write_msg(&mut w, &format!(r#"{{"jsonrpc":"2.0","id":{},"result":null}}"#, id));
            }
            "exit" => break,
            _ => {}
        }
    }
}
"##;
        std::fs::write(&src, code).expect("mock_lsp.rs yazılamadı");
        let status = Command::new("rustc")
            .args(["-O", "-o"])
            .arg(&bin)
            .arg(&src)
            .status()
            .expect("rustc çalıştırılamadı");
        assert!(status.success(), "mock_lsp.rs derlenemedi");
        bin
    }

    fn mock_lsp_cmd(bin: &Path) -> LspServerCommand {
        LspServerCommand {
            language: "mock".to_string(),
            program: bin.to_string_lossy().into_owned(),
            args: Vec::new(),
            check_installed: false,
            install_hint: String::new(),
            env: Vec::new(),
        }
    }

    #[test]
    fn test_lsp_helpers_and_framing() {
        assert_eq!(
            lsp_server_spec_for_language("rust").map(|s| s.program),
            Some("rust-analyzer")
        );
        assert_eq!(
            lsp_server_spec_for_language("go").map(|s| s.program),
            Some("gopls")
        );
        assert!(lsp_server_spec_for_language("unknown").is_none());

        let hover = json!({ "contents": { "kind": "markdown", "value": "fn main()" } });
        assert_eq!(
            parse_lsp_query_result(LspQueryKind::Hover, &hover),
            LspQueryResult::HoverText("fn main()".to_string())
        );

        let def = json!([{
            "uri": "file:///tmp/demo.rs",
            "range": { "start": { "line": 4, "character": 2 } }
        }]);
        match parse_lsp_query_result(LspQueryKind::Definition, &def) {
            LspQueryResult::Location { line_1, col_1, .. } => {
                assert_eq!(line_1, 5);
                assert_eq!(col_1, 3);
            }
            other => panic!("beklenmeyen sonuç: {:?}", other),
        }

        let mut buf = Vec::new();
        write_lsp_message(&mut buf, &json!({ "ok": true })).expect("write");
        let parsed = read_lsp_message(&mut BufReader::new(buf.as_slice())).expect("read");
        assert_eq!(parsed.get("ok").and_then(|v| v.as_bool()), Some(true));
    }

    #[test]
    fn test_lsp_persistent_session_lifecycle_and_idle_timeout() {
        let root = std::env::temp_dir().join(format!(
            "zez_lsp_sess_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("main.mock");
        let bin = build_mock_lsp_bin(&root);
        let cmd = mock_lsp_cmd(&bin);

        let mgr = LspSessionManager::new(Duration::from_millis(350), Duration::from_millis(60));

        // 1. İlk sorgu oturumu başlatır ve didOpen gönderir.
        let r1 = mgr
            .query(
                &root,
                &file,
                "mock",
                &cmd,
                "v1",
                0,
                0,
                LspQueryKind::Hover,
                Duration::from_secs(5),
            )
            .expect("r1");
        assert_eq!(
            r1,
            LspQueryResult::HoverText(
                "init=1 open=1 change=0 save=0 close=0 q=1 text=v1".to_string()
            )
        );
        assert_eq!(mgr.active_count(), 1);

        // 2. Aynı içerikle ikinci sorgu initialize ve didOpen tekrarlamaz.
        let r2 = mgr
            .query(
                &root,
                &file,
                "mock",
                &cmd,
                "v1",
                0,
                0,
                LspQueryKind::Hover,
                Duration::from_secs(5),
            )
            .expect("r2");
        assert_eq!(
            r2,
            LspQueryResult::HoverText(
                "init=1 open=1 change=0 save=0 close=0 q=2 text=v1".to_string()
            )
        );

        // 3. Hızlı ardışık didChange çağrıları tek mesajda birleştirilir (debounce).
        mgr.queue_did_change(&root, &file, "mock", "mock", "v2a");
        mgr.queue_did_change(&root, &file, "mock", "mock", "v2b");
        mgr.queue_did_change(&root, &file, "mock", "mock", "v2c");
        std::thread::sleep(Duration::from_millis(140));

        let r3 = mgr
            .query(
                &root,
                &file,
                "mock",
                &cmd,
                "v2c",
                0,
                0,
                LspQueryKind::Hover,
                Duration::from_secs(5),
            )
            .expect("r3");
        assert_eq!(
            r3,
            LspQueryResult::HoverText(
                "init=1 open=1 change=1 save=0 close=0 q=3 text=v2c".to_string()
            )
        );

        // 4. didSave bekleyen didChange'i boşaltır ve didSave gönderir.
        mgr.queue_did_change(&root, &file, "mock", "mock", "v3_unsaved");
        mgr.notify_did_save(&root, &file, "mock", "mock", "v3_saved");
        let r4 = mgr
            .query(
                &root,
                &file,
                "mock",
                &cmd,
                "v3_saved",
                0,
                0,
                LspQueryKind::Hover,
                Duration::from_secs(5),
            )
            .expect("r4");
        assert_eq!(
            r4,
            LspQueryResult::HoverText(
                "init=1 open=1 change=2 save=1 close=0 q=4 text=v3_saved".to_string()
            )
        );

        // 5. didClose açık belgeyi kapatır; tekrar sorgu didOpen yapar.
        mgr.notify_did_close(&root, &file, "mock");
        let r5 = mgr
            .query(
                &root,
                &file,
                "mock",
                &cmd,
                "v4",
                0,
                0,
                LspQueryKind::Hover,
                Duration::from_secs(5),
            )
            .expect("r5");
        assert_eq!(
            r5,
            LspQueryResult::HoverText(
                "init=1 open=2 change=2 save=1 close=1 q=5 text=v4".to_string()
            )
        );

        // 6. Boşta zaman aşımı oturumu temiz kapatır.
        std::thread::sleep(Duration::from_millis(550));
        assert_eq!(mgr.active_count(), 0);

        let _ = std::fs::remove_dir_all(&root);
    }
}
