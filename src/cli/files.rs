//! Dosya & Sistem: yeni komutlar (`sync`, `encrypt`, `decrypt`, `image`, `pdf`, `tree`, `replace`).

use super::prelude::*;

#[derive(Subcommand)]
pub enum FileCommands {
    /// İki dizini tek yönlü senkronize eder (varsayılan: önizleme / dry-run)
    Sync {
        source: String,
        destination: String,
        #[arg(long)]
        delete: bool,
        #[arg(long)]
        apply: bool,
    },
    /// Dosyayı AES-256-GCM + Argon2id ile şifreler
    Encrypt {
        input: String,
        #[arg(short, long)]
        output: String,
        #[arg(short, long)]
        password: String,
    },
    /// `zez encrypt` ile şifrelenmiş dosyayı çözer
    Decrypt {
        input: String,
        #[arg(short, long)]
        output: String,
        #[arg(short, long)]
        password: String,
    },
    /// Görsel bilgi/EXIF okuma, yeniden boyutlandırma, dönüştürme ve EXIF temizleme
    Image {
        #[command(subcommand)]
        action: ImageAction,
    },
    /// PDF metin çıkarma, bilgi, birleştirme ve bölme
    Pdf {
        #[command(subcommand)]
        action: PdfAction,
    },
    /// `.gitignore` uyumlu dizin ağacı görünümü
    Tree {
        #[arg(default_value = ".")]
        path: String,
        #[arg(short = 'L', long)]
        depth: Option<usize>,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(long)]
        no_ignore: bool,
    },
    /// Dizin genelinde regex ile toplu arama-değiştirme (varsayılan: önizleme)
    Replace {
        #[arg(default_value = ".")]
        path: String,
        #[arg(short = 'f', long)]
        pattern: String,
        #[arg(short = 'r', long)]
        replacement: String,
        #[arg(short, long)]
        ext: Option<String>,
        #[arg(short = 'i', long)]
        ignore_case: bool,
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Subcommand)]
pub enum ImageAction {
    Info { path: String },
    Convert {
        input: String,
        #[arg(short, long)]
        output: String,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
    },
}

#[derive(Subcommand)]
pub enum PdfAction {
    Info { path: String },
    Text { path: String },
    Merge {
        #[arg(short, long, required = true)]
        output: String,
        inputs: Vec<String>,
    },
    Split {
        input: String,
        #[arg(short, long, default_value = "./pdf_pages")]
        output_dir: String,
    },
}

pub async fn run(cmd: FileCommands) -> Result<()> {
    match cmd {
        FileCommands::Sync {
            source,
            destination,
            delete,
            apply,
        } => {
            let report = run_sync(Path::new(&source), Path::new(&destination), delete, apply)?;
            emit_data(&report);
            out!("{}", format_sync_report(&report));
        }
        FileCommands::Encrypt {
            input,
            output,
            password,
        } => {
            let bytes = run_encrypt_file(Path::new(&input), Path::new(&output), &password)?;
            let summary = serde_json::json!({ "input": input, "output": output, "bytes": bytes });
            emit_data(&summary);
            out!("✓ Şifrelendi: {} ({})", output, format_bytes(bytes));
        }
        FileCommands::Decrypt {
            input,
            output,
            password,
        } => {
            let bytes = run_decrypt_file(Path::new(&input), Path::new(&output), &password)?;
            let summary = serde_json::json!({ "input": input, "output": output, "bytes": bytes });
            emit_data(&summary);
            out!("✓ Çözüldü: {} ({})", output, format_bytes(bytes));
        }
        FileCommands::Image { action } => match action {
            ImageAction::Info { path } => {
                let info = run_image_info(Path::new(&path))?;
                emit_data(&info);
                out!("{}", format_image_info(&info));
            }
            ImageAction::Convert {
                input,
                output,
                width,
                height,
            } => {
                let msg = run_image_transform(Path::new(&input), Path::new(&output), width, height)?;
                out!("{}", msg);
            }
        },
        FileCommands::Pdf { action } => match action {
            PdfAction::Info { path } => {
                let info = run_pdf_info(Path::new(&path))?;
                emit_data(&info);
                out!(
                    "PDF: {} | Sayfa: {} | Sürüm: {} | Boyut: {}",
                    info.path,
                    info.pages,
                    info.version,
                    format_bytes(info.size_bytes)
                );
            }
            PdfAction::Text { path } => {
                let text = run_pdf_extract_text(Path::new(&path))?;
                out!("{}", text);
            }
            PdfAction::Merge { output, inputs } => {
                let paths: Vec<PathBuf> = inputs.into_iter().map(PathBuf::from).collect();
                out!("{}", run_pdf_merge(&paths, Path::new(&output))?);
            }
            PdfAction::Split { input, output_dir } => {
                let written = run_pdf_split(Path::new(&input), Path::new(&output_dir))?;
                emit_data(&written);
                out!(
                    "✓ {} sayfa oluşturuldu -> {}",
                    written.len(),
                    output_dir
                );
            }
        },
        FileCommands::Tree {
            path,
            depth,
            all,
            no_ignore,
        } => {
            let report = run_tree(Path::new(&path), depth, all, !no_ignore)?;
            emit_data(&report);
            out!("{}", format_tree_report(&report));
        }
        FileCommands::Replace {
            path,
            pattern,
            replacement,
            ext,
            ignore_case,
            apply,
        } => {
            let report = run_bulk_replace(
                Path::new(&path),
                &pattern,
                &replacement,
                ext.as_deref(),
                apply,
                ignore_case,
            )?;
            emit_data(&report);
            out!("{}", format_bulk_replace_report(&report));
        }
    }
    Ok(())
}
