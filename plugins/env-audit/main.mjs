import fs from "node:fs";
import path from "node:path";

const SKIP_DIRS = new Set([".git", "target", "node_modules", "dist", "build", ".next", ".venv"]);
const EXTS = new Set([".rs", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".py", ".go"]);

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

function readEnvKeys(envPath) {
  const keys = new Set();
  if (!fs.existsSync(envPath)) return keys;
  const raw = fs.readFileSync(envPath, "utf8").replace(/^\uFEFF/, "");
  for (const line of raw.split(/\r?\n/)) {
    const t = line.trim();
    if (!t || t.startsWith("#")) continue;
    const eq = t.indexOf("=");
    if (eq > 0) keys.add(t.slice(0, eq).trim());
  }
  return keys;
}

const PATTERNS = [
  /process\.env\.([A-Z_][A-Z0-9_]*)/g,
  /std::env::var\(\s*"([A-Z_][A-Z0-9_]*)"\s*\)/g,
  /os\.getenv\(\s*["']([A-Z_][A-Z0-9_]*)["']/g,
  /os\.Getenv\(\s*"([A-Z_][A-Z0-9_]*)"\s*\)/g,
  /env!\(\s*"([A-Z_][A-Z0-9_]*)"\s*\)/g,
];

function walk(dir, found) {
  let entries = [];
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const e of entries) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (!SKIP_DIRS.has(e.name)) walk(full, found);
    } else if (EXTS.has(path.extname(e.name).toLowerCase())) {
      let text = "";
      try {
        text = fs.readFileSync(full, "utf8");
      } catch {
        continue;
      }
      for (const re of PATTERNS) {
        re.lastIndex = 0;
        let m;
        while ((m = re.exec(text)) !== null) {
          const key = m[1];
          if (!found.has(key)) found.set(key, []);
          const arr = found.get(key);
          if (arr.length < 3) arr.push(full);
        }
      }
    }
  }
}

const args = parseArgs(process.argv.slice(2));
const rootDir = path.resolve(args.dir || ".");
const envFile = path.isAbsolute(args.env || "")
  ? args.env
  : path.join(rootDir, args.env || ".env");

const defined = readEnvKeys(envFile);
const used = new Map();
walk(rootDir, used);

const usedKeys = [...used.keys()].sort();
const missing = usedKeys.filter((k) => !defined.has(k));
const unused = [...defined].filter((k) => !used.has(k)).sort();

console.log(`ENV Denetimi — ${rootDir}`);
console.log(`.env dosyası : ${envFile} (${fs.existsSync(envFile) ? `${defined.size} anahtar` : "bulunamadı"})`);
console.log(`Kodda geçen  : ${usedKeys.length} benzersiz ortam değişkeni\n`);

console.log(`Eksik Anahtarlar (.env içinde olmayan: ${missing.length}):`);
if (missing.length === 0) console.log("  (yok)");
for (const k of missing) {
  console.log(`  - ${k}`);
}

console.log(`\nKullanılmayan Anahtarlar (kodda rastlanmayan: ${unused.length}):`);
if (unused.length === 0) console.log("  (yok)");
for (const k of unused) {
  console.log(`  - ${k}`);
}
