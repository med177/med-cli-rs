//! Geliştirici Araçları: yeni komutlar (`csv`, `bits`, `fake`, `snippet`, `git`, `env-diff`, `docker`).

use super::prelude::*;

#[derive(Subcommand)]
pub enum DevCommands {
    /// CSV görüntüleme, filtreleme ve JSON dönüştürme
    Csv {
        input: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long, default_value = ",")]
        delimiter: String,
        #[arg(long)]
        filter: Option<String>,
        #[arg(short, long, default_value = "50")]
        limit: usize,
        #[arg(long)]
        as_json: bool,
    },
    /// Sayı tabanları ve bit maskesi işlemleri (and, or, xor, shl, shr, not)
    Bits {
        value: String,
        #[arg(long)]
        op: Option<String>,
        #[arg(long)]
        operand: Option<String>,
    },
    /// Türkçe destekli sahte test verisi üretir
    Fake {
        #[arg(value_enum, default_value = "person")]
        kind: FakeKind,
        #[arg(short, long, default_value = "5")]
        count: usize,
    },
    /// cURL komutunu Rust, Python, JS veya Go HTTP koduna dönüştürür
    Snippet {
        cmd: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long, value_enum, default_value = "rust")]
        lang: SnippetLang,
    },
    /// Git commit istatistikleri ve büyük dosya tespiti
    Git {
        #[arg(default_value = ".")]
        repo: String,
        #[arg(short = 'n', long, default_value = "10")]
        top: usize,
        #[arg(long, default_value = "512")]
        min_kb: u64,
    },
    /// İki `.env` dosyasını karşılaştırır
    EnvDiff {
        left: String,
        right: String,
        #[arg(long)]
        mask: bool,
    },
    /// Docker container listesi ve log görüntüleme
    Docker {
        #[command(subcommand)]
        action: DockerAction,
    },
}

#[derive(Subcommand)]
pub enum DockerAction {
    Ps {
        #[arg(short, long)]
        all: bool,
    },
    Logs {
        container: String,
        #[arg(short = 'n', long, default_value = "100")]
        tail: usize,
    },
}

pub async fn run(cmd: DevCommands) -> Result<()> {
    match cmd {
        DevCommands::Csv {
            input,
            file,
            delimiter,
            filter,
            limit,
            as_json,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "CSV")?;
            let delim = delimiter.chars().next().unwrap_or(',');
            let rep = run_csv_parse(&raw, delim, filter.as_deref(), limit)?;
            if as_json {
                let j = csv_to_json(&rep);
                emit_data(&j);
                out!("{}", format_vector_pretty(&j)?);
            } else {
                emit_data(&rep);
                out!("{}", format_csv_table(&rep));
            }
        }
        DevCommands::Bits { value, op, operand } => {
            let rep = run_bits(&value, op.as_deref(), operand.as_deref())?;
            emit_data(&rep);
            out!("{}", format_bits_report(&rep));
        }
        DevCommands::Fake { kind, count } => {
            let items = run_fake(kind, count)?;
            emit_data(&items);
            out!("{}", items.join("\n"));
        }
        DevCommands::Snippet { cmd, file, lang } => {
            let raw = resolve_text_or_file(cmd, file.as_deref(), "cURL komutu")?;
            let code = run_http_snippet(&raw, lang)?;
            out!("{}", code);
        }
        DevCommands::Git { repo, top, min_kb } => {
            let rep = run_git_stats(Path::new(&repo), top, min_kb)?;
            emit_data(&rep);
            out!("{}", format_git_stats(&rep));
        }
        DevCommands::EnvDiff { left, right, mask } => {
            let rep = run_env_diff(Path::new(&left), Path::new(&right), mask)?;
            emit_data(&rep);
            out!("{}", format_env_diff(&rep));
        }
        DevCommands::Docker { action } => match action {
            DockerAction::Ps { all } => {
                let list = run_docker_ps(all)?;
                emit_data(&list);
                out!("{}", format_vector_pretty(&list)?);
            }
            DockerAction::Logs { container, tail } => {
                let logs = run_docker_logs(&container, tail)?;
                outp!("{}", logs);
            }
        },
    }
    Ok(())
}
