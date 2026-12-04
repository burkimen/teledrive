# TeleDrive

**Telegram hesabınızı bilgisayarınızda gerçek bir diske dönüştürür.**

TeleDrive, Telegram'ın bulut depolamasını Windows Gezgini'nde bir sürücü harfi
olarak bağlar. Sürücüye attığınız her dosya Telegram hesabınıza yüklenir, oradan
geri okunur. Ek depolama satın almanız gerekmez.

English documentation: [README_EN.md](README_EN.md)

---

## Ne yapar

- **Gerçek sürücü:** WinFsp üzerine yazılmış kendi motorumuz `T:` gibi bir harfi
  Explorer'da normal disk yapar ve 1 PB kapasite gösterir.
- **Gerçek Telegram:** MTProto üzerinden doğrudan Telegram'a bağlanır; aracı
  sunucu, bulut aracısı, hesap paylaşımı yoktur.
- **Talep üzerine indirme:** Dosya yerelde yoksa listede yine görünür; açtığınız
  anda Telegram'dan iner. Yerel klasör bir önbellektir, arşivin kendisi değil.
- **Klasör desteği:** Alt klasörler oluşturulur, yol Telegram'da korunur.
- **Önbellek sınırı:** Varsayılan 10 GB. Sınır aşılınca en eski dosyalar yerelden
  silinir, Telegram'daki kopyaları kalır.
- **Kendini güncelleme:** Yeni sürüm arka planda indirilir, SHA-256 ile doğrulanır
  ve tek düğmeyle kurulur. Güncelleme oturumunuzu kapatmaz.
- **Türkçe ve İngilizce arayüz:** Dil dosyası ekleyerek yeni dil eklenebilir.

## Sürücü

Sürücü, WinFsp çekirdek sürücüsünü kullanan **kendi** dosya sistemi motorumuzla
bağlanır (`src-tauri/src/native/`). Windows bu birimi normal disk olarak görür:
kopyalama, kesme, silme, yeniden adlandırma, klasör oluşturma, sürükle-bırak
çalışır.

Dosya açıldığında yerelde yoksa Telegram'dan indirilir; yazma işlemleri önce
yerel önbelleğe düşer, senkron onu Telegram'a taşır. Motor çökse bile bağlı
sürücü çalışmaya devam eder.

WinFsp kurulu olmalıdır. Eksikse uygulama **Ayarlar → Sürücü** sayfasında
kurulumu başlatır.

## Kurulum

[Son sürüm](https://github.com/burkimen/teledrive/releases/latest) sayfasından
`TeleDrive_x.y.z_x64-setup.exe` dosyasını indirip çalıştırın.

- Kurulum **kullanıcı dizinine** yapılır (`%LOCALAPPDATA%\TeleDrive`); yönetici
  izni istemez. Bu sayede güncellemeler sessizce kurulabilir.
- Taşınabilir kullanım için tek dosya yeterli: `TeleDrive.exe`.
- WinFsp paketle birlikte gelmez; uygulama eksikse yol gösterir.

## İlk giriş

1. Uygulamayı açın. QR kod **kendiliğinden** gelir; düğmeye basmanız gerekmez.
2. Telefonunuzdan okutun: Telegram → Ayarlar → Cihazlar → QR Kod Bağla.
3. Telefonda onaylayın. Uygulama onayı iki saniyede bir yoklar ve girişi kendi
   tamamlar.
4. İki adımlı doğrulama açıksa parola ekranı gelir. Buraya Telegram hesap
   şifrenizi değil, **İki Adımlı Doğrulama** şifrenizi girin; gizli soru
   hatırlatıcınız ekranda görünür.

QR kullanmak istemezseniz **Telefon + Kod** sekmesi aynı işi yapar.

> Telegram'ın QR kodu 30 saniye yaşar. Uygulama kodu süresi dolmadan değiştirmez
> ve eski kodları bir süre hatırlar; böylece tam onaylarken kodun ölmesi engellenir.

## Cihaz adı ve uygulama kimliği

Telegram'ın cihaz listesinde iki alan görünür: **uygulama adı** (api_id'den gelir)
ve **cihaz adı**. TeleDrive cihaz adı olarak `TeleDrive` gönderir.

Uygulama adının da `TeleDrive` olması için kendi `api_id`/`api_hash` çiftiniz
gerekir. Bu değerler **kaynak koda gömülmez**; yalnızca sizin makinenizde durur:

```
%APPDATA%\TeleDrive\api.json
{
  "api_id": 12345678,
  "api_hash": "0123456789abcdef0123456789abcdef"
}
```

Dosya yoksa veya bozuksa yerleşik varsayılana düşülür ve uygulama açılmaz
kalmaz. Hangi kimliğin kullanıldığı günlüğe yazılır:

```
Telegram kimliği: api.json (özel)
Telegram kimliği: varsayılan 2040
```

