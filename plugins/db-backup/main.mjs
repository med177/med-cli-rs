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

const args = parseArgs(process.argv.slice(2));
const engine = (args.engine || "mysql").toLowerCase();
const db = (args.db || "").trim();
const user = (args.user || "root").trim();
const container = (args.container || "").trim();
const outDir = (args.out || "./backups").trim();
const mode = (args.mode || "preview").toLowerCase();

if (!db) {
  console.error("Hata: --db <veritabani_adi> gereklidir.");
  process.exit(1);
}
if (!["mysql", "postgres"].includes(engine)) {
  console.error("Hata: --engine 'mysql' veya 'postgres' olmalıdır.");
  process.exit(1);
}

const stamp = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
const outFile = path.resolve(outDir, `${db}_${engine}_${stamp}.sql`);

let cmd = "";
let cmdArgs = [];
if (engine === "mysql") {
  const baseArgs = ["-u", user, db];
  if (container) {
    cmd = "docker";
    cmdArgs = ["exec", container, "mysqldump", ...baseArgs];
  } else {
    cmd = "mysqldump";
    cmdArgs = baseArgs;
  }
} else {
  const baseArgs = ["-U", user, "-d", db];
  if (container) {
    cmd = "docker";
    cmdArgs = ["exec", container, "pg_dump", ...baseArgs];
  } else {
    cmd = "pg_dump";
    cmdArgs = baseArgs;
  }
}

const printable = `${cmd} ${cmdArgs.join(" ")} > "${outFile}"`;
if (mode !== "apply") {
  console.log("[Önizleme / Dry-Run] Çalıştırılacak yedekleme komutu:\n");
  console.log(printable);
  console.log("\nParola gerekiyorsa MYSQL_PWD / PGPASSWORD ortam değişkenini ayarlayın.");
  console.log("Gerçekten almak için Mod alanını 'apply' yapın (--mode apply).");
  process.exit(0);
}

fs.mkdirSync(path.dirname(outFile), { recursive: true });
const outStream = fs.openSync(outFile, "w");
const res = spawnSync(cmd, cmdArgs, {
  stdio: ["ignore", outStream, "pipe"],
  encoding: "utf8",
});
fs.closeSync(outStream);

if (res.error) {
  console.error(`Komut çalıştırılamadı (${cmd}): ${res.error.message}`);
  process.exit(1);
}
if (res.status !== 0) {
  try {
    fs.unlinkSync(outFile);
  } catch {}
  console.error(`Yedekleme başarısız (kod ${res.status}):\n${res.stderr || ""}`);
  process.exit(res.status || 1);
}

const sizeKb = (fs.statSync(outFile).size / 1024).toFixed(1);
console.log(`Yedekleme tamamlandı!\nDosya: ${outFile}\nBoyut: ${sizeKb} KB`);
