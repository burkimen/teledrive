# TORHUN Anayasası — Evrensel Proje Standartları

> **Bu belge tüm projelerimiz için geçerli, değişmez anayasadır.**
> Go, Rust, Flutter, Next.js — dil fark etmez, her projede birebir uygulanır.

---

## 1. Dizin Yapısı: Atomik Sanat Eseri

Proje dizin sistemi bir kütüphane gibi olmalı: her kitap kategorisinde, her kategori rafında sıralı, her dosya yerli yerinde. Dizine girmeden önce içinde ne olduğunu bilmeliyim.

### Kurallar:
- Her dizin adı **İngilizce ve kendini anlatır** — `helpers/`, `utils/`, `misc/` gibi muğlak isimler **yasak**
- Hiçbir dizinde **kullanılmayan, geçici veya ait olmayan dosya** bulunmaz
- Log dosyaları, build artıkları, `.DS_Store`, `Thumbs.db` gibi dosyalar proje dizininde **yaşamaz** → `.gitignore` ile engellenir
- `dist/`, `build/`, `node_modules/` gibi output dizinleri repo'da tutulmaz, `.gitignore`'da olur
- Geçici test dosyaları (`*_test.go` hariç) commit edilmez
- **Geçici çalışma/doğrulama dizinleri YALNIZ `D:/torhun-atolye/` altında açılır; `D:/Projects/` altında geçici dizin açmak yasaktır.**
- **Her iş turunun sonunda kendi çalışma dizininden doğan `flutter_tester.exe` süreçleri kapatılır; süreç öldürme yalnız KENDİ geçici yoluyla eşleşen PID'lere yapılır (tümüne `taskkill /IM` yasak).**
- **Son düzenlemeden sonra ÖNCE `flutter analyze` koşulur (hızlı); uyarı/hata varsa DÜZELTİLİP yeniden koşulur. SONRA tam süit koşulur. Süit bitince `flutter analyze` bir kez daha teyit edilir (süit kaynağı değiştirmez).**
- **Her işçi `flutter analyze` çıktısını `D:/torhun-atolye/olcum/<sha>-analyze.txt` dosyasına yazar; raporunda özet satırını (hata/uyarı/info sayıları) BİREBİR alıntılar. Yayıncı, o dosyanın ZAMAN DAMGASININ commit'ten SONRA olduğunu doğrular; değilse yayınlamaz.**
- **OPERASYONEL SIRA (21'in uygulanması, 2026-09-29 eki):** Son düzenleme → `flutter analyze` (uyarı/hata varsa DÜZELT ve yeniden koş) → tam süit → `git commit -- <yol>` → **COMMIT'TEN SONRA** `flutter analyze` TEYİDİ; çıktı `D:/torhun-atolye/olcum/<sha>-analyze.txt` olarak **O AN** yazılır ve raporda özet satırı BİREBİR alıntılanır. Teyit commit'ten ÖNCE alınırsa kanıt **GEÇERSİZ** sayılır.
- **WINDOWS ÇALIŞTIRMA KLASÖRÜ (2026-10-02 eki):** kum havuzuna/dağıtım klasörüne uygulama kopyalanırken `ui/build/windows/x64/runner/{Release,Debug}/` klasörünün **TAMAMI** kopyalanır — exe + `flutter_windows.dll` + `data/` + motor `torhun_odak.dll` + dokuz eklenti DLL'i. **`torhun_odak.exe` dosyasını TEK BAŞINA kopyalamak yasaktır**: eksik klasörde exe uygulama koduna girmeden `torhun_odak.exe - Sistem Hatası … <eklenti>.dll bulunamadı` diyalogunu açar (diyaloğun sahibi `csrss.exe`'dir, exe ölmüştür). Bu bir uygulama hatası değil, kurulum hatasıdır — önce eksik klasör kopyalanmış mı ölçülür.
- **PAYLAŞILAN AĞAÇTA `git stash` / `git checkout` / `git reset` YASAK (24. madde, 2026-10-02 eki):** Aynı ağaçta birden çok işçi çalışırken `git stash`, `git stash pop`, `git checkout -- <yol>`, `git reset` **kesinlikle yasaktır.** Bu komutlar ağacın TAMAMINI etkiler ve **başka bir işçinin kaydedilmemiş dosyalarını siler** (ölçüldü: 2026-10-02, `ayarlar-v11` işçisinin `settings_select_field.dart`ı iki kez kayboldu). Her işçi **yeşil olur olmaz** `git commit -- <yol>` (pathspec) ile **hemen** commit atar; commit'lenmemiş iş **biriktirmez**. Kendi değişikliğini geri almak gerekiyorsa **yalnız kendi dosyalarında** ve **hemen ardından** durumu raporlar. Kardeş işçinin dosyasına `checkout`/`stash` ile dokunmak **veri kaybıdır** ve tekrarı iş kabul edilmez.