Kendi kimliğinizi [my.telegram.org](https://my.telegram.org) → *API development
tools* üzerinden oluşturabilirsiniz. Kimlik değişince mevcut oturum geçersiz
olur; bir kez yeniden giriş gerekir.

## Güncellemeler

Uygulama açılışta ve her 30 dakikada bir GitHub'ı kontrol eder. Yeni sürüm varsa
kurulum paketini **arka planda** indirir ve SHA-256 ile doğrular; indirme
sırasında hiçbir iş kesilmez.

Sağ altta küçük bir rozet çıkar: `v3.9.0 hazır · Kur`. Rozet iş akışını kapatmaz.
**Kur** dediğinizde sıra sabittir:

```
sürücü sökülür → motor durur → ana süreç çıkar
→ sessiz kurulum → yeni sürüm açılır
```

Kurulum başarısız olursa eski sürüm yeniden başlatılır; yarım kalmış durum
oluşmaz. **Güncelleme oturumunuzu kapatmaz** — yeniden giriş gerekmez.

Terminalden:

```bash
Teledrive.exe update status      # mevcut durum
Teledrive.exe update check       # kontrol et ve indir
Teledrive.exe update apply       # indirileni kur
```

## Veri ve önbellek

Yerel klasör: `%USERPROFILE%\TeleDriveVirtual`. Buraya attığınız dosyalar
otomatik yüklenir.

Bu klasörü silmek veri kaybı değildir: liste Telegram'daki indeksten gelir,
dosyalar açıldıkça geri iner. Ölçüm: 237 MB'lık arşiv tamamen silindiğinde
sürücü **3,5 saniyede** açılıyor, tam önbellek yaklaşık 2 dakikada doluyor.

Önbellek sınırı **Ayarlar → Genel** bölümünden değiştirilir. Sınır aşılınca en
eski dosyalar yerelden silinir; Telegram'daki kopyaları durur.

## Aktarım görünürlüğü

Büyük dosyalarda kalan süre ve anlık hız Genel Bakış'ta görünür. Telegram hız
sınırı koyarsa (`FLOOD_WAIT`) transfer düşmez; istenen süre beklenip yeniden
denenir.

Tamamlanamayan dosyalar sessizce kaybolmaz: **hata defteri** hangi dosyanın neden
aktarılamadığını gösterir, uygulama kapansa da korunur.

## Gateway motoru

Arayüz yalnızca bir kabuktur. Telegram oturumu ve sanal sürücü arka planda çalışan
**gateway** sürecinde yaşar. Pencereyi kapatmak motoru durdurmaz: sürücü bağlı
kalır, senkronizasyon sürer. Pencereyi tepsi simgesinden geri açabilirsiniz.

```bash
Teledrive.exe gateway status                 # çalışıyor mu
Teledrive.exe gateway stop --allowed-yes     # sürücüyü kaldır, oturumu kapat, durdur
```

`--allowed-yes` olmadan kapatma reddedilir: takılı bir sürücüyü sessizce bırakmak
veri kaybı riski taşır. Kapatma sırası her zaman aynıdır: önce sürücü kaldırılır,
sonra oturum kapatılır.

Motor ölürse arayüz 10 saniye içinde kendini toparlar; bayat kayıt temizlenir ve
tek süreç kalır.

## Tanılama

```bash
Teledrive.exe qr-diag          # QR girişinin nerede takıldığını söyler
Teledrive.exe update status
```

`qr-diag` üç satır basar: token üretimi, onaysız ithal ve bozuk token denemesi.
Böylece sorunun uygulama kimliğinde mi, kodda mı olduğu ayrılır.

Günlükler: `%APPDATA%\TeleDrive\logs\`.

## Geliştirme

```bash
npm install
npm run build          # arayüz
cd src-tauri
cargo test             # motor testleri
cargo build --release  # uygulama
```

### Proje yapısı

```
src/
├── components/     Arayüz parçaları (ikon, modal, sekme, güncelleme rozeti)
├── views/          Sayfalar ve ayar panelleri
├── state/          Motor, kimlik doğrulama ve güncelleme durumu
├── i18n/           Merkezi dil sistemi + locales/
├── theme/          Merkezi tema sistemi + paletler
├── styles/         Yapısal CSS (renkler temadan gelir)
└── format/         Biçimlendirme yardımcıları

src-tauri/src/
├── engine/         Telegram motoru (auth, sync, cache, manifest, kimlik)
├── native/         WinFsp dosya sistemi motoru (11 dosya, her biri tek iş)
├── gateway/        Arka plan motorunun HTTP arayüzü
├── update/         Sürüm kontrolü, indirme, güvenli takas
└── virtual_tree.rs Sanal klasör ağacı
```

Hiçbir dosya 300 satırı geçmez; her modül tek sorumluluk taşır. Kullanıcıya ait
hiçbir sır kaynak koda yazılmaz.

### Yeni dil eklemek

`src/i18n/locales/` klasörüne `{kod}.json` dosyası koyun. İlk anahtar `_label`
olmalı (dil menüsünde görünen ad). Başka hiçbir dosya değişmez.

### Yeni tema eklemek

`src/theme/palettes.js` dosyasına yeni bir palet nesnesi ekleyin. Bileşenler
hiçbir rengi doğrudan yazmaz; hepsi CSS değişkenlerinden gelir.

## Lisans

MIT — [LICENSE](LICENSE)
