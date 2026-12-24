import fs from "node:fs";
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
const dbPath = (args.db || "").trim();
const sql = (args.sql || "").trim();

if (!dbPath) {
  console.error("Hata: --db <dosya.db> parametresi gereklidir.");
  process.exit(1);
}
if (!fs.existsSync(dbPath)) {
  console.error(`Veritabanı dosyası bulunamadı: ${dbPath}`);
  process.exit(1);
}

const query =
  sql ||
  "SELECT name AS tablo, type AS tur FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name;";

// Güvenlik: yalnızca salt okunur sorgulara izin ver
const head = query.replace(/^--.*$/gm, "").trim().split(/\s+/)[0]?.toUpperCase() || "";
if (!["SELECT", "PRAGMA", "EXPLAIN", "WITH"].includes(head)) {
  console.error(`Güvenlik: Yalnızca salt okunur sorgulara izin verilir (alınan: '${head}').`);
  process.exit(1);
}

// Önce Node yerleşik node:sqlite dene (Node 22+), yoksa sqlite3 CLI kullan
let usedFallback = false;
try {
  const sqlite = await import("node:sqlite");
  const db = new sqlite.DatabaseSync(dbPath, { readOnly: true });
  const rows = db.prepare(query).all();
  db.close();
  if (rows.length === 0) {
    console.log("(Sonuç boş — 0 satır)");
  } else {
    console.log(formatTable(rows));
  }
} catch (err) {
  if (err?.code === "ERR_UNKNOWN_BUILTIN_MODULE") {
    usedFallback = true;
  } else if (String(err?.message || "").includes("sqlite")) {
    console.error(`SQLite hatası: ${err.message}`);
    process.exit(1);
  } else {
    usedFallback = true;
  }
}

if (usedFallback) {
  const res = spawnSync("sqlite3", ["-readonly", "-header", "-column", dbPath, query], {
    encoding: "utf8",
  });
  if (res.error) {
    console.error(`sqlite3 çalıştırılamadı: ${res.error.message}`);
    process.exit(1);
  }
  if (res.status !== 0) {
    console.error(res.stderr || `sqlite3 çıkış kodu: ${res.status}`);
    process.exit(res.status || 1);
  }
  console.log(res.stdout.trim() || "(Sonuç boş — 0 satır)");
}

function formatTable(rows) {
  const cols = Object.keys(rows[0]);
  const widths = cols.map((c) =>
    Math.min(
      40,
      Math.max(c.length, ...rows.map((r) => String(r[c] ?? "").length))
    )
  );
  const clip = (s, w) => {
    const str = String(s ?? "");
    return str.length > w ? str.slice(0, w - 1) + "…" : str.padEnd(w);
  };
  const lines = [];
  lines.push(cols.map((c, i) => clip(c, widths[i])).join("  "));
  lines.push(widths.map((w) => "-".repeat(w)).join("  "));
  for (const r of rows) {
    lines.push(cols.map((c, i) => clip(r[c], widths[i])).join("  "));
  }
  lines.push(`\nToplam: ${rows.length} satır`);
  return lines.join("\n");
}