- **EK: PATHSPEC'SİZ `git commit` DE YASAK (24. madde eki, 2026-10-03):** 24. maddenin kendisi bir tuzağı çözmedi: yasak olan `stash/checkout/reset` **değil**, index'i süpüren **`git commit -m "..."`** idi. Paylaşılan ağaçta kardeş işçinin **staged SİLMELERİ** varken pathspec'siz commit, o silmeleri de kendi commit'ine katar (ölçüldü: 2026-10-03, `2d24f846` — 4 lib + 5 test dosyası yanlışlıkla commit'lendi; düzeltme `cc0992bf` ve onun revert'i ile yapıldı, geçmişte durdu). **Kural:** (a) dosya ekleyerek commit atarken **her zaman** `git commit -m "..." -- <yol1> <yol2>` yazılır; (b) index'te ne olduğundan emin değilsen **önce** `git diff --cached --name-only` çalıştırılır; (c) yol listesinde **senin** olmayan bir yol görürsen commit atılmaz, durum raporlanır.
- **GÖRSEL KAPI PENCERESİ 2. EKRANDA AÇILIR (25. madde, 2026-10-02 eki):** Görsel kapı/ölçüm pencereleri **2. ekranda** açılır; **1. ekrana taşmaz.** 2. ekran yoksa 1. ekranın **sağ yarısı** kullanılır ve bu durum rapora yazılır. Pencere, hedef ekranın **çalışma alanını aşmaz** (ölçülen bu makinede: 2. ekran `\\.\DISPLAY2` çalışma alanı `X=1920, Y=0, 1920×1032`; 1. ekran `\\.\DISPLAY1` `X=0, Y=0, 1920×1032`).

### Dizin adlandırma standardı:
- Tüm dizin adları İngilizce olur (örn. `src/`, `lib/`, `core/`, `engine/`, `ui/`, `cli/`, `server/`)
- Dizin adı içeriğini açıklar — `engine/` motor kodu, `ui/` arayüz kodu, `vault/` kasa işlemleri
- Proje türüne göre: `lib/` (Flutter/Dart), `src/` (genel), `engine/` (Go/Rust backend), `ui/` (masaüstü/web arayüz)

### Dizin haritası okunabilirliği:
```
src/
├── handlers/     → HTTP request handler'ları
├── models/       → Veri modelleri
├── services/     → İş mantığı
└── config/       → Yapılandırma

ui/
├── lib/
│   ├── screens/  → Ekranlar ve widget'lar
│   ├── state/    → Uygulama durumu
│   └── theme/    → Tema sistemi
├── linux/
├── macos/
└── windows/

engine/
├── core/         → Çekirdek motor
├── vault/        → Kasa işlemleri
├── search/       → Arama motoru
├── bridge/       → FFI/Köprü dış-açımları
└── storage/      → Dosya-sistemi soyutlaması

locales/
├── tr.json       → Türkçe çeviriler (varsayılan)
└── en.json       → İngilizce çeviriler (ikincil)
```

