//! İş akışı / zincirleme: `pipe` komutu.

use super::prelude::*;

#[derive(Subcommand)]
pub enum PipeCommands {
    /// Bir aracın çıktısını diğerine girdi olarak aktararak adım zinciri çalıştırır
    Pipe {
        /// Başlangıç metni (`--file` verilmezse)
        input: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        /// Zincir adımları (ör. `--step json-pretty --step jq:users[0].email --step hash:sha256`)
        #[arg(short, long)]
        step: Vec<String>,
        /// Kayıtlı JSON veya YAML iş akışı dosyası (`steps` ve opsiyonel `input` içerir)
        #[arg(short, long)]
        workflow: Option<String>,
    },
}

pub async fn run(cmd: PipeCommands) -> Result<()> {
    match cmd {
        PipeCommands::Pipe {
            input,
            file,
            step,
            workflow,
        } => {
            let report = if let Some(wf_path) = workflow {
                let override_in = if input.is_some() || file.is_some() {
                    Some(resolve_text_or_file(
                        input,
                        file.as_deref(),
                        "pipe girdisi",
                    )?)
                } else {
                    None
                };
                run_workflow_file(Path::new(&wf_path), override_in.as_deref()).await?
            } else {
                let raw = resolve_text_or_file(input, file.as_deref(), "pipe girdisi")?;
                run_pipeline(&raw, &step).await?
            };
            emit_data(&report);
            out!("{}", report.output);
        }
    }
    Ok(())
}
