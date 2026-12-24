# ADR 0001: Ortak Çekirdek ve Modüler CLI/GUI Katmanları

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-24

## Bağlam
Hem `zez` CLI hem de `zez-gui` aynı araçları sunuyordu; ancak `src/main.rs` (1.481 satır) ve `crates/zez-gui/src/main.rs` (3.290 satır) tek dosya olarak büyüdüğü için yeni araç eklemek zorlaşmış, ayrıca çıktı biçimi tutarsızdı.

## Karar
- Tüm iş mantığı `src/tools/` altında tutulur ve `src/lib.rs`'ten dışa aktarılır.
- CLI komutları `src/cli/{net,files,dev,pipe,plugin,vector}.rs` modüllerine bölünür ve `src/cli/output.rs` üzerinden global `--json` zarfı + NDJSON streaming destekler.
- GUI kabuğu `app`, `app_actions`, `tray`, `ui_*` ve `forms_*` modüllerine ayrılır.

## Sonuçlar
- Yeni bir araç eklerken çekirdek fonksiyon tek yerde yazılır; CLI ve GUI ince arayüz katmanı olarak kalır.
- Çevrimdışı birim ve CLI entegrasyon testleri GUI'ye ihtiyaç duymadan hızla çalışır.