Her dizin adı %100 doğruyu söyler. İçeriğe girmeden bilirim.

---

## 2. Arayüz Dili: Türkçe Varsayılan

İki ayrı dil katmanı vardır. Her ikisi de zorunludur.

### Kod dili: İngilizce (bağlayıcı)
- Değişkenler, fonksiyonlar, sınıflar, dosya ve dizin adları → **İngilizce**
- Yorumlar, doc string'ler → **İngilizce**
- Commit mesajları → **İngilizce**

**KOD DİLİ KURALI (bağlayıcı, ölçülen):** Kod içindeki **tanımlayıcılar ve yorumlar İngilizce olmalıdır**; kullanıcıya görünen **her** metin ARB/JSON dosyasından gelir (Türkçe dâhil). Bu repo'da ölçülen iki olay bunun tersini kanıtladı: `naming_language_gate_test` borcu iki dalga üst üste birikti (1100/10635 ve 1103/10648) çünkü işçilere **Türkçe** brief verilirken brief'lerde bu satır yoktu. `naming_language_gate_test` bu kuralın **mandalıdır**: **taban sayıları YÜKSELTİLMEZ** — yeni Türkçe tanımlayıcı/yorum **çevrilir** (İngilizceye döner). Tabana dokunmak, yeni borcu yasaklamak veya eşiği gevşetmek **yasaktır**. Her işçi brief'inin SINIR bloğunda bu satır **zorunludur** (bkz. `docs/isci-brief-kurallari.md`).

Her işçi commit'ten önce isim dili mandalını koşar: `npm run arch:guard` + `node src/core/validate.js` (i18n parite).

### Arayüz dili: Türkçe (varsayılan) + İngilizce (ikincil)
- Son kullanıcıya gösterilen **TÜM metinler** → Türkçe varsayılan
- İkinci dil → İngilizce
- `locales/tr.json` → varsayılan dil dosyası
- `locales/en.json` → ikincil dil dosyası
- Kullanıcı uygulama ayarlarından dil değiştirebilir

