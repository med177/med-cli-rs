# ADR 0003: Eklenti İzin Onayı ve Yakıt Sınırlı WASM Sandbox

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-24

## Bağlam
Harici `exec` eklentileri kullanıcının tüm sistem yetkileriyle çalışır; uzaktan `git` ile eklenti kurulumu eklendiğinde güvenlik ve doğrulama gereksinimi arttı.

## Karar
- `schemas/plugin.schema.json` manifest şeması ve `zez plugin validate` doğrulayıcısı eklendi.
- Manifest'te `permissions` (`network`, `fs_read`, `fs_write`, `exec`) alanı tanımlanır; CLI `plugin run` eksik izin varsa `--allow-perms` olmadan çalıştırmaz.
- Güvenli hesaplama eklentileri için `runtime: "wasm"` ve `wasmi` tabanlı, **yakıt (fuel) sınırlı**, ağ/dosya sistemi erişimi kapalı sandbox çalıştırıcı (`run_wasm_plugin`) sunuldu.

## Sonuçlar
- Mevcut `exec` eklentileri geriye dönük uyumlu kalır; yeni eklentiler kademeli olarak WASM sandbox'a taşınabilir.
