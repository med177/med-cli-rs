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

const TEMPLATES = {
  "code-review": {
    desc: "Kod inceleme (hata, güvenlik, performans, okunabilirlik)",
    tr: (x) =>
      `Aşağıdaki kodu kıdemli bir yazılım mühendisi gibi incele. Hataları, güvenlik risklerini, performans darboğazlarını ve somut iyileştirme önerilerini önem sırasına göre Türkçe listele.\n\n\`\`\`\n${x || "<KOD>"}\n\`\`\``,
    en: (x) =>
      `Review the following code as a senior software engineer. List bugs, security risks, performance issues, and concrete improvements ordered by severity.\n\n\`\`\`\n${x || "<CODE>"}\n\`\`\``,
  },
  "sql-optimize": {
    desc: "SQL sorgu optimizasyonu ve indeks önerisi",
    tr: (x) =>
      `Aşağıdaki SQL sorgusunu performans açısından analiz et. Olası indeks önerilerini, tam tablo taraması risklerini ve daha hızlı yeniden yazılmış halini Türkçe açıkla.\n\n\`\`\`sql\n${x || "<SQL>"}\n\`\`\``,
    en: (x) =>
      `Analyze the following SQL query for performance. Suggest indexes, highlight full-table scan risks, and provide a faster rewritten version.\n\n\`\`\`sql\n${x || "<SQL>"}\n\`\`\``,
  },
  "commit-msg": {
    desc: "Conventional Commits mesajı üretimi",
    tr: (x) =>
      `Aşağıdaki değişiklik özetinden Conventional Commits standardına uygun (feat/fix/refactor/docs/chore) kısa ve net bir commit mesajı üret (başlık <= 72 karakter).\n\nDeğişiklikler:\n${x || "<DIFF veya ÖZET>"}`,
    en: (x) =>
      `Generate a concise Conventional Commits message (feat/fix/refactor/docs/chore, title <= 72 chars) for the changes below.\n\nChanges:\n${x || "<DIFF or SUMMARY>"}`,
  },
  "rag-system": {
    desc: "Kaynaklara sadık RAG sistem talimatı",
    tr: (x) =>
      `Sen yalnızca verilen kaynak bağlamına dayanarak yanıt veren bir asistansın. Bilgi kaynaklarda yoksa uydurma, açıkça "Kaynaklarda bu bilgi yer almıyor." yaz. Kullandığın her bilgiyi [Kaynak N] olarak referans göster.\n\nEk kural: ${x || "Türkçe, net ve maddeler halinde yanıtla."}`,
    en: (x) =>
      `You are an assistant that answers strictly from the provided source context. Never fabricate information; state clearly if the answer is not in the sources. Cite references as [Source N].\n\nExtra rule: ${x || "Be concise and use bullet points."}`,
  },
};

const args = parseArgs(process.argv.slice(2));
const tpl = (args.template || "").trim().toLowerCase();
const input = args.input || "";
const lang = (args.lang || "tr").toLowerCase() === "en" ? "en" : "tr";

if (!tpl) {
  console.log("Mevcut Prompt Şablonları:\n");
  for (const [key, val] of Object.entries(TEMPLATES)) {
    console.log(`  - ${key.padEnd(18)} ${val.desc}`);
  }
  console.log("\nKullanım: --template code-review --input \"...\"");
  process.exit(0);
}

const found = TEMPLATES[tpl];
if (!found) {
  console.error(`Şablon bulunamadı: '${tpl}'. Mevcutlar: ${Object.keys(TEMPLATES).join(", ")}`);
  process.exit(1);
}

console.log(found[lang](input));
