import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { spawnSync } from "node:child_process";

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith("--") && i + 1 < argv.length) {
      out[a.slice(2)] = argv[++i];
    }
  }
  return out;
}

function unescapePdfString(s) {
  return s
    .replace(/\\n/g, "\n")
    .replace(/\\r/g, "\r")
    .replace(/\\t/g, "\t")
    .replace(/\\\(/g, "(")
    .replace(/\\\)/g, ")")
    .replace(/\\\\/g, "\\");
}

function extractTextFallback(buf) {
  const latin = buf.toString("latin1");
  const streams = [];
  const re = /stream\r?\n([\s\S]*?)\r?\nendstream/g;
  let m;
  while ((m = re.exec(latin)) !== null) {
    const raw = Buffer.from(m[1], "latin1");
    let content = m[1];
    try {
      content = zlib.inflateSync(raw).toString("latin1");
    } catch {
      // Sıkıştırılmamış akış olabilir
    }
    const parts = [];
    const litRe = /\(([^()\\]*(?:\\.[^()\\]*)*)\)\s*Tj/g;
    let t;
    while ((t = litRe.exec(content)) !== null) {
      parts.push(unescapePdfString(t[1]));
    }
    const arrRe = /\[([\s\S]*?)\]\s*TJ/g;
    while ((t = arrRe.exec(content)) !== null) {
      const inner = t[1];
      const strRe = /\(([^()\\]*(?:\\.[^()\\]*)*)\)/g;
      let s;
      const chunk = [];
      while ((s = strRe.exec(inner)) !== null) {
        chunk.push(unescapePdfString(s[1]));
      }
      if (chunk.length > 0) parts.push(chunk.join(""));
    }
    if (parts.length > 0) streams.push(parts.join("\n"));
  }
  return streams.join("\n\n").trim();
}

const args = parseArgs(process.argv.slice(2));
const file = (args.file || "").trim();
const outPath = (args.out || "").trim();

if (!file || !fs.existsSync(file)) {
  console.error(`PDF dosyası bulunamadı: ${file || "(boş)"}`);
  process.exit(1);
}

let text = "";
let method = "pdftotext";
const pdftotext = spawnSync("pdftotext", ["-layout", file, "-"], { encoding: "utf8" });
if (!pdftotext.error && pdftotext.status === 0 && pdftotext.stdout.trim()) {
  text = pdftotext.stdout.trim();
} else {
  method = "yerleşik basit ayrıştırıcı";
  text = extractTextFallback(fs.readFileSync(file));
}

if (!text) {
  console.error(
    "PDF içinden metin çıkarılamadı (taranmış/görsel PDF olabilir veya daha iyi sonuç için `pdftotext` kurabilirsiniz)."
  );
  process.exit(1);
}

const title = path.basename(file);
const md = `# ${title}\n\n> Kaynak: \`${file}\` (${method})\n\n${text}\n`;

if (outPath) {
  fs.mkdirSync(path.dirname(path.resolve(outPath)), { recursive: true });
  fs.writeFileSync(outPath, md, "utf8");
  console.log(`Markdown kaydedildi: ${path.resolve(outPath)} (${md.length} karakter, ${method})`);
} else {
  process.stdout.write(md);
}
