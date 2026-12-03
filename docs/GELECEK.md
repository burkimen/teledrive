# TeleDrive - siradaki gelistirmeler

Kron (15 dk) bu listedeki maddeleri sirayla ele alir. Her madde gercek testle dogrulanmali.

## Yuksek oncelik
1. Telegram'da sanal klasor agaci: her klasor ozel kanal, dosya->mesaj eslemesi.
2. Indeks mesaji (__teledrive_index__) Telegram'da saklansin; baska bilgisayarda ayni agac gorunsun.
3. Range/streaming okuma: video oynatirken tum dosya inmesin, istenen byte araligi Telegram'dan alinsin.
4. WinFsp static mut HOST yapisini Mutex/OnceLock ile thread-safe hale getir.

## Orta oncelik
5. Transfer kuyrugu ve gercek ilerleme yuzdesi.
6. Coklu hesap profilleri.
7. Ayarlara yedekleme/geri yukleme (session.db disa/ice aktar).
8. Gunluk seviye filtresi ve arama.

## Tamamlanan
- QR otomatik uretme + yenileme
- Kalici SQLite oturum, uzaktan koparma algilama
- 2FA sifre dogrulama
- Gercek WinFsp surucusu, 5 tur mount/unmount testi
- WinFsp algilama (registry + InstallDir + DLL + servis)
- 10 GB LRU onbellek + otomatik temizleme
- Kalici ayarlar (settings.json)
- Ayarlar sayfasi, acik/koyu tema
- Sistem tepsisi ikonu + menu
- Panic hook -> crash.log
- Otomatik senkronizasyon
- Dosya arama ve silme
- Windows ile baslatma
- Illustrator ile vektor logo + ICO/PNG
- delete_file v2 manifest bozulmasi duzeltildi (dogrulama testi)
- Cift auto-sync zamanlayicisi tekire indirildi; QR yenileme 15 sn onden, cakisma kilidi
- drive_status sürücü kontrolu ayri Windows surecinden Test-Path ile
- WinFsp static mut HOST -> Mutex (thread-safe)
- QR: açılış/ağ-hatası sonrası yeniden-deneme etkisi, süresi dolmuş token için anında yenileme, yedek "Yeni QR kodu üret" butonu
- status yanıtı auth_check/qr_active alanlarıyla tek noktadan üretiliyor (birim testi: 7 test geçti)
- set_autostart registry yazdıktan sonra gerçek okuma doğrulaması; logout oturum dosyası silinmesini doğruluyor
- delete_file ağ hatasını "giriş yok" sanıp yerel dosyayı silmiyor
- probe_reg_keys: registry yol biçimlerini gerçekten sorgulayan tanılama aracı (çift/tek backslash bu Windows'ta ikisi de çalışıyor; sahte varsayım yok)
- Uzak dosya adları temizleniyor (..\..\ kaçışı / yasaklı karakterler); indirme ve silme yolları güvenli; birim testi eklendi
- Sistem günlüğünde metin arama (kayıt filtreleme, eşleşen satır sayacı)
- İndirme/senkronizasyonda mesaj id doğrulaması: silinen mesajın yerine gelen komşu mesaj yanlış adla kaydedilmiyor (birim testi)
- settings.json diskten okunurken de clamp ediliyor: bozuk cache_limit_gb=0 tüm önbelleği silerek veri kaybına yol açıyordu (birim testi)
- Sürücü harfi tek ASCII harfe normalize ediliyor (komut enjeksiyonu); unmount ayrı süreçten Test-Path ile doğrulanıyor, sahte 'kaldırıldı' yok (birim testi)
- Sanal sürücü adları kök dizinle sınırlı: .. / mutlak yol reddediliyor; drive_status sorgu hatasında sahte "bağlı sürücü yok" döndürmüyor (birim testleri)
- Manifest bozulursa yedekten geri yükleniyor; bozuk sürüm yedeği ezmiyor (tekrar yükleme/veri kaybı önlenir, birim testleri)
- Otomatik senkronizasyon hataları durum yanıtında (last_sync_error) ve arayüzde gerçek nedeniyle gösteriliyor; başarılı turda temizleniyor (birim testi + build + EXE doğrulaması)
- İndirmeler gizli .tdpart dosyasına yapılıp tamamlanınca atomik rename ile hedefe taşınıyor; yarım dosya sonraki sync'te tam sanılmıyor (4 birim testi: 20/20)
- Kısmi indirme/manifest hataları last_sync_error'da gerçek nedeniyle görünüyor; sync_all başarılı dönüşte hatayı sessizce silmiyor
- Windows aygıt adları (CON/NUL/COM1/LPT9) uzak dosya adlarında kaçırılıyor (birim testi)
- 2 GB üzeri parçalı yüklemeler senkronizasyonda eksiksizse tek dosyada birleştiriliyor; eksik parçada veri yazılmıyor (3 birim testi)
- Ayar yedeği oluşturma/geri yükleme: sıkı biçim doğrulaması + clamp, bozuk yedek mevcut ayarları bozmaz (yalnızca ayarlar; session.db kopyalanmaz — #7 kısmi)
- finalize_download: eski dosyayı silip yeni dosyayı taşımak yerine yedekle + geri yükle; rename başarısızsa kullanıcı verisi korunur (2 birim testi)
- Birleştirilmiş parçalı dosya zaten yerindeyse manifeste kaydedilir; sonraki sync aynı dosyayı tekrar yüklemez (birim testi)
- Ayarlar ve ayar yedeği artık geçici dosyaya yazılıp atomik taşınır; yazım hatası "kaydedildi" denmeden önce bildirilir (birim testi: 30/30)
- sync_all yanıtı kısmi hataları `error` alanıyla taşır; arayüz indirme/manifest hatalarını sayıların yanında gerçek nedeniyle gösterir, sahte "başarılı" bildirimi kalktı (birim testi + build + EXE doğrulaması)
