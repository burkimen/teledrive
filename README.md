# TeleDrive

**Telegram hesabınızı bilgisayarınızda gerçek bir diske dönüştürür.**

TeleDrive, Telegram'ın bulut depolamasını Windows Gezgini'nde bir sürücü harfi
olarak bağlar. Sürücüye attığınız her dosya Telegram hesabınıza yüklenir,
oradan geri okunur. Ek depolama satın almanız gerekmez.

English documentation: [README_EN.md](README_EN.md)

---

## Ne yapar

- **Gerçek sürücü:** WinFsp ile `T:` gibi bir harf Explorer'da normal disk olur.
- **Gerçek Telegram:** MTProto üzerinden doğrudan Telegram'a bağlanır; aracı sunucu yoktur.
- **İki giriş yolu:** QR kod ya da telefon + kod. İki adımlı doğrulama desteklenir.
- **Akıllı senkronizasyon:** Yerel klasör yoklanır, değişiklik algılanınca tek tur çalışır.
- **Parçalı yükleme:** 2 GB üzeri dosyalar otomatik parçalanır, indirirken birleştirilir.
- **Türkçe ve İngilizce arayüz:** Dil dosyası ekleyerek yeni dil eklenebilir.

## Sürücü

`T:` gibi bir harf, yerel klasörü Windows sürücüsü olarak gösterir (`subst`).
Dosya işlemleri işletim sisteminin kendi dosya sistemi üzerinden yürür; bu yüzden
listeleme anlıktır ve motor çökse bile sürücü çalışmaya devam eder.

Telegram senkronizasyonu arka planda sürer: klasöre koyduğunuz dosya yüklenir,
başka cihazdan yüklenen dosya indirilir.

WinFsp gerekmez. Daha önce kurduysanız kaldırabilirsiniz.

## Kurulum

Şu an dağıtım GitHub Releases üzerinden yapılır:

1. Releases sayfasından `TeleDrive.exe` dosyasını indirin.
2. Çift tıklayın. Kurulum sihirbazı yoktur, bağımlılık yoktur.
3. Sanal sürücü için WinFsp gerekir; uygulama eksikse sürücü sayfasından kurulumu başlatır.

## Kullanım

1. Uygulamayı açın.
2. **QR Kod** sekmesinde telefonunuzdan QR'ı okutun: Telegram → Ayarlar → Cihazlar → QR Kod Bağla.
3. Onayladıktan sonra uygulamada **Telefondan okuttum, bağlan** düğmesine basın.
4. İki adımlı doğrulama açıksa şifrenizi girin.
5. **Ayarlar → Sürücü** bölümünden sürücü harfini seçip **Sürücüyü bağla** deyin.

Yerel klasör: `%USERPROFILE%\TeleDriveVirtual`. Buraya attığınız dosyalar otomatik yüklenir.

## Kurulum

[Son sürüm](https://github.com/burkimen/teledrive/releases/latest) sayfasından
`TeleDrive_x.y.z_x64-setup.exe` dosyasını indirip çalıştırın. Kurulum WinFsp'yi
kendisi getirmez; uygulama ilk açılışta eksikse kurmanız için yol gösterir.

Taşınabilir kullanım için tek dosya yeterli: `TeleDrive.exe`.

## Aktarım görünürlüğü

Büyük dosyalarda kalan süre ve anlık hız Genel Bakış'ta görünür. Telegram hız
sınırı koyarsa (`FLOOD_WAIT`) transfer düşmez; istenen süre beklenip yeniden
denenir.

Tamamlanamayan dosyalar sessizce kaybolmaz: **hata defteri** hangi dosyanın
neden aktarılamadığını gösterir, uygulama kapansa da korunur. Dosyalar diskte
kaldığı için sonraki senkronda yeniden denenir.

## Gateway motoru

Arayüz yalnızca bir kabuktur. Telegram oturumu ve sanal sürücü arka planda
çalışan **gateway** sürecinde yaşar. Pencereyi kapatmak motoru durdurmaz:
sürücü bağlı kalır, senkronizasyon sürer. Pencereyi tepsi simgesinden geri
açabilirsiniz.

Motoru terminalden kontrol edin:

```bash
Teledrive.exe gateway status                 # çalışıyor mu
Teledrive.exe gateway stop --allowed-yes     # sürücüyü kaldır, oturumu kapat, durdur
```

`--allowed-yes` olmadan kapatma reddedilir: takılı bir sürücüyü sessizce
bırakmak veri kaybı riski taşır. Kapatma sırası her zaman aynıdır: önce sürücü
kaldırılır, sonra oturum kapatılır.

Motor kapalıyken arayüz bunu üstte kırmızı bir şeritle bildirir ve tek
düğmeyle yeniden başlatır.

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
├── components/     Arayüz parçaları (ikon, modal, sekme)
├── views/          Sayfalar ve ayar panelleri
├── state/          Motor ve kimlik doğrulama durumu
├── i18n/           Merkezi dil sistemi + locales/
├── theme/          Merkezi tema sistemi + paletler
├── styles/         Yapısal CSS (renkler temadan gelir)
└── format/         Biçimlendirme yardımcıları

src-tauri/src/
├── engine/         Telegram motoru (auth, sync, cache, manifest)
├── virtual_tree.rs Sanal klasör ağacı
└── winfsp_fs.rs    WinFsp dosya sistemi
```

### Yeni dil eklemek

`src/i18n/locales/` klasörüne `{kod}.json` dosyası koyun. İlk anahtar `_label`
olmalı (dil menüsünde görünen ad). Başka hiçbir dosya değişmez.

### Yeni tema eklemek

`src/theme/palettes.js` dosyasına yeni bir palet nesnesi ekleyin. Bileşenler
hiçbir rengi doğrudan yazmaz; hepsi CSS değişkenlerinden gelir.

## Lisans

MIT — [LICENSE](LICENSE)
