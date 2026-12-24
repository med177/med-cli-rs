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
        #[arg(short, long, required = true)]
        step: Vec<String>,
    },
}

pub async fn run(cmd: PipeCommands) -> Result<()> {
    match cmd {
        PipeCommands::Pipe { input, file, step } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "pipe girdisi")?;
            let report = run_pipeline(&raw, &step).await?;
            emit_data(&report);
            out!("{}", report.output);
        }
    }
    Ok(())
}
