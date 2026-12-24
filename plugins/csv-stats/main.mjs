import fs from "node:fs";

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

function splitCsvLine(line, delim) {
  const cells = [];
  let cur = "";
  let inQuotes = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') {
        cur += '"';
        i++;
      } else {
        inQuotes = !inQuotes;
      }
    } else if (ch === delim && !inQuotes) {
      cells.push(cur.trim());
      cur = "";
    } else {
      cur += ch;
    }
  }
  cells.push(cur.trim());
  return cells;
}

function detectDelimiter(headerLine) {
  const candidates = [",", ";", "\t", "|"];
  let best = ",";
  let bestCount = -1;
  for (const d of candidates) {
    const c = headerLine.split(d).length - 1;
    if (c > bestCount) {
      bestCount = c;
      best = d;
    }
  }
  return best;
}

const args = parseArgs(process.argv.slice(2));
const file = (args.file || "").trim();
if (!file || !fs.existsSync(file)) {
  console.error(`Dosya bulunamadı: ${file || "(boş)"}`);
  process.exit(1);
}

const raw = fs.readFileSync(file, "utf8").replace(/^\uFEFF/, "");
let rows = [];
let cols = [];

if (file.toLowerCase().endsWith(".json") || raw.trimStart().startsWith("[")) {
  const parsed = JSON.parse(raw);
  if (!Array.isArray(parsed)) {
    console.error("JSON dosyası bir dizi ([...]) olmalıdır.");
    process.exit(1);
  }
  const colSet = new Set();
  for (const item of parsed) {
    if (item && typeof item === "object") {
      Object.keys(item).forEach((k) => colSet.add(k));
    }
  }
  cols = [...colSet];
  rows = parsed.map((item) => cols.map((c) => item?.[c] ?? ""));
} else {
  const lines = raw.split(/\r?\n/).filter((l) => l.trim().length > 0);
  if (lines.length === 0) {
    console.log("Dosya boş.");
    process.exit(0);
  }
  const delim = args.delimiter || detectDelimiter(lines[0]);
  cols = splitCsvLine(lines[0], delim);
  rows = lines.slice(1).map((l) => splitCsvLine(l, delim));
}

console.log(`Dosya : ${file}`);
console.log(`Satır : ${rows.length} | Sütun: ${cols.length}\n`);
console.log(
  "SÜTUN                      BOŞ    BENZERSİZ  TİP      ÖZET"
);
console.log("-".repeat(82));

for (let i = 0; i < cols.length; i++) {
  const name = cols[i];
  let empty = 0;
  const uniq = new Set();
  const nums = [];
  for (const r of rows) {
    const v = r[i];
    const s = v === null || v === undefined ? "" : String(v).trim();
    if (s === "") {
      empty++;
    } else {
      uniq.add(s);
      const n = Number(s.replace(",", "."));
      if (Number.isFinite(n)) nums.push(n);
    }
  }
  const nonEmpty = rows.length - empty;
  const isNumeric = nonEmpty > 0 && nums.length === nonEmpty;
  let summary = "";
  if (isNumeric) {
    const min = Math.min(...nums);
    const max = Math.max(...nums);
    const avg = nums.reduce((a, b) => a + b, 0) / nums.length;
    summary = `min=${min} | ort=${avg.toFixed(2)} | max=${max}`;
  } else {
    const sample = [...uniq].slice(0, 3).join(", ");
    summary = sample ? `ör: ${sample}` : "-";
  }
  console.log(
    `${name.slice(0, 25).padEnd(26)} ${String(empty).padEnd(6)} ${String(uniq.size).padEnd(10)} ${(isNumeric ? "sayı" : "metin").padEnd(8)} ${summary}`
  );
}
