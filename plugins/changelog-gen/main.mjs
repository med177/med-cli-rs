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
const repo = (args.repo || ".").trim();
let fromRef = (args.from || "").trim();
const toRef = (args.to || "HEAD").trim();

function git(gArgs) {
  const res = spawnSync("git", ["-C", repo, ...gArgs], { encoding: "utf8" });
  if (res.error) throw res.error;
  if (res.status !== 0) return "";
  return res.stdout.trim();
}

if (!fromRef) {
  fromRef = git(["describe", "--tags", "--abbrev=0"]);
}

const range = fromRef ? `${fromRef}..${toRef}` : toRef;
const raw = git(["log", range, "--pretty=format:%h|%s|%an|%ad", "--date=short"]);
if (!raw) {
  console.log(`Aralıkta (${range}) commit bulunamadı.`);
  process.exit(0);
}

const groups = {
  "Özellikler (feat)": [],
  "Düzeltmeler (fix)": [],
  "Yeniden Düzenleme (refactor/perf)": [],
  "Dokümantasyon & Diğer": [],
};

for (const line of raw.split(/\r?\n/)) {
  const [hash, subject, author, date] = line.split("|");
  const entry = `- ${subject} (\`${hash}\`, ${author}, ${date})`;
  const lower = (subject || "").toLowerCase();
  if (lower.startsWith("feat")) groups["Özellikler (feat)"].push(entry);
  else if (lower.startsWith("fix")) groups["Düzeltmeler (fix)"].push(entry);
  else if (lower.startsWith("refactor") || lower.startsWith("perf"))
    groups["Yeniden Düzenleme (refactor/perf)"].push(entry);
  else groups["Dokümantasyon & Diğer"].push(entry);
}

console.log(`## Changelog (${range})\n`);
for (const [title, items] of Object.entries(groups)) {
  if (items.length === 0) continue;
  console.log(`### ${title}`);
  for (const it of items) console.log(it);
  console.log("");
}
