use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

fn shannon_entropy(text: &str) -> f64 {
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut total = 0usize;
    for ch in text.chars() {
        *counts.entry(ch).or_insert(0) += 1;
        total += 1;
    }
    if total == 0 {
        return 0.0;
    }
    let total_f = total as f64;
    counts.values().fold(0.0, |acc, &c| {
        let p = c as f64 / total_f;
        acc - p * p.log2()
    })
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut file_path: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        if args[i] == "--file" && i + 1 < args.len() {
            file_path = Some(args[i + 1].clone());
            i += 2;
        } else if file_path.is_none() {
            file_path = Some(args[i].clone());
            i += 1;
        } else {
            i += 1;
        }
    }

    let Some(path_str) = file_path else {
        eprintln!("Kullanım: text-entropy --file <dosya>");
        std::process::exit(1);
    };

    let path = Path::new(&path_str);
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Dosya okunamadı ({}): {}", path.display(), e);
            std::process::exit(1);
        }
    };

    let chars = content.chars().count();
    let words = content.split_whitespace().count();
    let lines = content.lines().count();
    let approx_tokens = (chars as f64 / 4.0).ceil() as usize;
    let read_mins = (words as f64 / 220.0).max(0.1);
    let entropy = shannon_entropy(&content);

    println!("Metin & Token Analizi (Rust native eklenti)");
    println!("Dosya             : {}", path.display());
    println!("Satır / Kelime    : {} / {}", lines, words);
    println!("Karakter          : {}", chars);
    println!("Yaklaşık Token    : ~{} (LLM tahmin)", approx_tokens);
    println!("Okuma Süresi      : ~{:.1} dk", read_mins);
    println!("Shannon Entropisi : {:.3} bit/karakter", entropy);
}
