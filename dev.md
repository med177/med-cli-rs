# DEV & ROADMAP


### 1. Vektör DB & RAG (En Yüksek Etki)
- **Streaming (akışlı) sohbet yanıtı:** Ollama `/v1/chat/completions` için `stream: true` (SSE) desteği ekleyip yanıtı beklemeden kelime kelime göstermek.
- **Çok turlu sohbet hafızası:** Önceki soru-cevapları bağlamda tutarak takip soruları sorabilmek (ör. *"peki 3. adımı açıkla"*).
- **Kaynak atıfına tıklayarak önizleme:** Yanıttaki `[Kaynak 1]` etiketine tıklandığında ilgili parçanın (chunk) tam metnini ve dosya yolunu açmak.
- **PDF / DOCX / HTML metin çıkarımı:** İndeksleme ekranına düz metin/Markdown dışında PDF ve Word dokümanlarını da doğrudan yükleyebilmek.
- **Hibrit arama (Vektör + Anahtar kelime):** Özellikle Türkçe teknik terimlerde ve komut adlarında vektör benzerliğine basit kelime eşleşmesi/BM25 ekleyerek isabeti artırmak.
- **Chroma / `sqlite-vec` desteği:** Qdrant dışında tamamen yerel/dosya tabanlı (Docker gerektirmeyen) bir vektör DB seçeneği.

### 2. Yeni Pratik Araçlar (Mevcut Setin Eksik Halkaları)
- **Mini Postman (İstek Koleksiyonları & Ortamlar):** `request` aracına kayıtlı istekler ve `{{base_url}}`, `{{token}}` gibi `dev`/`prod` ortam değişkenleri eklemek.
- **Port → Süreç Bul & Kapat:** Mevcut `port` ve `ps` araçlarını birleştirip *"3000 portunu hangi uygulama kullanıyor?"* bilgisini göstermek ve tek tıkla sonlandırabilmek.
- **Canlı Log İzleyici (`tail -f`):** Dosyadaki yeni satırları anlık izleyip regex/seviye (`ERROR`, `WARN`) bazında renklendirmek ve filtrelemek.
- **Gizli Bilgi / Secret Tarayıcı:** Klasörlerde unutulmuş API anahtarı, token, private key veya `.env` sızıntılarını tespit eden hafif bir güvenlik aracı.
- **Veritabanı Hızlı Sorgu (SQLite / MySQL / PostgreSQL):** Mevcut `sql` biçimlendiriciye ek olarak gerçek bağlantıyla salt okunur sorgu ve sonuç önizleme.
- **Görsel Araçları:** PNG/JPEG/WebP dönüştürme, boyutlandırma, sıkıştırma ve EXIF temizleme.

### 3. GUI & Kullanım Kolaylığı
- **Tablo Görünümü:** `ps`, `du`, `jq`, `sql`, `sources` gibi yapısal çıktıları düz metin yerine sıralanabilir/filtrelenebilir tablo olarak göstermek.
- **Geçmiş (History) Yönetimi:** `Normal` / `History` sekmesine arama, tekil kayıt silme, tümünü temizleme ve JSON dışa aktarma eklemek.
- **Sürükle-Bırak (Drag & Drop):** Dosya veya klasörü doğrudan pencereye bırakarak `hash`, `archive`, `diff` veya `İndeksle` sayfasına aktarmak.
- **Klavye Kısayolları:** `Ctrl+Enter` ile aracı çalıştırma / RAG sorusu gönderme, `Ctrl+L` ile çıktıyı temizleme.
- **Araç Zincirleme (Mini Workflow):** Sık kullanılan adımları (ör. *JSON getir → `jq` ile süz → kopyala* veya *indir → SHA256 doğrula*) kaydedilebilir şablonlara dönüştürmek.

### 4. Bakım & Cilalama (Hızlı Kazanımlar)
- **ENG modundaki kalan placeholder çevirileri:** İlk açılışta ve bazı vektör/RAG alanlarında kalan Türkçe placeholder metinlerin İngilizceye tamamlanması.
- **CLI Release & Dokümantasyon:** Güncel varsayılan modeller (`qwen2.5:7b`, `bge-m3:latest`) ve Markdown kod bloğu düzeltmeleriyle release CLI derlemesinin yenilenmesi; `AGENTS.md` araç/test sayılarının güncellenmesi ve istenirse Türkçe `README.tr.md` eklenmesi.
- **GUI Dağıtımı:** GitHub Actions workflow'una masaüstü GUI için release paketi eklenmesi.