import fs from "node:fs";
import path from "node:path";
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

function hasCmd(name) {
  const res = spawnSync(name, ["-version"], { stdio: "ignore" });
  return !res.error && res.status === 0;
}

const args = parseArgs(process.argv.slice(2));
const input = (args.input || "").trim();
const output = (args.output || "").trim();
const width = Number(args.width) || 1200;
const mode = (args.mode || "preview").toLowerCase();

if (!input || !fs.existsSync(input)) {
  console.error(`Kaynak görsel bulunamadı: ${input || "(boş)"}`);
  process.exit(1);
}
if (!output) {
  console.error("Hata: --output <cikis.webp|png|jpg> gereklidir.");
  process.exit(1);
}

const useMagick = hasCmd("magick");
const useFfmpeg = !useMagick && hasCmd("ffmpeg");

if (!useMagick && !useFfmpeg) {
  console.error("Ne `magick` (ImageMagick) ne de `ffmpeg` bulundu.");
  process.exit(1);
}

const cmd = useMagick ? "magick" : "ffmpeg";
const cmdArgs = useMagick
  ? [input, "-resize", `${width}x`, output]
  : ["-y", "-i", input, "-vf", `scale=${width}:-1`, output];

if (mode !== "apply") {
  console.log(`[Önizleme / Dry-Run] Seçilen araç: ${cmd}`);
  console.log(`Komut: ${cmd} ${cmdArgs.join(" ")}`);
  console.log("\nGerçekten dönüştürmek için Mod alanını 'apply' yapın (--mode apply).");
  process.exit(0);
}

fs.mkdirSync(path.dirname(path.resolve(output)), { recursive: true });
const res = spawnSync(cmd, cmdArgs, { encoding: "utf8" });
if (res.status !== 0) {
  console.error(res.stderr || `${cmd} çıkış kodu: ${res.status}`);
  process.exit(res.status || 1);
}

const kb = (fs.statSync(output).size / 1024).toFixed(1);
console.log(`Dönüştürme tamamlandı!\nDosya: ${path.resolve(output)}\nBoyut: ${kb} KB (${cmd})`);