### Uygulama
- `locales/` dosyaları her iki dili içerir
- Runtime'da kullanıcı tercihine göre yüklenir
- Yeni dil eklemek: `locales/{kod}.json` eklemek yeterli
- Hiçbir kullanıcı görünür metin kod içinde hardcoded olamaz (Bölüm 3'le uyumlu)

---

## 3. Atomik Yapı: Tek Kaynak Prensibi

Her molekül projede **yalnızca bir kez** yazılıp **tek kaynaktan** birçok kez kullanılır.

### Ne nerede?
| İhtiyaç | Çözüm | Konum |
|---------|-------|-------|
| Metin/çeviri | Merkezi dil sistemi | `locales/*.json` |
| Renk/stil/tema | Merkezi tema sistemi | `ui/lib/theme/` veya `themes/` |
| Icon/asset | Merkezi asset klasörü | `assets/` |
| Config | Merkezi config yapısı | `config.json` + runtime loader |
| Log | Harici dosya, repo'da değil | `~/.config/APP/logs/` veya `.gitignore` |

### Kesinlikle yasak:
- Kod içinde hardcoded string (her şey `locales/`'ten gelir)
- Kod içinde hardcoded renk/hex (her şey `theme/`'ten gelir)
- Tekrar eden fonksiyon/dosya (DRY prensibi)
- Kullanılmayan import, değişken veya fonksiyon

---

## 4. Dosya Boyutu Sınırları

### Kritik olmayan dosyalar: **≤ 300 satır**
- HTML şablonları
- CSS dosyaları
- JavaScript modülleri
- Yardımcı fonksiyon dosyaları
- Config/yaml dosyaları

### Çok kritik ve bölünemez dosyalar: **≤ 800 satır**
- Ana program dosyaları
- İş mantığı çekirdekleri
- Karmaşık state management

### Bölünme kuralı:
- Herhangi bir dosya belirtilen limiti aşarsa **mutlaka modüler olarak bölünür**
- Bölünen her parça **maksimum 300 satır** olur
- Bölme mantıklı olmalı: SRP (Single Responsibility Principle) izlenir
- Bölünmüş dosyalar arası bağımlılık minimum olur

### Ölçüm yöntemi:
- `wc -l <file>` veya editör satır sayacı
- CI'de pre-commit hook ile kontrol: `>300` uyarı, `>800` engel

---

## 5. Dağıtım Standartı: Tek Kaynak, Tek Komut

### Temel prensip:
Kullanıcıya **sıfır bağımlılık, sıfır kurulum sihirbazı**. Discord modeli: indir → çift tıkla → çalışır.

### Tek kaynak: GitHub Releases
Her platform binary'si otomatik olarak GitHub Releases'e yüklenir. Bu dağıtımın tek ve nihai kaynağıdır.

### Dağıtım kanalı (tek komut):

**Unix (Linux/macOS):**
```bash
curl -fsSL https://get.PROJECT_NAME.dev/install.sh | sh
```

**Windows:**
```powershell
irm https://get.PROJECT_NAME.dev/install.ps1 | iex
```

> Not: `PROJECT_NAME` proje adıyla değiştirilir. Örn. `get.torhun.dev`, `get.kilitdar.dev`

### Kurulum scriptinin yapması gereken:
1. `uname` / `$env:OS` ile platformu algıla
2. `uname -m` / `$env:PROCESSOR_ARCHITECTURE` ile mimariyi algıla
3. GitHub Releases'den doğru binary'yi indir
4. Standart dizine kur (`~/.local/bin`, `%LOCALAPPDATA%\Programs`)
5. PATH'e ekle (gerekiyorsa)
6. Bitsin — kurulum sihirbazı yok, bağımlılık yok

### Her projede olması gereken dosyalar:
```
scripts/
└── install/
    ├── install.sh      # curl | sh (Unix)
    └── install.ps1     # irm | iex (Windows)
```

### GitHub Actions:
```yaml
# Her tag push'ta:
# 1. 3 platform binary'si derlenir (Windows, macOS, Linux)
# 2. GitHub Release'e yüklenir
# 3. Install script'leri çalışır (otomatik)
```

### Tek komutla güncelleme:
```bash
# Tekrar çalıştır — yeni versiyonu otomatik indirir
curl -fsSL https://get.PROJECT_NAME.dev/install.sh | sh
```

---

## 6. Proje Oluşturma Şablonu

Yeni bir proje başlatırken:

```
PROJECT_NAME/
├── src/                 # Kaynak kod (İngilizce dizinler, ≤300 satır/dosya)
├── locales/             # Dil dosyaları
│   ├── tr.json          # Varsayılan: Türkçe
│   └── en.json          # İkincil: İngilizce
├── themes/              # Merkezi tema sistemi (varsa)
├── assets/              # Statik varlıklar
├── scripts/
│   └── install/         # Kurulum scriptleri
├── .github/workflows/   # CI/CD
├── .gitignore           # Temizlik
├── LICENSE
├── README.md            # Varsayılan: Türkçe
└── README_EN.md         # İkincil: İngilizce
```

> Not: Proje türüne göre `src/` yerine `lib/`, `core/`, `engine/`, `ui/` kullanılabilir. Bu dizinler İngilizce olur.

### Her commit öncesi kontrol listesi:

- [ ] Tüm dosyalar limitleri içinde mi? (`wc -l` → 300/800)
- [ ] Hardcoded string var mı? (`locales/`'e taşınmış mı?)
- [ ] Hardcoded renk var mı? (`theme/`'e taşınmış mı?)
- [ ] Kullanılmayan dosya var mı? (`.gitignore`'da mı?)
- [ ] Dizin adları İngilizce ve kendini anlatıyor mu?
- [ ] `go vet` / `cargo clippy` / `flutter analyze` temiz mi?

### UI tasarım kuralları (bağlayıcı):

- **UI tasarım kuralları (bağlayıcı):** her UI/parça/menü/modal/boş durum işinden ÖNCE şu skill okunur: `skill://torhun-ui-design-rules` (`skill://` çalışmıyorsa aynı dosya tam yolla açılır: `C:/Users/Burak/.omp/agent/managed-skills/torhun-ui-design-rules/SKILL.md`); teslim raporunda o skill'in **teslim öncesi kontrol listesi** madde madde doldurulur (evet/hayır + kanıt satırı). Liste boş ya da 'hayır' içeriyorsa iş bitmiş sayılmaz. Görsel kabul kullanıcıya aittir; ajan görsel otomasyonu yalnız dar/tek senaryoda koşar, sentetik tıklama düşerse devreder.

---

## 7. Özet

| Kural | Detay |
|-------|-------|
| Dizin dili | İngilizce (kod düzeyi) |
| Arayüz dili | Türkçe (varsayılan) + İngilizce (ikincil) |
| Dizin yapısı | Atomik, temiz, kendini anlatan isimler |
| Tek kaynak | Metin→locales, Stil→theme, Asset→assets |
| Kritik olmayan dosya | ≤ 300 satır |
| Kritik dosya | ≤ 800 satır |
| Bölünme | Her parça ≤ 300 satır, SRP |
| Dağıtım | GitHub Releases tek kaynak |
| Kurulum | Tek komut: `curl \| sh` veya `irm \| iex` |
| Bağımlılık | Sıfır — kullanıcının sisteminde hiçbir şey olmamalı |
| Güncelleme | GitHub Releases + install script tekrar çalıştırılır |

---

*Bu anayasa tüm projelerimiz için geçerlidir. Esnetilemez, ertelenemez, taviz verilemez.*

— Torhun, 2026
---

## 8. İletişim Dili — SADE TÜRKÇE (bağlayıcı kural)

Kullanıcı ile konuşurken her zaman sade Türkçe kullanılır. Bu bölümün kendisi de bu dille yazılmıştır.

### Kural:
- Kullanıcıya giden her yazı sade olur: kısa cümleler, günlük kelimeler.
- Teknik bir işi anlatmak gerekirse önce ne işe yaradığı söylenir. Zorunlu olmadıkça ayrıntı verilmez. Çok gerekirse parantez içinde tek cümle ile açıklanır (örnek: "arama dizini (uygulamanın arama için tuttuğu gizli liste)").
- Sayılar düz cümle ile verilir ("1984 kontrolün tamamı geçti" gibi). Ham program çıktısı yapıştırılmaz.
- Bu kural yalnız kullanıcıya yazılan yazılar içindir. İşçilere verilen iş yazıları teknik olur, bu kural onları kapsamaz.

### Yasak:
- Dosya adları, program parçaları, komutlar, kısaltmalar kullanıcıya yazılmaz.
- Yazılımcı kelimeleri kullanıcıya yazılmaz.

### Örnek:
- Kötü: "süit 1984/1984, analyze 0 error"
- İyi: "1984 kontrolün tamamı geçti, hata yok"

### Bozulursa ne olur:
- Kural bozulursa sonraki yazıda aynı bilgi sade dille yeniden anlatılır.

## 9. Karar Sınıfları — ne sorulur, ne sorulmaz (bağlayıcı kural)

Kullanıcıya her karar sorulmaz. Kararlar üç sınıfa ayrılır ve her sınıfın kendi kuralı vardır.

### 1) Koruma ve kalite sınıfı → SORULMAZ
Veri kaybı, eski kayıtların bozulması, renk/ton/ayarın hatırlanması, eşiklerin ve ölçülerin korunması gibi konularda soru sorulmaz. Doğrudan en koruyucu seçenek uygulanır ve gerekçesi yazılır.
- Kullanıcının kendi cümlesi: "bu tür sorular için cevabım her zaman aynı".
- Emin olunmayan yerde en az kaybettiren yol seçilir; eski dosyalar bayt bayt aynı kalır.

### 2) Görsel ve tat sınıfı → SORU DEĞİL, KARE
Yerleşim, hangi aday tasarım, düğmenin yeri gibi zevke bağlı konular soru olarak sorulmaz. İş bitince **tek bir bakış** için kare (resim) sunulur; kullanıcı "tamam" der ya da neyi değiştireceğini söyler.
- Kare sunulmadan "hangisini istersiniz?" diye sorulmaz.
- Cevap gelmezse önerilen aday uygulanır ve seçim gerekçesi yazılır.

### 3) Teknik sınıf → HİÇ SORULMAZ
Dosya düzeni, kütüphane seçimi, algoritma, veri biçimi gibi konular kullanıcıya sorulmaz. Mimar karar verir, uygular ve yazılı olarak kaydeder.

### Özet
| Sınıf | Ne yapılır |
|-------|-----------|
| Koruma/kalite | Sorulmaz, en koruyucu seçenek uygulanır |
| Görsel/tat | Soru değil, kare sunulur |
| Teknik | Sorulmaz, mimar karar verir |

---

## Kullanıcıya Yazma Kuralı (bağlayıcı)

Kullanıcıya yazılan her metin, **bu işten hiç anlamayan birine** hizmet eder gibi yazılır.

1. Kısa cümleler, gündelik kelimeler kullan. Teknik terim yazma; kaçınılmazsa **parantez içinde gündelik bir örnekle** açıkla.
2. **Soru sorarken şu kalıbı kullan:**
   (a) durumu **tek cümleyle** anlat;
   (b) **gündelik hayattan bir örnek** ver (bu uygulamayı hiç kullanmamış biri anlasın);
   (c) **her seçenek seçilirse ne olur** — yararı ve zararı — sade dille yaz;
   (d) **önerini ve nedenini** sade dille yaz;
   (e) **en çok 4-5 soru** sor.
3. **Göndermeden önce kendine sor:** «Hiç bilmeyen biri bu cümleyi anlar mı? Açıklamadığım bir terim var mı? Bir örnek var mı?»
4. **Soru seti göndermeden önce** başka bir işçiye **sadeleştirme kontrolü** yaptır: anlaşılmayan terimlerin listesi + örnek gerektiren cümleler + öneri; sonra düzelt ve öyle gönder.
5. **Durum raporları da sade olur:** ne yapıldı · ne değişti · sırada ne var. Dosya adı, komut, kısaltma **yok**.
6. Bu kural **her mesajda** geçerlidir; «bir gün uyup sonra bırakmak» yasaktır.

---

## 10. UI MODÜLERLİĞİ — EN YÜKSEK BAĞLAYICI MADDE

Bu madde, diğer maddelerle çeliştiğinde önce uygulanır. Ayrıntılı kural zinciri `docs/SEKBAN_ANAYASASI.md`; olay şeması `docs/SEKBAN_OLAY_KATALOGU.md`; dönüşüm gerekçesi `docs/SEKBAN_DONUSUM_BILGI.md`.

### 10.1 Temel tanım
Bir modül; tek iş yapan, public contract dışında içini göstermeyen, kendi testi ve fallback'i olan, registry'den çıkarıldığında uygulamayı düşürmeyen parçadır. Bu dört koşuldan biri yoksa modül değildir.

### 10.2 Sıfırdan değişim
Yanlış domain sarmalanmaz, üstüne katman bindirilmez, compatibility adapter yazılmaz. Eski modül silinir; yeni modül yeni sözleşmeyle yazılır.

### 10.3 Migration yasak
Eski store anahtarları yeni runtime'da okunmaz. Eski veri `archive/` altında donar. İsteğe bağlı dışa aktarma ayrı kurtarma aracıdır; uygulama bağımlılığı olamaz.

### 10.4 Tek public contract ve tek yön
Her modül tek giriş noktası açar. Bağımlılık yönü `UI → application contract → domain store`; store UI import etmez. Derin `../../` importu ve döngü yasaktır.

### 10.5 Sökme garantisi
Registry'den bir modül çıkarıldığında uygulama açılmalı; özellik kapalı fallback göstermeli; diğer paneller çalışmalı. Sessiz `catch {}` ile modül atlamak yasaktır; en az `console.warn`, health kaydı ve görünür hata gerekir.

### 10.6 Dosya sınırı
Modül ≤300 satır, kritik çekirdek ≤800. `helpers/`, `utils/`, `misc/`, `common/`, `shared/` yasak. Kullanılmayan export/import/CSS/locale yok.

### 10.7 Veri sahipliği
Proje → Oturum → Sekban. Her bot oturuma ait örnek; oturumlar arası canlı bot, hafıza, izin veya olay paylaşımı yok. Şablon yalnız kopyalama planıdır. `approvalKey = sessionId + botId + tool`.

### 10.8 Tartışma
Tartışma/panel bir oturum türüdür; grup ekibini kullanır. Serbest çoklu sohbet değil; faz, tur, kanıt, karar kuralı ve azınlık görüşü olan orkestre müzakeredir. Aynı model + farklı prompt "farklı bot" sayılmaz; model çeşitliliği ölçülür.

### 10.9 Olay defteri
Oturum olay defteri tek gerçek kaynaktır. Presence, tool kartı, sağ panel timeline, bot hayatı ve nihai kanıt aynı defterden türetilir. Her görsel blok `eventId/evidenceRef` taşır; olaysız süs blok yasaktır.

### 10.10 Geçici / kalıcı
Sohbette canlı kart geçicidir; iş bitince kaybolur veya tek çipe katlanır. Sağ panel timeline kalıcıdır. Konu dışı animasyon, rastgele grafik, emoji süsü ve uydurma metrik yoktur.

### 10.11 Kalite kapıları
`arch:guard` → `npm test` → `npm run build` → remove-one → canlı smoke. Biri kırmızıysa sonraki kapıya geçilmez. Her rapor disk + audit + UI/console kanıtı taşır; "bitti" beyanı tek başına geçersizdir.

### 10.12 Model ve kota
Denetim botu `hy4-flash-free` (OpenCode Go ücretsiz/limitsiz). Ekip modelleri 5 saatte ≥30.000 istek hakkı olanlar; `Qwen3.8 Flash` ve düşük kotalı modeller yasak. En fazla bir kritik bot `GLM-5.3-Flash` kullanabilir; gerekçe kaydedilir.

### 10.13 İhlal prosedürü
Denetim botu ihlali dosya:satır + kanıtla `FAIL` raporlar. İş durur; yama/istisna yapılmaz. Modül sıfırdan yeniden yazılır veya sökülür. Aynı ihlal ikinci kez görülürse modül sahibi bot değiştirilir ve olay defterine yazılır.

### 10.14 Yürürlük
Bu madde 2026-11-26 itibarıyla yürürlüktedir. Yeni bot/oturum/olay/yanıt çalışmaları bu maddeye göre yapılır; eski yaklaşımla yeni özellik eklenmez.

### 10.15 Yürürlük mekanizması
`scripts/guard/architecture.cjs` + `tests/architecture/guard.test.cjs` + `npm run arch:guard` + CI zorunludur. Hermes profili `mimari-denetci` (`hy4-flash-free`) her 30 dakikada `D:/torhun-atolye/sekban-arsiv/eski-donem/docs/DENETIM_RAPORU.md` yazar. `4508ea16ca03` numaralı kalıcı cron bunu yürütür. Guard veya denetim `FAIL` verirse iş durur; yama yok.
