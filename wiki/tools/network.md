# Ağ & Güvenlik Araçları (24 araç)

**Kaynaklar:** `src/tools/{network,network_extra,network_more,extras,network_roadmap}.rs` | **CLI:** `src/main.rs`, `src/cli/net.rs` | **GUI:** `forms_network*`, `forms_extras`, `forms_roadmap`.

Paylaşılan HTTP istemci havuzu (`shared_http_client`), sınırlı eşzamanlı `run_port_check` (`Semaphore(64)`) / `run_probe` (`Semaphore(16)`) ve `128 KiB` tamponlu akışlı `run_download` kullanılır.

| Araç | Kısa Açıklama |
| --- | --- |
| `request` | `GET`/`POST`/`PUT`/`DELETE` HTTP istemcisi (`-H` başlıklar) |
| `ping` | ICMP ping (DNS çözümleme dahil) |
| `port` | TCP port ve aralık kontrolü |
| `download` | URL'den diske dosya indirme |
| `dns` | `A`, `AAAA`, `CNAME`, `MX`, `TXT`, `NS` DNS sorguları |
| `tls` | Uzak SSL/TLS sertifika inceleme |
| `headers` | Redirect zinciri ve güvenlik başlıkları |
| `ip` | Yerel arayüzler ve opsiyonel genel IP |
| `subnet` | IPv4 CIDR hesaplayıcı |
| `whois` | TCP 43 WHOIS sorgulama |
| `serve` | Yerel statik HTTP sunucusu (testlerde de kullanılır) |
| `bench` | Eşzamanlı HTTP yük testi |
| `lookup` | Çevrimdışı HTTP durum kodu ve port sözlüğü |
| `mac` | MAC biçimlendirme ve üretme |
| `probe` | Toplu URL durum ve gecikme kontrolü |
| `ws` | WebSocket (`ws://`/`wss://`) istemcisi |
| `crypto` | `HMAC-SHA256`, `PBKDF2`, şifre gücü |
| `port-proc` | Portu kullanan süreci bulma / sonlandırma |
| `traceroute` | Hop-hop yol analizi (sistem komutu + TCP fallback) |
| `scan` | CIDR host ve port tarama |
| `speedtest` | İndirme/yükleme hız ölçümü (Mbps) |
| `mail-check` | MX, SPF, DMARC ve DKIM DNS denetimi |
| `proxy` | Yerel istek/yanıt loglayıcı ters HTTP proxy |
| `graphql` | GraphQL sorgu ve şema introspection istemcisi |
