# Değişiklik günlüğü (Changelog)

## Sürüm Politikası (Versioning Policy)
Neptune Music sürüm numaralandırması aşağıdaki standart kurallara göre ilerler:
- **Mevcut Taban Sürüm:** `R11.4` (`11.4.0`) — numaralandırma `v27.0` yerine 5.0.0'dan devam eder; aşağıdaki `v27.0` başlığı önceki numaralandırmadır.
- **Büyük Güncelleme (Major Update):** `+v1` (Örn: `v24` -> `v25`) — Temel mimari değişiklikler, köklü API yenilikleri veya büyük sistem entegrasyonları.
- **Küçük Güncelleme (Minor Update):** `+v0.1` (Örn: `v24.1` -> `v24.2`) — Yeni özellikler, arayüz geliştirmeleri, performans iyileştirmeleri ve hata düzeltmeleri.
- **Kayıt Standardı:** Her sürüm başlığı altında **Eklenenler** ve **Değiştirilenler / Düzeltilenler** alt başlıklarıyla tüm değişiklikler detaylı olarak listelenir.

---

## R11.4 (11.4.0) — 2026-12-30

### Düzeltilenler
- **Bas Yükseltmede Bozulma:** Ekolayzer ya da Bass Boost açıkken güçlü baslar ses kartında kırpılıp patlıyordu. Çıkışa bir sınırlayıcı eklendi: taşacak tepelerde ses yumuşakça kısılır, eşik altındaki ses değişmez.

---

## R11.3 (11.3.0) — 2026-12-29

### Düzeltilenler
- **"[SSL: INVALID_SESSION_ID]" İndirme Hatası:** Bazı bağlantılarda (DPI aşma aracı, antivirüs HTTPS taraması, servis sağlayıcı) yt-dlp güvenli bağlantı kuramıyordu. Bu hatada indirme artık tarayıcı benzeri bağlantıyla yineleniyor. Durdurulan indirme yedek denemelerle yeniden başlamıyor.

---

## R11.2 (11.2.0) — 2026-12-23

### Düzeltilenler
- **"Requested format is not available" Hatası:** YouTube bazı istemcilere ses dosyası vermeyi bıraktığı için şarkı indirme, anında çalma ve arka plan videosu başarısız olabiliyordu. Artık istemciyi yt-dlp seçiyor; hata alınırsa yedek istemciler sırayla deneniyor.

---

## R11.1 (11.1.0) — 2026-12-22

### Değiştirilenler / Düzeltilenler
- **Açılış Yaklaşık Dört Kat Hızlandı:** Pencere, internetteki kapaklar ve arka plan videosu inene kadar bekletiliyordu; yavaş bağlantıda açılış saniyelerce uzuyordu. Artık ayarlar ve kitaplık ekrana gelince açılır (ölçüm: 2,1-2,9 saniyeden 0,6-0,8 saniyeye; 3000 şarkılık kitaplıkta yaklaşık 1 saniye). Açılış ekranı yalnızca arayüz 1,2 saniyede hazır olmazsa gösterilir.
- **Gereksiz Video İndirme:** Uygulama her açılışta, başka bir arka plan seçili olsa bile varsayılan arka plan videosunu da internetten yüklemeye başlıyordu. Artık yalnızca seçili arka plan yüklenir, bilgisayara inmişse doğrudan oradan açılır.
- **Şarkı Sözü Ekranı:** Söz ekranı her karede bütün kelimeleri yeniden yazıyordu. Artık yalnızca değişen kelime güncellenir, müzik duraklatılınca döngü durur (betik yükü saniyede 75 ms'den 13 ms'ye, duraklatılmışken 39 ms'den 2 ms'ye indi).
- **Ayarlar ve Disk:** Tek bir ayarı okumak yaklaşık 120 ayarlık listeyi baştan kuruyordu; liste artık yalnızca bir ayar değişince yenilenir. İçeriği değişmeyen veri dosyası yeniden yazılmaz, yedek dosyası ana dosyayı tekrar okumadan yazılır. Ana dosya eskisi gibi diske zorlanarak yazılır.
- **Boşa Çalışan Zamanlayıcılar:** Ayar kartlarını eklemek için sonsuza dek yoklama yapan zamanlayıcılar durduruldu, liste yenilenirken kartların defalarca taranması önlendi, süs animasyonlarının stil hesapları birleştirildi. Listelerdeki kapaklar ekrana gelince yüklenir.

---

## R11 (11.0.0) — 2026-12-20

### Eklenenler
- **Güvenli Otomatik Güncelleme:** Güncelleme bildirimi artık Ed25519 ile imzalı ve imza uygulamaya gömülü açık anahtarla doğrulanıyor; sunucu ele geçirilse bile imzasız ya da değiştirilmiş bildirim reddedilir. İndirme yalnızca güvenilen sunucudan, şifreli bağlantıyla, yönlendirmesiz yapılır; dosya boyutu ve SHA-256 imzalı bildirimle karşılaştırılır ve kurulumdan hemen önce yeniden doğrulanır. Ayarlardaki güncelleme adresi artık yok sayılıyor. Yayın için `scripts/update-publish.js`, sunucu için `scripts/update-server` eklendi.

### Değiştirilenler / Düzeltilenler
- **Açılışta Boş Pencere Görünmesin:** Ana pencere gizli oluşturuluyordu ama sayfa yüklenir yüklenmez gösteriliyordu; bilgisayar açılışı gibi yavaş anlarda arayüz çizilmeden boş bir pencere görünebiliyordu. Pencere artık arayüzün ilk karesi çizilince (`window:ready`, `dist/renderer/assets/window-ready.js`) gösterilir; sinyal gelmezse sayfa yüklendikten 4 saniye, sayfa hiç yüklenmezse 20 saniye sonra yine de açılır. Arayüz hazır olmadan gelen "göster" istekleri (tepsi, ikinci örnek, yerel API) hazır olana kadar bekletilir. `--hidden` ile açıldığında pencere, biri isteyene kadar hiç gösterilmez.
- **Ayar Dosyaları Sıfırlanıyordu:** Ayar, istatistik ve geçmiş dosyaları geçici dosyaya yazılıp yeniden adlandırılıyordu ama diske zorla yazılmıyordu; elektrik kesilmesi ya da düzensiz kapanıştan sonra Windows dosyayı sıfır baytla dolu bırakabiliyor, ayarlar ve istatistikler varsayılana dönüyordu. Yazma artık yeniden adlandırmadan önce diske zorlanıyor, yedek dosyası da aynı yoldan yazılıyor.
- **Discord Durumunda Şarkı Kapağı:** Yerel dosyalardan çalan şarkıların kapağı bilgisayardaki bir yol olduğu için Discord durumunda görünmüyor, yerine Neptune logosu çıkıyordu. Artık yalnızca herkese açık https kapakları gönderiliyor; yerel şarkılar için kapak Deezer araması ile bulunuyor ve bulunamazsa logo gösteriliyor.

---

## R10 (10.0.0) — 2026-12-02

### Eklenenler
- **yt-dlp Kendini Güncelliyor:** YouTube değiştikçe uygulamayla gelen yt-dlp birkaç hafta içinde eskiyip aramayı, indirmeyi ve çalmayı bozabiliyordu; düzeltmek için yeni bir Neptune sürümü gerekiyordu. Artık Neptune günde en fazla bir kez yt-dlp'nin GitHub yayınlarını denetler; daha yeni bir sürüm varsa `yt-dlp.exe` dosyasını indirir, aynı yayının `SHA2-256SUMS` listesindeki karmayla doğrular, dosyanın `--version` çıktısının yayın adıyla aynı olduğunu sınar ve ancak bundan sonra kullanır. İndirilen dosya kullanıcı verisindeki `tools/yt-dlp/<sürüm>/` klasöründe durur, uygulamayla gelen dosyaya dokunulmaz. Karma tutmazsa, dosya çalışmazsa ya da yanlış sürüm bildirirse indirme silinir ve kullanılan sürüm değişmez. Açılışta indirilen dosyanın karması yeniden denetlenir: değiştirilmiş ya da bozulmuş dosya silinip yeniden indirilir, uygulamayla gelen sürüm daha yeniyse indirilen kaldırılır. Ayarlar > Sistem'deki yeni "yt-dlp" bölümünde otomatik güncelleme kapatılabilir (kapalıyken uygulamayla gelen sürüm kullanılır) ya da "Şimdi Denetle" ile hemen denetlenebilir; kullanılan sürüm, son denetim zamanı ve varsa hatanın nedeni dört dilde gösterilir. Tanılama raporu yt-dlp durumunu da içerir; depolama hesabında indirilen araçlar uygulama payına sayılır. Yalıtılmış kopyada GitHub'dan 2026.11.23 sürümü indirildi (karma, yayımlanan `SHA2-256SUMS` ile aynı) ve çevrimiçi aramanın bu dosyayı çalıştırdığı süreç yolundan doğrulandı.
- **Yerleşik YouTube Araması:** Çevrimiçi arama artık yt-dlp'yi beklemeden, YouTube'un kendi web sayfasının kullandığı arama isteğiyle yapılıyor; sonuçlar yaklaşık bir saniyede geliyor ve gerektiğinde ikinci sayfa da okunuyor. İstek için gereken istemci sürümü gibi ayarlar koda yazılmadı: YouTube'un arama sayfasından okunuyor, altı saatte bir ve YouTube isteği reddettiğinde kendiliğinden tazeleniyor. Sonuçlar belirli bir sayfa düzenine bağlı kalmadan yanıttaki video ve liste kartları aranarak çıkarılıyor; YouTube eski kart biçimini (videoRenderer) yenisiyle (lockupViewModel) değiştirse de, ikisi de tanınmasa da video kimliği ve başlık taşıyan her kart bulunuyor. Shorts, canlı yayınlar ve sonsuz karışım listeleri sonuçlara karışmıyor. Bu yol sonuç vermezse arama eskisi gibi yt-dlp ile yapılıyor; yt-dlp de başarısız olursa yt-dlp'nin yeni sürümü günlük denetimi beklemeden (en çok saatte bir) aranıyor. YouTube oynatma listesi araması da aynı yolu kullanıyor ve liste başına şarkı sayısını gösteriyor.

### Değiştirilenler / Düzeltilenler
- **Ulaşılamayan Şarkılar Artık Silinmez:** Sıradaki şarkının dosyası bulunamayınca şarkı her durumda kütüphaneden, tüm çalma listelerinden, geçmişten ve istatistiklerden kalıcı olarak siliniyor, 8D ve video dosyaları da diskten siliniyordu. Harici disk takılı değilken, ağ klasörüne o an ulaşılamıyorken ya da Müzik klasörü taşındığında (kullanıcı adı değişikliği, yedekten geri yükleme) gerçekte silinmemiş şarkılar kayboluyordu. Artık dosyanın klasörüne ya da sürücüsüne ulaşılamıyorsa şarkı yalnızca atlanır. Dosya aynı adla müzik klasöründe bulunursa yolu kütüphanede ve listelerde düzeltilir ve şarkı yeni yerinden çalınır. Şarkı yalnızca klasörü yerindeyken dosya yoksa, otomatik denetimde kaldırılır; tıklanan şarkı hiçbir zaman silinmez.
- **Eksik Dosyalı Şarkıya Tıklamak:** Uygulama sessizce başka bir şarkıya geçiyordu (karışık çalmada rastgele bir şarkıya). Artık nedeni bildirimle söylenir: dosya bulunamadı ya da klasöre ulaşılamıyor. Art arda 5 eksik şarkıdan sonra çalma durur. Eksik dosya artık yanıltıcı "uyumlu biçime dönüştürülemedi" iletisiyle Hata Bildirimi listesine düşmez.
- **Arka Plan Videoları 11-15 Küçüldü:** 1080p 60 kare/sn ve yüksek bit hızındaki bu videolar 30 kare/sn'ye yeniden kodlandı; toplam boyut 89,8 MB'tan 57,7 MB'a indi (SSIM 0,993 ve üstü). Arka planda çözülen kare sayısı yarıya iner. Bu videolar henüz sunucuda olmadığı için kimse eski hâllerini indirmedi.
- **Oynatıcı Çubuğu:** "FX: Normal" düğmesi genel düğme kuralı yüzünden 16 px kalın yazıyla diğerlerinden büyük, A-B düğmesi kısaydı; ikisi de 8D ile aynı ölçüde (11 px, 27 px yükseklik).
- **Ayarlar Yanlış Kaydediliyordu:** Arka plan seçicisine hızlı tıklanınca ekranda Video 8 görünürken Video 9 kaydedilebiliyordu; uygulama yeniden açılınca farklı arka plan geliyordu. Ayar, eklenti ayarı ve şarkıya özel hız yazımları artık gönderildikleri sırayla işlenir.
- **Boş Arka Plan:** İndirilemeyen bir arka plan videosu seçildiğinde ekran boş kalıyordu. Artık diskteki varsayılan video gösterilir ve durum bir kez bildirilir.
- **Çalma Listesinde Boş Şarkılar:** "Kuyruğu listeye kaydet" ve toplu ekleme, listeye başlığı ve dosyası olmayan boş kayıtlar ekliyordu. Şarkılar artık tam bilgileriyle eklenir; mevcut listelerdeki boş kayıtlar otomatik temizlenir.
- **Windows Kutuları:** Liste adı sorma ve silme, Discord, eklenti ve paylaşım onayları "tauri.localhost diyor ki" başlıklı Windows kutusu açıyordu. Hepsi artık uygulamanın kendi temalı penceresinde.
- **Bağlantıdan Şarkı Tanıma:** Şarkı Tanı ekranındaki sosyal medya bağlantısından tanıma, eksik bir köprü işlevi yüzünden hiç çalışmıyordu; düzeltildi.
- **İlk Kurulum:** Sihirbazda seçilen yapay zeka modeli artık gerçekten önceden indiriliyor; önceden seçim yok sayılıyordu.
- **Söz Ekranı:** Sözü bulunmayan şarkılarda ham "lyrics.noLyrics" metni yerine anlaşılır bir ileti gösterilir.
- **"Sanatçı - Topic" Adları:** YouTube'un otomatik sanatçı kanallarından indirilen şarkılar kütüphaneye "Tarkan - Topic" gibi sanatçı adlarıyla kaydediliyordu; bu yüzden söz araması zorlaşıyor ve aynı sanatçının şarkıları iki farklı sanatçı gibi görünüyordu. Ek artık indirme, arama, radyo, liste içe aktarma ve şarkı tanımada atılıyor; mevcut kayıtlar ilk açılışta bir kez düzeltiliyor.
- **Arama Sonuçlarında Boş Sanatçı:** YouTube bazen arama sonuçlarını kanal adı olmadan gönderiyor; bu durumda çevrimiçi sonuçların sanatçısı boş görünüyor ve kütüphanede zaten olan şarkılar sonuçlardan ayıklanamıyordu. Sanatçı artık "Sanatçı - Şarkı" biçimindeki başlıktan alınıyor.
- **Yıl Özeti Yanlış Şarkıları Gösteriyordu:** Şarkı bazlı yıllık kayıt sonradan eklendiği için yıl özetinin "en çok dinlenen şarkılar ve sanatçılar" listesi yalnızca son birkaç günü sayıyordu (toplam 601 saatlik dinlemede en üstteki şarkı 0,2 saat görünüyordu). Eski kayıtlar ilk açılışta bir kez doğru yıla taşınıyor; dinleme günleri birden çok yıla yayılıyorsa yanlış yıla yazmamak için taşıma yapılmıyor.
- **İlk Kurulum Sihirbazı:** Yeni kullanıcının ilk gördüğü ekrandaki tüm metinler Türkçe karakter olmadan yazılmıştı ("Secimi", "sarki sozu", "Studyov"). Metinler düzeltildi ve sihirbaz artık İngilizce, Macarca ve Rusça da görünüyor; açıkken dil değişirse hemen güncelleniyor. Son adımdaki "Kurulumu Tamamla" düğmesinde onay işareti düğmenin tamamını kaplıyordu ve "Geri" düğmesindeki ok görünmüyordu; ikisi de düzeltildi. FLAC açıklaması artık kaynağı yeniden sıkıştırmadan sakladığını doğru anlatıyor.
- **Dil Desteği:** İngilizce, Macarca veya Rusça seçildiğinde pencere düğmeleri, kütüphane araç ipuçları, öneri kartlarındaki "Önerme / Sanatçıyı azalt" düğmeleri, FX ses paneli, ses çıkış cihazı ayarları, çalma listesi eşitleme, akıllı liste kuralları, paylaşım merkezi seçicileri, sözlerdeki yapay zekâ ilerleme yazısı ve kenar çubuğundaki Beta Merkezi Türkçe kalıyordu; hepsi çevrildi. Ayrıca güncelleme denetimi ekranı, arama önerileri, son çalınanlar sağ tık menüsü, kütüphane doktoru raporu, kütüphanedeki yinelenen şarkı paneli, LRC Şarkı Sözü Stüdyosu ve Beta Merkezi'nin tüm kartları (tanılama, AI modelleri, indirme geçmişi, depolama, kütüphane bakımı, ses kalitesi, klasör izleme, çevrimdışı arşiv, şarkı bilgisi düzenleyici) dört dilde gösteriliyor ve dil değişince açık ekranlar da yeni dile geçiyor. Ekran okuyucu etiketleri de artık seçilen dilde. Ayarlardaki kısayol listesi dil değiştirilince yeni dilde yeniden yazılıyor. Yüzdeler Türkçede "%40", diğer dillerde "40%" biçiminde gösteriliyor.
- **Kalan Türkçe Metinler Çevrildi:** İngilizce, Macarca veya Rusça seçildiğinde Yıl Özeti penceresi, Paylaşım Merkezi'nin geçmiş kartları, durum iletileri ve uyarıları, Discord girişi iletileri, söz bulma ve çeviri bildirimleri, eklenti bildirimleri, eklenti güvenlik uyarısı ve eklenti ayar penceresi, oyun modu bildirimleri, yerel dosya açma uyarıları, şarkı ve çalma listesi sağ tık menüleri, kuyruk paneli (şarkı sayısı, taşıma ve çıkarma düğmeleri), toplu seçim bildirimleri ve Kulak Süresi ayrıntıları Türkçe kalıyordu; hepsi dört dilde. Scrobble, İstatistik Dışa Aktarma ve Otomatik Yedek bölümleri Macarca ve Rusçada İngilizce görünüyordu; artık kendi dillerinde. Bu üç bölüm, ritim sahnesi model durumu, yerel API durumu, cihaza bağlı EQ bilgisi ve perde düğmesi dil değişince uygulamayı yeniden açmadan yeni dile geçiyor; Scrobble bölümünde yazılmış ama kaydedilmemiş alanlar dil değişince silinmiyor. Kuyruğu temizleme ve kuyruğu liste olarak kaydetme bildirimleri sözlükte eksik olduğu için ekranda ham anahtar adı gösteriyordu, düzeltildi.
- **Paylaşım Merkezi Düğmeleri:** "Doğrula" ve "İçe Aktar" düğmeleri bir kez kullanıldıktan sonra simgelerini kaybediyordu; içe aktarma düğmesindeki seçili şarkı sayacı da bundan sonra güncellenmiyordu. Artık yalnızca düğmenin yazısı değişiyor. "Şu An Çalan" düğmesi Türkçe dışındaki dillerde boş oynatıcıyı tanımıyordu, düzeltildi.
- **Discord Profili:** Hiçbir yerde gösterilmeyen eski canlı etkinlik kartının kodu kaldırıldı; bu kod saniyede birkaç kez boşuna çalışıyor, her çal/duraklat ve şarkı değişiminde profil bilgisini yeniden istiyordu.
- **Yazım:** FX düğmesinin ipucundaki "Tikla ve degistir" ve ses çıkışı ayarındaki "Aktif EQyu" yazımları düzeltildi.
- **Beta Merkezi ve LRC Stüdyo:** Şarkı bilgisi düzenleyici kütüphane yüklenirken aynı kartı iki kez ekleyebiliyordu, kaydetme ise hiçbir geri bildirim vermiyordu; artık tek kart ekleniyor, şarkı seçilince alanlar kendiliğinden doluyor ve "Kaydedildi" ya da hata iletisi görünüyor. Kütüphane tarama, yeniden bağlama, yinelenen şarkı birleştirme, akıllı kural kaydetme ve model hazırlama hataları artık sessizce yutulmuyor, kartın içinde gösteriliyor. LRC Stüdyo'da "&" içeren söz satırları liste görünümünde bozuluyordu, düzeltildi; pencere yeniden açıldığında önceki oturumun durum iletisi artık görünmüyor. Kütüphane doktoru hata metnini kaçışsız HTML olarak basıyordu, düzeltildi. LRC kartındaki, artık var olmayan bir metin kutusunu arayan ve tıklanınca yalnızca hata veren "Kelime Zamanı Taslağı Oluştur" düğmesi kaldırıldı.
- **YouTube Araması Çalışmıyordu:** IPv6 adresi olan ama IPv6 üzerinden bağlanamayan ağlarda yt-dlp her bağlantıda önce IPv6'yı deneyip bir buçuk dakikadan fazla bekliyordu; arama 15 saniyede zaman aşımına uğradığı için sonuç hiç gelmiyordu. Neptune artık açılışta YouTube'a IPv4 ve IPv6 ile aynı anda bağlanmayı deniyor; yalnızca IPv4 çalışıyorsa yt-dlp'ye IPv4 kullanmasını söylüyor (yarım saatte bir yeniden denetleniyor). Bu yalnızca aramayı değil, yt-dlp ile yapılan indirme ve çalmayı da hızlandırıyor: aynı arama 97 saniyeden 2 saniyeye indi.
- **Arama Sonuçları Görünmüyordu:** Ana sayfadaki "Sesleri keşfet" araması sonuçları dinleme geçmişinin altına, yaklaşık bir buçuk ekran aşağıya yazıyordu; arama yapılınca ekranda bir şey değişmiyormuş gibi görünüyordu. Arama sürerken geçmiş bölümü gizleniyor ve sonuç başlığı görünür alana getiriliyor; arama temizlenince geçmiş geri geliyor.
- **Testler:** Arayüzün çağırdığı her köprü işlevini, her IPC kanalının arka uç karşılığını ve dört dildeki çeviri anahtarlarını (artık modüllerdeki anahtarlar ve ekran okuyucu etiketleri de dahil) denetleyen otomatik testler eklendi; kurulum sihirbazının, Beta Merkezi'nin ve LRC Stüdyo'nun dört dilde aynı metinlere sahip olduğu ve yıl özeti taşımasının doğru çalıştığı da denetleniyor. yt-dlp güncellemesi gerçek GitHub'a gitmeden, GitHub gibi yönlendiren sahte bir yayın sunucusuyla sınanıyor (yeni sürüm, güncel sürüm, karma uyuşmazlığı, yanlış sürüm bildiren ya da çalışmayan dosya, ulaşılamayan sunucu). Çevrilen modüllerde ve ana dosyada koda gömülü Türkçe arayüz metni kalmadığı, ana dosyadaki her çeviri anahtarının sözlükte bulunduğu, diğer dillerin sözlüğünde Türkçe metin olmadığı ve ayar bölümlerinin dil değişince tek kopya olarak yeniden kurulduğu da denetleniyor Yerleşik YouTube araması gerçek YouTube yanıtlarından alınmış örneklerle ve YouTube gibi davranan sahte bir sunucuyla sınanıyor (ilk arama, kayıtlı ayarlarla arama, ikinci sayfa, YouTube istemci sürümünü değiştirince kendini toparlama, liste araması, bozuk sunucu); gerçek YouTube ile deneme isteğe bağlı olarak çalıştırılabiliyor (JS 202, Rust 266 test).

---

## R9 (9.0.0) — 2026-11-30

### Eklenenler
- **Windows Medya Denetimi:** Windows'un ses açılır penceresinde ve kilit ekranında artık yalnızca "Neptune Music" değil, çalan şarkının adı, sanatçısı, kapağı ve süresi görünür. Karttaki düğmeler, klavye ve kulaklık medya tuşları (oynat, duraklat, sonraki, önceki, ileri sarma) oynatıcının kendi düğmeleri üzerinden çalışır; kuyruk ve geçiş efektleri aynı kalır. Bilgi Media Session ile WebView2 üzerinden iletilir (`dist/renderer/assets/media-session.js`). Yalıtılmış kopyada Windows medya oturumu API'siyle doğrulandı.
- **Görev Çubuğu Düğmeleri:** Görev çubuğundaki pencerenin önizlemesinde önceki, oynat/duraklat ve sonraki düğmeleri gösterilir; oynat/duraklat simgesi çalma durumuna göre değişir. Tıklamalar tepsi menüsüyle aynı olayları kullanır (`src-tauri/src/thumbbar.rs`).

### Değiştirilenler / Düzeltilenler
- **Boştaki İşlemci Yükü:** OBS koruması kayıt programlarını bulmak için her 4 saniyede bir `tasklist` süreci başlatıyordu. Tek çağrı yaklaşık 47 ms işlemci harcıyordu; bu, uygulamanın boştaki toplam yükünden (tek çekirdeğin yaklaşık yüzde 0,9'u) fazlaydı. Süreç adları artık uygulamanın içinden, anlık görüntüyle (`CreateToolhelp32Snapshot`) okunur.
- **Sessizlik Kesici Şarkıları Atlıyordu:** Eklenti sessizliği ses seviyesi uygulandıktan sonra ölçtüğü için ses kapalıyken ya da çok kısıkken her şey sessiz görünüyordu. Şarkı başı 90 ms'de bir yaklaşık 1 saniye ileri sarılarak 15 saniyeye kadar atlanıyor (her atlamada ses kesiliyordu), son 20 saniyede de 2 saniye sonra sonraki şarkıya geçiliyordu. Ses kapalıyken ya da yüzde 5'in altındayken denetim yapılmaz.
- **Güncelleme Ayarları Kaydedilmiyordu:** "Otomatik denetle" ve "otomatik indir" anahtarları köprüde bulunmayan bir işlevi çağırdığı için değişiklikler hiç kaydedilmiyordu. Ayrıca güncelleme bildiriminde geçerli bir SHA-256 karması yoksa ya da bağlantı HTTPS değilse kurulum dosyası artık indirilmez. Güncelleme metinleri Türkçe karakterlerle yazıldı ve sürüm R biçiminde gösterilir.
- **Eski Şarkı Videoları Sıkıştırılır:** Sıkıştırma gelmeden önceki sürümlerin indirdiği şarkı videoları gereksiz ses kanalı taşıyor ve tanesi 24 MB'a kadar yer tutuyordu (yeni indirilenler ortalama 1 MB). Açılıştan 3 dakika sonra bunlar bir kez, sırayla yeniden sıkıştırılır (x264, 30 kare, sessiz); ffmpeg iki iş parçacığıyla sınırlanır, oyun açıkken beklenir. Yalnızca müzik klasöründeki, uygulamanın kendi adlandırdığı videolara dokunulur; sonuç küçük değilse ya da dosya kullanımdaysa özgün dosya kalır.
- **Discord Bağlantısı:** Topluluk davet bağlantısı `discord.gg/6dAdB9UCun` oldu (filigran, Rich Presence düğmesi, menü ve README).
- **Küçük Düzeltmeler:** Beta Merkezi menü öğesine diğerleri gibi simge eklendi; açılışta uyku kodunun arka plan videosunu duraklatmasından doğan zararsız uyarı artık basılmaz; şarkı haritası hata metinleri Türkçe karakterli.

---

## R8 (8.0.0) — 2026-11-30

### Değiştirilenler / Düzeltilenler
- **Küçültme ve Büyütmede Takılma (Asıl Kaynak):** Wry, WebView2'nin yerel sürükleme alanı desteğini her pencerede açıyordu. WebView2 de üst çubuğun sürükleme alanını düğmelerin çevresinden parçalayıp her parça için şeffaf bir alt pencere açıyordu (yaklaşık 32 pencere). Bu pencereler tarayıcı penceresini sayfa boştayken bile saniyede yaklaşık 100 `WM_PAINT` ve 450 `WM_NCPAINT` ile yeniden boyatıyor, tarayıcı ana iş parçacığının dörtte biri ile üçte biri arasını tüketiyordu. Destek kapatıldı (`windows.rs`: `disable_native_drag_regions`); boyama iletileri sıfırlandı. Ölçüm (240 Hz ekran, 220 rastgele küçült/büyüt/geri aç komutu, iki tur): p95 bekleme 123-139 ms'den 30 ms'ye, en uzun bekleme 764 ms ve 10,3 saniyeden 31 ms'ye indi. Düzeltmesiz yapıda bir küçültme komutunun hiç işlenmediği görüldü (pencere yanıt veriyordu, komut kayboldu); düzeltilmiş yapıda 440 komutta görülmedi.
- **Pencere Sürükleme:** Sürükleme ve çift tıklayınca büyütme artık yalnızca köprüdeki fare işleyicisiyle yapılır. Sürükleme Windows'un taşıma döngüsüne girdiği için sayfa fare bırakmayı görmeyebildiğinden çift tıklama, tarayıcının tıklama sayısına ek olarak zamandan (500 ms) ve konumdan (6 piksel) da anlaşılır. Başlık çubuğuna sağ tıklayınca açılan Windows sistem menüsü artık açılmaz.

---

## R7 (7.0.0) — 2026-11-28

### Eklenenler
- **Söz Senkron Ayarı:** Sözler ekranında sözleri 0,25 ve 1 saniyelik adımlarla öne alıp geciktiren düğmeler var; ayar şarkı başına `lyrics-offsets` kaydında kalıcı saklanır ve yedeklere dahildir. Elle ayar yapılmamışsa giriş kısmına göre otomatik kayma hesaplanır.
- **Süreye Göre Söz Eşleşmesi:** LRCLIB aramasında şarkının süresi dikkate alınır; süresi tutan ve zaman damgalı sözler öne çıkar.
- **A-B Bölüm Döngüsü:** Oynatıcıdaki A-B düğmesiyle şarkının bir bölümü döngüye alınır; dalga formunda bölüm şeridi gösterilir.
- **Cihaz Profilleri:** Ses çıkışı ayarlarında her çıkış cihazı için söz gecikme telafisi ve cihaza bağlı EQ seçilebilir; Bluetooth kulaklıklara ilk seçimde 180 ms gecikme önerilir.
- **Kütüphane Araçları:** "Yinelenenleri Bul" Kütüphane görünümüne, "Akıllı Kural" Çalma Listeleri görünümüne taşındı.
- **Otomatik Oyun Modu:** Oyun Modu ayarı kapalıyken de öndeki pencere tam ekransa ya da Windows'un oyun olarak tanıdığı bir uygulamaysa (Game Bar kaydı, `HKCU\System\GameConfigStore\Children`) mod kendiliğinden devreye girer, Neptune'a dönülünce kalkar. Kendiliğinden geçişler ayarı değiştirmez ve bildirim göstermez. Büyütülmüş sıradan pencereler oyun sayılmaz; listede olmayan bir oyun, oyundayken Win+G ile "Bunun bir oyun olduğunu hatırla" seçilerek eklenebilir (`src-tauri/src/game_detect.rs`).

### Değiştirilenler / Düzeltilenler
- **Arka Plan Videosu Oynamıyordu:** Video henüz bilgisayara inmemişken kullanılan uzak yedek adres hiç oynamıyordu (`MEDIA_ERR_SRC_NOT_SUPPORTED`): video etiketi `crossorigin` taşıyordu, R2 sunucusu ise CORS başlığı göndermiyor. Öznitelik kaldırıldı; videonun pikselleri okunmadığı için gerekmiyordu.
- **Görsel Sürükleme:** Kapak ve profil görselleri fareyle sürüklenince yarı saydam kopyaları oluşmuyor.
- **Açılışta Beyaz Ekran:** WebView2'nin varsayılan arka planı siyah yapıldı.
- **Wrapped İstatistikleri:** Köprüde iki kez tanımlanan `getListeningStats` yüzünden dinleme istatistikleri yerine Wrapped verisi dönüyordu; Wrapped artık `getWrappedStats` kullanır. Wrapped penceresi Esc ile kapanır.
- **Küçük Düzeltmeler:** Bukalemun teması oynatıcı kapağından renk alır; OBS koruması yeni dil seçiminde de güncellenir; kurucu dosyası R sürüm biçiminde adlandırılır (`NeptuneMusicR7.exe`).

---

## R6 (6.0.0) — 2026-11-26

### Eklenenler
- **Kare Bütçesi:** Arayüz hareketi artık ekranın yenileme hızıyla değil sabit bir sınırla çalışır: pencere odaktayken kare döngüleri en çok 60, süs animasyonları 30 kare; odak dışında döngüler 15 kare ve süs animasyonları durur; arka planda ve Oyun Modunda hareket en aza iner (`dist/renderer/assets/frame-budget.js`).
- **Kaplanan Pencerede Duraklatma:** Öndeki başka bir uygulama (ör. büyütülmüş ya da tam ekran bir oyun) ekranı kapladığında videolar, görselleştirici ve animasyonlar "Akıllı Arka Plan GPU Tasarrufu" ayarından bağımsız olarak durur; müzik çalmaya devam eder, pencere geri açılırken takılmaması için bellek boşaltılmaz.

### Değiştirilenler / Düzeltilenler
- **Küçültme ve Büyütmede Takılma:** Yüksek yenileme hızlı ekranlarda sürekli kare üretimi WebView2 ana iş parçacığını boyama iletileriyle dolduruyor, pencere görev çubuğundan küçültülüp büyütülürken saniyelerce takılıyor, bazen hiç yanıt vermiyordu. Kare sayısı sınırlandı. Ölçüm (240 Hz ekran, 220 rastgele küçült/büyüt/geri aç komutu): 1 saniyeyi aşan komut 21'den 5'e, en uzun bekleme 4,5 saniyeden yaklaşık 2 saniyeye indi; tarayıcı sürecinin ana iş parçacığı boştayken yüzde 82-86 yerine yüzde 28 meşgul. Önceki değerler hata ayıklama yapısıyla, yenileri yayın yapısıyla ölçüldü; takılma WebView2 sürecinde olduğu için fark küçük beklenir. İlk ölçüm turunda bir kez 30 saniyelik yanıtsızlık görüldü, sonraki 440 komutta tekrarlanmadı.

---

## v27.0 (27.0.0) — 2026-11-05

### Eklenenler
- **Rust Arka Ucu:** Arka uç Electron ve Node.js yerine Rust ve Tauri 2 ile yeniden yazıldı (`src-tauri/`). Arayüz aynı HTML ve JavaScript dosyalarıyla sistemdeki WebView2 içinde çalışır. Kurulum Chromium taşımaz.
- **Veri Uyumluluğu:** Uygulama `%APPDATA%\neptune-music` klasöründeki kütüphane, çalma listesi, ayar ve model dosyalarını olduğu gibi kullanır. Eski sürümün arayüz tercihleri (`localStorage`) ilk açılışta otomatik taşınır.
- **Yerel Yapay Zeka Motoru:** Whisper, NLLB, MiniLM ve AudioSet AST modelleri ONNX Runtime ile ayrı bir yardımcı süreçte çalışır; eski model önbelleği yeniden indirilmeden kullanılır.
- **Eski Kurulumdan Geçiş:** Kurucu, sağlam kaldırıcısı olan eski Electron kurulumunu verileri koruyarak kaldırır ve kısayolları yeni uygulamaya yönlendirir.
- **Çevrimdışı Albüm Kapakları:** Uzak kapaklar `userData/covers` altında 512x512 JPEG olarak saklanır; kartlar, kuyruk ve mini oynatıcı kapakları ağ olmadan gösterir. Aynı kapak yalnızca bir kez indirilir, mevcut kapaklar açılıştan 5 saniye sonra arka planda taşınır ve kaybolan dosyalar sonraki açılışta onarılır.

### Değiştirilenler / Düzeltilenler
- **Eklenti Betikleri ve CSP:** Eklenti motoru `new Function` kullandığı için `script-src 'self'` altında hata veriyor, Sessizlik Kesici çalışmıyordu. Betikler artık `unsafe-eval` eklenmeden `/__plugin/<id>.js` adresinden `<script>` ile yüklenir. Kapalı veya onaysız yüksek riskli eklentilerin betikleri bu adresten sunulmaz.
- **Eklenti Göstergeleri:** Sessizlik Kesici göstergesi ve sızma testi rozeti arayüzde bulunmayan `.player-center` / `#player-bar` öğelerini aradığı için hiç görünmüyordu. Artık oynatıcı çubuğundaki `.player-toggles` grubuna eklenir.
- **Test Paketi:** Arka uç testleri Rust'a geçti (`npm run test:rust`); `npm test` yalnızca arayüz ve köprü dosyalarını denetler.
- **Dil Algılama:** `franc` yerine `whatlang` kullanılır. Söz tanıma ve çeviri akışındaki dil tahmini kısa metinlerde eskisinden farklı sonuç verebilir.
- **Yanlış Ekran Kartı Seçimi Düzeltildi:** Kart numarası WMI sırasıyla kaydediliyor, DirectML ise DXGI sırasını kullanıyordu; birden fazla kartı olan sistemlerde AI seçilen kart yerine başka bir kartta (çoğu zaman işlemcinin grafik biriminde) çalışabiliyordu. Kart listesi artık DXGI'den okunur, VRAM gerçek değeriyle gösterilir ve varsayılan seçim en çok VRAM'li karttır. Kayıtlı seçim kart adına göre yeni numaraya taşınır ve ilk açılışta bir kez daha sorulur.
- **İlk Açılışta Kart Seçimi:** Kurulum tamamlanmış ama ekran kartı seçilmemişse yalnızca kart seçim adımı açılır; diğer ayarlar değiştirilmez. Kurulum sihirbazındaki Whisper seçimi artık uygulamanın kullandığı `aiModel` ayarına da yazılır.
- **Whisper GPU'da:** GPU modunda Whisper'ın kodlayıcısı ve çözücüsü VRAM'de (fp32) çalışır. Bir model bir kartta GPU hatası verirse (ör. sürücü sıfırlanması) söz tanıma CPU'da tamamlanır ve bu model-kart çifti için sonraki seferlerde doğrudan CPU kullanılır.
- **Simge Durumu ve Tepsi Uykusu:** Pencere simge durumuna küçültüldüğünde veya tepsiye indiğinde, "Akıllı Arka Plan GPU Tasarrufu" kapalı olsa bile animasyonlar, görselleştirici ve sessiz arka plan videoları durur. Birkaç saniye sonra uygulamanın ve WebView2 süreçlerinin çalışma kümesi boşaltılır (Windows bu sayfaları sıkıştırılmış belleğe taşır), uykuda dakikada bir tekrarlanır; müzik kesintisiz çalar. Ayarın kapsamı artık yalnızca pencerenin başka uygulamaların arkasında kalmasıdır.
- **Spotify Uyumlu API: Kuyruk, Arama ve Şarkı Başlatma:** `/v1/search` (kütüphanede arama), `/v1/me/player/queue` (okuma ve ekleme), `/v1/tracks` ve `PUT /v1/me/player/play` ile `uris` / `context_uri` / `offset` desteği eklendi. Şarkı ve liste adresleri Neptune'a özgüdür (`neptune:track:<kimlik>`, `neptune:playlist:<kimlik veya ad>`); Spotify adresleri açık bir mesajla reddedilir.
- **Chromium Bayrakları İçin Ortam Değişkeni:** `NEPTUNE_BROWSER_ARGS` ek WebView2 bayrakları geçirir (bellek ve başarım denemeleri için).
- **Dosya Sürükle-Bırak:** Pencereye dosya bırakma yeniden çalışır. WebView2'de bırakılan dosyaların yolu sayfaya verilmediği için köprü dosyaları ana sürece gönderir, gerçek yollar arayüzün mevcut bırakma işleyicisine iletilir (`src-tauri/src/file_drop.rs`). Sayfa içi sürükleme (kuyruk sıralama) etkilenmez.
- **Spotify Uyumlu Oynatıcı API'si:** Yerel API, Spotify Web API'nin oynatıcı uç noktalarını (`/v1/me/player`, `currently-playing`, `devices`, `recently-played`, `play`, `pause`, `next`, `previous`, `seek`, `volume`, `shuffle`, `repeat`) aynı yol ve yanıt biçimiyle sunar (`/v1` ve `/api/v1`). Spotify'a göre yazılmış bot ve widget'lar taban adresi değiştirerek şu an çalan şarkıyı Neptune'dan okur. Neptune'a özgü kimlikler kullanılır; belirli şarkı başlatma, arama ve OAuth desteklenmez. Ayrıntılar `API.md` 5.6.
- **Deezer Bağlantıları:** "Link ile ekle" kutusu Deezer şarkı bağlantılarını, liste içe aktarma kutusu Deezer çalma listesi ve albüm bağlantılarını kabul eder (`deezer.com`, `link.deezer.com`, `deezer.page.link`). Anahtar gerekmez; Deezer'ın herkese açık API'si kullanılır, 100'er parçalık sayfalar sınırsız liste için birleştirilir. Ses Spotify içe aktarmasındaki gibi YouTube'dan alınır. İçe aktarılan listeler Spotify listeleri gibi eşitlenebilir. Yanlış tür (ör. liste kutusuna şarkı bağlantısı) açık bir mesajla reddedilir (`src-tauri/src/deezer.rs`).
- **Dinleme Kaydı (Scrobble):** Dinlenen şarkılar ListenBrainz ve Last.fm hesabına gönderilebilir (Ayarlar > Sistem). Şarkı 30 saniyeden uzunsa ve yarısı (en çok 4 dakika) dinlenmişse bir kez kaydedilir; süre duvar saatiyle ölçülür, ileri sarma sayacı hızlandırmaz, duraklatma ve uyku boşlukları sayılmaz. Çalan şarkı bilgisi de gönderilir. Geçici ağ hatalarında kayıtlar diskte bekler (en çok 500) ve dakikada bir yeniden denenir; geçersiz anahtar gibi kalıcı hatalar ayarlarda gösterilir. Last.fm için kendi API anahtarın gerekir (parola saklanmaz, yalnızca oturum anahtarı tutulur). Anahtarlar `settings.json` yerine ayrı `scrobble.json` dosyasında durur; yerel API, ayar anlık görüntüsü ve yedekler bu dosyayı içermez. ListenBrainz uyumlu kendi sunucusu olanlar `scrobble.json` içindeki `listenbrainzUrl` değerini değiştirebilir (`src-tauri/src/scrobble.rs`).
- **Yıl Özeti ve İstatistik Dışa Aktarma:** Ayarlar > Sistem altında seçilen yılın özeti (toplam süre, etkin gün, en yoğun gün, en uzun art arda gün, en çok dinlenen şarkı ve sanatçılar) gösterilir; gün gün veya şarkı başına süreler CSV (Excel için BOM'lu, formül gibi başlayan metinler korunur) ya da JSON olarak kaydedilir. Yerel API'ye `/api/stats/year` ve `/api/stats/export` eklendi. Şarkı bazlı yıllık döküm bu sürümden itibaren tutulur; eski yıllar için yalnızca günlük süreler bulunur.
- **Otomatik Yedek ve Bulut Klasörü:** Ayarlar > Sistem altında zamanlanmış yedek açılabilir (1-720 saat aralık, 1-60 yedek saklama). Kütüphane, çalma listeleri, ayarlar ve istatistikler müzik dosyaları olmadan tek bir ZIP olarak seçilen klasöre yazılır; OneDrive, Dropbox veya Google Drive klasörü seçilirse yedekler o uygulamayla buluta eşitlenir. Dosya önce `.part` adıyla yazılıp tamamlanınca adlandırılır, yalnızca `neptune-otomatik-yedek-YYYY-AA-GG-SSDD.zip` desenindeki eski yedekler silinir. Bulutta durduğu için Discord girişi, bot anahtarı ve yerel API anahtarı yedeğe konmaz; geri yüklemeden sonra yeniden girilir. Yedek "Yedekten geri yükle" ile açılır (`src-tauri/src/auto_backup.rs`).
- **Daha Hızlı Açılış:** Ana pencere artık yt-dlp, node ve ffmpeg sürüm denetiminin bitmesini beklemez; bu denetim (yaklaşık 1,2 sn) pencereyle birlikte arka planda yürür. Yalıtılmış kopyada arayüzün yüklenmesi yaklaşık 2,4 sn'den 0,8-1,5 sn'ye indi. Eksik araç yine ayrı bir iletişim kutusuyla bildirilir ve tanılama ekranında görünür.
- **Açılış Süresi Profili:** Her açılış aşamasının geçtiği süre hata çıktısına (`[açılış] ...`) yazılır ve `startup:getReport` ile (`window.neptune.getStartupReport()`) okunur; en yavaş aşama ayrıca belirtilir (`src-tauri/src/startup.rs`).
- **Tepside Başlarken Donma:** İlk uyku sürümü WebView2'yi görünmez ve düşük bellek moduna alıyordu; oturum açılışında tepside başlayan uygulamada bu, pencere işlemlerini kilitliyor, kapakları ve yerel arka plan videosunu yüklenmez bırakıyordu. Bu iki çağrı kaldırıldı.
- **Arka Plan Videosu:** Seçili arka plan açılıştan sonra ve pencere uykudan her uyandığında denetlenir; doğru oynamıyorsa menüden seçilmiş gibi yeniden uygulanır. Şarkıya özel video oynarken dokunulmaz.
- **GPU ile Çeviri:** GPU modunda NLLB çevirisinin çözücüsü de DirectML üzerinde çalışır; işlemci yükü yaklaşık 3,5 kat azalır. Önbellekli çözücü adımları DirectML'de bozuk sonuç verdiği için dizi her adımda yeniden hesaplanır; bu yüzden çeviri CPU'ya göre biraz daha uzun sürebilir. GPU çözücüsü hata verirse CPU'ya dönülür.
- **Söz Tanıma Parçaları:** Whisper her 30 saniyelik bölümü tek geçişte işler; eski sürümdeki 5 saniyelik örtüşmeli birleştirme yoktur.
- **Kurulum Ekranı:** Özel kurulum arayüzü (`NeptuneSetupUI`) yerine standart kurulum sihirbazı kullanılır.
- **Ses Dönüştürme:** `prepareCompatible` çıktısına `-f mp4` eklendi. `/api/share/export/track` uç noktası düzeltildi.
- **Kütüphane Boyutu:** Kapaklar `library.json` içine gömülmez; kayıtta yalnızca dosya adresi (`cover`) ve özgün adres (`coverRemote`) tutulur. Taşıma sırasındaki değişiklikler toplu yazılır.
- **Discord, Yerel API ve Yedekler:** Discord ve API yanıtları yerel dosya yolu yerine özgün kapak adresini kullanır; `/api/playback/cover` kaydedilmiş dosyayı ağ olmadan sunar. Yedeklere özgün adresler yazılır, kapaklar geri yüklemeden sonra yeniden indirilir.
- **Depolama Kullanımı Hesabı:** NTFS dosya kimlikleri 2^53 sınırını aştığında yuvarlanıp farklı dosyaların tek sayılmasına ve boyutların eksik gösterilmesine yol açan hata giderildi.
- **Test Kararlılığı:** `npm test` her test sürecine ayrı geçici kayıt klasörü verir; paralel çalışan testler artık aynı ayar dosyasının üzerine yazmaz.

---

## v26.1 (26.1.0) — 2026-10-28

### Eklenenler
- **İnternetten Şarkı Sözü Getirme Butonu:** AI ile altyazı çıkarılmış olsa dahi şarkı sözü araç çubuğuna (`#lyrics-fetch-online-btn`) ve boş şarkı sözü ekranına (`#lyrics-empty-online-btn`) eklenen "İnternetten Söz Getir" butonuyla LRCLIB ve NetEase üzerinden senkronize orijinal sözlerin doğrudan yeniden çekilebilmesi sağlandı.
- **Canlı AI İlerleme Yüzdesi Göstergesi:** AI şarkı sözü transkripsiyonu (Whisper) ve AI şarkı sözü çevirisi (NLLB-200) işlemleri sırasında kullanıcıya anlık yüzde (`%0` - `%100`) ve animasyonlu ilerleme çubuğu (`#lyrics-ai-progress-wrap`) gösteren dinamik durum göstergesi eklendi.
- **AMD Radeon ve NVIDIA Ekran Kartlarına %100 Donanım Hızlandırma Desteği:** `src/lib/translate.js` ve `src/lib/liveTranscribe.js` modellerinde DirectML (`dml`, `device_id: 0`) donanım sağlayıcısı ve çoklu iş parçacığı (`intraOpNumThreads: 4`) yapılandırılarak tüm DirectX 12 uyumlu AMD Radeon RX serisi ve NVIDIA GeForce GPU'larda yapay zekâ modellerinin tam donanım hızlandırmasıyla çalışması sağlandı.
- **Çok Dilli Şarkı Sözü Yerelleştirmesi:** Yeni eklenen internetten söz getirme ve ilerleme durumu metinleri `tr`, `en`, `hu`, `ru` dillerine eksiksiz eklendi.
- **Üst Çubuk Neptün Sözleri:** 100'den fazla özel Neptün sözü, döngüsel benzersiz rastgele seçim motoru ve havalı Neptün mavisi vurgusuyla üst çubuğa entegre edildi.

### Değiştirilenler / Düzeltilenler
- Taban sürüm `26.1.0` (`v26.1`) olarak güncellendi; kenar çubuğu sürüm etiketi, açılış perdesi, `package.json`, `dist.js` ve testler `v26.1` ile senkronize edildi.

---

## v26.0 (26.0.0) — 2026-10-25

### Eklenenler
- **Tam Sistem ve Müzik Yedeği (All-in-One Backup):** Kütüphanedeki tüm parçalar, çalma listeleri, indirilmiş ses dosyaları (`musicDir`), 8D sesler, arka plan videoları, özel arka planlar, eklentiler (`plugins`), indirme geçmişi (`download-history`), şarkı sözü düzenlemeleri, akıllı kurallar ve tüm kullanıcı tercihleri tek bir arşivde (`.zip`) toplanacak şekilde yedekleme motoru (`src/lib/backup.js`) geliştirildi.
- **Tek Tıkla Yedeği Geri Yükleme (One-Click Atomic Restore):** Yedek dosyası seçildiğinde tüm medya dosyalarını yerel klasöre çıkaran, veritabanı kayıtlarını atomik olarak geri yükleyen, herhangi bir hata anında önceki duruma geri dönen ve uygulamayı anında yeniden başlatarak verileri yükleyen tek tıkla kurtarma mimarisi entegre edildi.
- **Cloudflare R2 Otomatik Güncelleme Motoru (`src/lib/autoUpdater.js`):** Cloudflare R2 genel erişim ağı üzerinden `latest.json` manifestini denetleyen, semver karşılaştırması yapan, arka planda kurulum paketini sessizce indirip SHA-256 doğrulamasını yürüten ve tek tıkla arka planda `/S` parametresiyle güncelleyen yerel otomatik güncelleme motoru eklendi.
- **Web Tabanlı Ultra Hafif Yükleyici (`NeptuneMusicSetup.exe` ~197 KB):** Kullanıcıların yüzlerce megabaytlık kurulum dosyasını doğrudan indirmesine gerek bırakmayan; açıldığında Cloudflare R2 üzerindeki `latest.json` manifestinden güncel sürümün asıl yürütülebilir dosya adını dinamik olarak öğrenen, gerçek zamanlı indirme hızı/kalan süre göstergesiyle indiren ve arka planda `/S` parametresiyle kuran C# / WPF tabanlı modern web yükleyici geliştirildi.
- **Dinamik Exe ve Kök Dizin Fallback Havuzu:** Cloudflare R2 genel depolama kök dizini (`/NeptuneMusicV26.0.exe`) ve alt dizinleri (`/updates/`) arasında otomatik rota geçişi yapan, 404 yanıtı veya yetersiz dosya boyutu durumunda bir sonraki adrese atlayan dayanıklı çoklu URL indirme mimarisi entegre edildi.
- **Hafifletilmiş Kurulum Paketi (185.31 MB):** Kurulum paketi 300 MB sınırının oldukça altına indirilerek 185 MB seviyesine optimize edildi; arka plan videoları R2 doğrudan akışına taşınarak LZMA/Solid maksimum sıkıştırma ile paketlendi.
- **Otomatik Sonlandırma ve Görev Temizliği:** Web yükleyici üzerinden asıl kurulum tamamlandığında veya arka planda `/S` modunda çalıştırıldığında yükleyici penceresi askıda kalmadan kendisini otomatik olarak güvenle sonlandırır.
- **Otomatik Güncelleme Ayarları ve Arayüzü (`auto-updater-ui.js` & `dist/renderer/index.html`):** Ayarlar > Sistem sekmesine "Otomatik Güncelleme (Cloudflare R2)" paneli eklendi; "Açılışta Güncellemeleri Otomatik Denetle", "Güncellemeleri Arka Planda Otomatik İndir", "Şimdi Güncellemeleri Denetle" ve "Şimdi Güncelle ve Yeniden Başlat" kontrolleri `tr`, `en`, `hu`, `ru` dillerinde eksiksiz bağlandı.
- **Otomatik Dağıtım Manifesti Üretimi (`build/dist.js`):** Derleme sürecinde `NeptuneMusicV26.0.exe` çıktısının SHA-256 ve SHA-512 karmalarını hesaplayarak Cloudflare R2'ye yüklenmeye hazır `latest.json` ve `latest.yml` dosyalarını üreten otomatik paketleme adımı eklendi.
- **Otomatik Güncelleme ve Yedekleme Birim Testleri (`tests/auto-updater.test.js`):** Semver çözümleme, sürüm karşılaştırma, Cloudflare R2 URL doğrulaması, yerel HTTP mock sunucusu ile güncelleme simülasyonu ve yedek depoları kontrolüyle test sayısı 276'ya ulaştı (%100 başarı).

### Değiştirilenler / Düzeltilenler
- Taban sürüm `26.0.0` (`v26.0`) olarak güncellendi; kenar çubuğu sürüm etiketi, açılış perdesi, `package.json`, `dist.js` ve testler `v26.0` ile senkronize edildi.

---

## v25.2 (25.2.0) — 2026-10-25

### Eklenenler
- **60 FPS DirectX/WPF Çerçevesiz Kurulum Stüdyosu (`NeptuneSetupUI.exe` & `build/compile-setup-ui.js`):** Klasik gri Win32 NSIS penceresi ve okunmayan siyah başlıklı sözleşme kutusu tamamen kaldırılarak; Windows 10 ve Windows 11 üzerinde yerleşik bulunan .NET Framework 4.8 C# derleyicisi (`csc.exe`) ile derlenen ~176 KB boyutunda, harici hiçbir çalışma zamanı indirmesi gerektirmeyen, 120 ms altında anında açılan 60 FPS GPU hızlandırmalı çerçevesiz uzay-stüdyo kurulum arayüzü geliştirildi.
- **Canlı Kozmik Görsel Efektler ve Ekolayzer:** Kurulum penceresi başlığında dönen çift eliptik yörüngeli ve uydulu Neptune gezegeni, dikey süzülen parıltılı yıldız tozu parçacıkları, canlı 14 çubuklu prosedürel ses spektrum analizörü (equalizer), anlık disk alanı denetçisi (`Gerekli Alan / Kullanılabilir Alan`) ve parıltılı (shimmer) neon aksiyon düğmeleri eklendi.
- **Pencere İçi Animasyonlu Çıkış Onayı ve Hata Modalları:** İşletim sisteminin eski sarı ünlemli `MessageBox` diyalogları tamamen iptal edilerek; pencere içi kararan arka plan üzerinde yaylanarak açılan neon kehribar kalkanlı onay kartı (*"Kurulumdan Çıkılsın mı?"*) ve kızıl-neon hata kurtarma sahnesi entegre edildi.
- **Tam UTF-8 Çok Dilli Yerelleştirme (`tr`, `en`, `hu`, `ru`):** Kurulum arayüzü ve yasal bilgilendirme sözleşmesi tam Türkçe karakterlerle (`İ, ı, ş, ğ, ü, ö, ç`) donatıldı; sistem dilini otomatik algılayan ve sağ üstte anlık dil geçişi sağlayan 4 dilli sözlük motoru bağlandı.
- **Sessiz NSIS Çekirdeği Köprüsü (`installer.nsh`):** `customInit` makrosunda `NeptuneSetupUI.exe` başlatılarak kullanıcı kuruluma onay verdiğinde `SetSilent silent` moduna geçildi; klasik Win32 sayfaları ve SpiderBanner tamamen bastırılırken disk çıkarma boyutu ve kurulum aşamaları aynı pencere içinde gerçek zamanlı ilerleme çubuğuyla senkronize edildi.
- **Uygulama İçi Kritik Hata Penceresi Modernizasyonu (`src/lib/customErrorDialog.js`):** Koyu uzay gradyanı, `@keyframes errorModalEnter` yaylanma animasyonu, `@keyframes pulseGlow` nefes alan uyarı rozeti ve tam Türkçe karakterlerle stüdyo temasına tam uyumlu hale getirildi.
- **Kurulum Stüdyosu Birim Test Paketi (`tests/setup-ui.test.js`):** C# kaynak kodu bütünlüğü, 4 dilli yerelleştirme eşitliği, `csc.exe` derleme çıktısı PE doğrulama, NSIS köprüsü ve lisans metni kontrolleriyle birim test sayısı 268'e ulaştı (%100 başarı).
- **Senkron Ritim Sahnesi (Beat Stage / Canlı Orkestra):** Alt oynatıcı çubuğunun sol alt köşesine (`#beat-stage-slot`, 152x52 px kompakt görünüm) ve tıklandığında açılan genişletilmiş konser sahnesi penceresine (`#beat-stage-popover`, 380x220 px tam grup görünümü) şarkının ritmiyle, temposuyla, perde yapısıyla ve bölümleriyle milisaniyelik senkron çalışan prosedürel neon vektör sahne motoru eklendi.
- **Çevrimdışı MIR Beatmap Motoru (`src/lib/rhythmAnalyzer.js` & `src/lib/beatmapCache.js`):** İzole `mlWorker` yardımcı sürecinde 22050 Hz mono FFmpeg akışı üzerinden 2048 noktalı merkezlenmiş STFT, Fitzgerald (2010) Harmonik-Perküsyon Kaynak Ayrıştırması (HPSS), oktav hatası korumalı otokorelasyon + tarak filtreli BPM tahmini, Ellis (2007) dinamik programlama vuruş izleme, 4/4 ölçü başı (downbeat) tespiti, Kick / Snare / Hi-Hat / Crash / Fill ayrıştırması, kroma/RMS tabanlı bölüm analizi (`intro`, `verse`, `chorus`, `drop`, `solo`, `breakdown`, `outro`) ve 50 MB kotalı kalıcı `userData/beatmaps/` önbelleklemesi geliştirildi.
- **Gerçek Zamanlı Yan Dal DSP ve Öngörülü Hareket Zamanlayıcısı (`beat-stage-engine.js`):** `window.__neptuneAudioNodes.gainNode` üzerinden ana görselleştiriciyi ve ses miksini etkilemeyen 2048-FFT salt-okunur yan dal `AnalyserNode` bağlandı; 5 bantlı uyarlanabilir medyan eşikli (MAD) anlık vuruş yakalayıcı, canlı akışlar için IOI tempo tahmincisi, `outputLatency + baseLatency` ses donanımı gecikme telafisi ve `playbackRate` ölçekli 85 ms öngörülü baget/pena kaldırma (anticipation lift) zamanlayıcısı entegre edildi.
- **2-Kemik IK/FK Enstrüman İskeletleri (`beat-stage-rigs.js`):** Davulcu (kick pedalı, trampet, hi-hat, tom, salınımlı crash zili ve akustik cajon varyantı), Elektro/Akustik Gitarist ve Basçı (`dominantPitch` eğrisine göre klavyede kayan perde eli, alternatif aşağı/yukarı pena vuruşu, tel titreşimi, solo spot ışığı pozu ve kafa sallama), DJ Performansçısı (çift plak, vuruş duyarlı 2x4 pad ızgarası, drop eller havada animasyonu), sahne ışıkları ve zıplayan seyirci silüeti sıfır bellek tahsisiyle (zero-allocation) kodlandı.
- **İsteğe Bağlı Yapay Zekâ Enstrüman Sınıflandırıcısı (`src/lib/rhythmAiClassifier.js`):** `@huggingface/transformers` üzerinden `Xenova/ast-finetuned-audioset-10-10-0.4593` modeliyle şarkıdaki gerçek enstrüman kadrosunu (elektro gitar, akustik gitar, bas, davul seti, synthesizer/DJ) tanıyan, varsayılanda kapalı (`beatStageAi: false`) ve 60 saniye boşta kaldığında RAM boşaltan isteğe bağlı AI sınıflandırma katmanı eklendi.
- **Ritim Sahnesi Ayarlar Paneli ve 4 Dilli Yerelleştirme:** Ayarlar > Görünüm kategorisine `beatStageEnabled`, `beatStageStyle` (`auto`, `rock`, `electronic`, `acoustic`, `minimal`), `beatStageSensitivity`, `beatStageShowBpm`, `beatStageAi` ve önbellek temizleme kontrollerini içeren `#beat-stage-settings-panel` eklendi; tüm metinler `tr`, `en`, `hu`, `ru` sözlüklerine %100 anahtar eşitliğiyle doğal çeviri olarak işlendi.
- **Ritim Sahnesi Birim Test Paketi (`tests/beat-stage.test.js`):** Sentetik 120 BPM darbe dizisiyle BPM/vuruş hizalama hassasiyeti, 60 Hz kick ile 215 Hz trampet ayrımı, 70/140 BPM oktav hatası direnci, HPSS ayrıştırması, önbellek kota budaması ve GPU Tasarrufu uyumluluğunu doğrulayan kapsamlı testler eklendi (toplam test sayısı 256'ya ulaştı).
- **Cloudflare R2 Arka Plan Video Yöneticisi ve Bütünlük Doğrulama Motoru (`backgroundVideoManager.js`):** 10 adet hazır arka plan videosu kurulum dosyasından ayrılarak Cloudflare R2 doğrudan akışına taşındı; kurulum boyutu yaklaşık 127 MB küçültüldü. Program açılışında `userData/backgrounds/` klasörü taranarak videoların varlığı ve MP4 kutu/sihirli bayt (`ftyp`) bütünlüğü doğrulanır, eksik veya bozuk olan tüm videolar aynı anda eşzamanlı (paralel) olarak arka planda indirilir; video hazır olduğunda yerel oynatmaya geçilirken inene kadar sıfır bekleme süresiyle doğrudan R2 akışı sağlanır.

### Değiştirilenler / Düzeltilenler
- **Kurulum ve Varsayılan Arka Plan Video Optimizasyonu:** Kurulum esnasında NeptuneSetupUI üzerinden Cloudflare R2'den `background2.mp4` asenkron indirilerek uygulamanın ilk açılışına hazır hale getirildi; varsayılan hazır arka plan videosu `video2` (`background2.mp4`) olarak ayarlandı. Arka plan videosu otomatik indirmesi varsayılanda kapalı (`trackVideoAutoDownload: false`), şarkı değişince video değiştirme varsayılanda açık (`trackVideoAutoSwitch: true`) yapıldı.
- **Kurulum Ekranı ve İlerleme Güvenilirliği:** Kurulum stüdyosu ilerleme ekranına *"Lowwynin Kalemini Kırdılar."* neon söz alıntısı eklendi; kurulumun %85 seviyesinde takılma riski `$INSTDIR\setup-done.flag` ve dinamik paket boyutu hesaplamasıyla tamamen giderilerek %100 akıcı tamamlanma sağlandı.
- **OBS Yayın Gizleme Gözü Üst Pencere Çubuğuna Taşındı:** Sol alt oynatıcı çubuğunda bulunan OBS yakalama koruması göz butonu (`#obs-stealth-btn`, `.obs-stealth-slot`), sağ üst pencere kontrol çubuğuna (`.titlebar-controls`, `#titlebar-discord` düğmesinin hemen soluna) 28x28 px kompakt başlık çubuğu stili ve sürükleme korumasıyla (`-webkit-app-region: no-drag`) taşındı; mevcut tüm gizlilik işlevleri ve durum göstergeleri korundu.
- **Arka Plan GPU Tasarrufu ve Oyun Modu Tam Entegrasyonu:** Ritim Sahnesi kanvas döngüleri `gpu-saver.js` örtüşme (`onOcclusionChanged`), görünürlük (`onVisibilityChanged`), Oyun Modu (`game-mode-active`) ve `prefers-reduced-motion` durumlarına bağlanarak pencere arkada kaldığında %0 CPU/GPU tüketecek şekilde optimize edildi.
- Taban sürüm numaralandırması `25.2.0` (`v25.2`) olarak güncellendi; kenar çubuğu ve açılış perdesi sürüm etiketleri senkronize edildi ve NSIS paketleyici `NeptuneMusicV25.2.exe` üretecek şekilde yapılandırıldı.

---

## v25.1 (25.1.0) — 2026-10-25

### Eklenenler
- **Akıllı Pencere Örtüşme (Occlusion) Algılaması ve Arka Plan GPU Tasarrufu:** Neptune Music başka bir programın (Discord, tarayıcı, oyun, dosya yöneticisi vb.) arkasında kaldığında ya da simge durumuna küçültüldüğünde arka plan 1080p video çözücüsü (`#bg-video`, `#track-bg-video`), WebGL/Canvas spektrum analizörü, ortam parçacıkları ve şarkı sözü render döngüleri otomatik olarak askıya alınarak arka plan GPU tüketimi %80 seviyesinden %0'a indirildi.
- **Pencere Boyutundan Bağımsız Örtüşme Desteği (Tam Ekran ve Pencere Modu):** Örtüşme optimizasyonu yalnızca tam ekran modunda değil, normal ve serbest boyutlandırılmış pencere modlarında da eksiksiz çalışır; aynı ekranda başka bir pencereye odaklanıldığında arka plan render yükü derhal kesilir, Neptune'a geri tıklandığında anında uyanır.
- **Yapılandırılabilir Arka Plan GPU Tasarrufu Seçeneği:** Arka plan örtüşme optimizasyonu Ayarlar > Ekstra Özellikler paneline `backgroundGpuSaver` seçeneği olarak bağlandı (`#background-gpu-saver-toggle`); varsayılanda açık olacak şekilde yapılandırıldı, kullanıcı tercihine bağlı olarak anlık açılıp kapatılabilmesi sağlandı ve `tr`, `en`, `hu`, `ru` dillerinde tam yerelleştirildi.
- **Çoklu Monitör ve Yan Ekran Koruması:** Kullanıcı çift veya çoklu monitör kullandığında, odak ana ekrandaki başka bir uygulamada olsa bile Neptune Music yan ekranda açık duruyorsa kullanıcının şarkı videosunu ve görsel efektleri izlediği algılanır; animasyonlar ve video oynatımı kesintiye uğratılmadan tam akıcılıkla çalışmaya devam eder.

### Değiştirilenler / Düzeltilenler
- **Ayarlar Geçiş Senkronizasyonu:** Arka Plan GPU Tasarrufu ayarının açılıp kapatıldığında anlık olarak tüm renderer modüllerine (`gpu-saver.js`, `ambient-animations.js`, `track-video-background.js`, `audio-visualizer.js`, `mini-media-sandbox.js`) anında yansıması sağlandı.
- Taban sürüm numaralandırması `25.1.0` (`v25.1`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) ve açılış perdesi sürüm etiketi `v25.1` olarak senkronize edildi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`, `package.json`) `NeptuneMusicV25.1.exe` çıktısı verecek şekilde yapılandırıldı.

---

## v25.0 (25.0.0) — 2026-10-24

### Eklenenler
- **Ultra Hızlı Şarkı İndirme ve Ayrıştırılmış Arka Plan Videosu:** Şarkı ekleme sürecinde 1080p video indirme ve sıkıştırma işlemi ana ses akışından ayrıldı; ses indiği an şarkı kütüphaneye ve listelere anında kaydedilerek çalmaya hazır duruma getirilirken video arka plan kuyruğunda indirilir.
- **Çok Parçalı (Multi-Fragment) İndirme ve Hızlı oEmbed Denetimi:** `yt-dlp` indirme motoruna çok parçalı indirme desteği (`concurrentFragments: 4-8`) eklendi; YouTube meta veri kontrollerinde yavaş proses çağırma yerine hafif YouTube oEmbed API'siyle yaklaşık 100ms seviyesinde hızlı ön kontrol sağlandı.
- **Sihirli Bayt (Magic Bytes) Ses Başlık Doğrulaması:** İndirilen ses dosyalarının geçerliliği doğrudan ilk 16KB içerisindeki konteyner sihirli baytları (`OggS`, `fLaC`, `ID3`, MP3 sync, `ftyp`) üzerinden test edilerek gereksiz FFmpeg süreçlerinin açılması engellendi.
- **Önerilerde Anında Akış (Instant Streaming) ve Ön Tamponlama:** Ana sayfadaki şarkı öneri kartlarına doğrudan anında oynatma yeteneği bağlandı; şarkının tamamının diske inmesi beklenmeden 1 saniyede akış üzerinden çalma başlatılır. Çalan şarkının son 8 saniyesinde bir sonraki parçanın ses metadata'sı, dalga formu ve kapağı arka planda ısıtılarak kesintisiz geçiş sağlandı.
- **Kalıcı Önbellekleme ve Çalışma Zamanı Hızlandırması:** Ana sayfa önerileri `recommendations-cache.json` disk önbelleğine bağlanarak açılışta anında sunuldu; ikili bağımlılık (ffmpeg, yt-dlp) kontrol durumları bellekte saklanarak mükerrer proses sorguları ortadan kaldırıldı.
- **Toplu İşlemlerde Eşzamanlılık ve Tek Seferlik Disk Güncellemesi:** Kütüphaneye tek hamlede çoklu şarkı yazan `library.addMany()` metodu geliştirildi; toplu indirmelerde eşzamanlı görev sınırı 3'e, yerel dosya eklemelerinde 4'e çıkarıldı.
- **Arayüz Görsel Tembel Yükleme ve Hedefli Sınıf Güncellemesi:** Kütüphane kartlarındaki görsellere `loading="lazy" decoding="async"` nitelikleri uygulandı; çalan şarkı değişimlerinde tüm ızgara DOM'unu baştan oluşturan fonksiyon yerine yalnızca ilgili kartın `.playing` sınıfı anlık olarak güncellendi.

### Değiştirilenler / Düzeltilenler
- Taban sürüm numaralandırması `25.0.0` (`v25.0`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) ve açılış perdesi sürüm etiketi `v25.0` olarak senkronize edildi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`, `package.json`) `NeptuneMusicV25.0.exe` çıktısı verecek şekilde yapılandırıldı.

---

## v24.0 (24.0.0) — 2026-10-24

### Eklenenler
- **Kütüphane Eşleşme Optimizasyonu (truthy guard & cache):** `library.js` içerisindeki `add()` fonksiyonunda başlık ve sanatçı normalizasyonu döngü başına taşınarak mükerrer fonksiyon çağrıları kaldırıldı; boş/tanımsız başlıkların sahte kopya eşleşmesi üretmesini engelleyen truthy guard koruması güçlendirildi.
- **Kapsamlı Güvenlik, Uç Durum ve Performans Test Paketi:** `tests/integration-benchmarks-and-security.test.js` eklenerek; 1000+ şarkılık kütüphane arama süresi (benchmark), yol sızması (path traversal) ve zararlı dosya engelleme, yarım kalan indirmelerdeki `.part` dosyası izolasyonu ve ekran okuyucu (ARIA/rol) erişilebilirlik denetimleri resmi test paketine dahil edildi (toplam test sayısı 234'e çıkarıldı).
- **Paylaşım Merkezi Karanlık Cam Form Tasarımı:** Paylaşım Merkezi dışa ve içe aktarma kartlarındaki metin ve not kutuları (`#share-author-input`, `#share-genre-input`, `#share-desc-input`, `#share-target-new-name`, `#share-preview-search-input`) işletim sisteminin beyaz varsayılan stillerinden arındırılarak Neptune tasarım diline tam uyumlu karanlık stüdyo cam arka planına (`rgba(10, 14, 23, 0.85)`), saydam sınırlara ve açık mavi (`#38bdf8`) neon odaklanma efektine kavuşturuldu.
- **Kaynak Koddan Komutla Başlatma Altyapısı (CLI & Shell Launchers):** Projenin hem çalışma kökünden hem de kaynak dizininden tek bir komutla (`neptune`, `start`, `npm start`, `npm run dev`, `node start`) açılabilmesi için `scripts/start.js`, `bin/neptune.js`, `start.cmd`, `start.bat`, `start.ps1`, `neptune.cmd`, `neptune.bat` ve `neptune.ps1` başlatıcıları entegre edildi. Windows PowerShell script kısıtlamalarını aşan doğrudan yürütme köprüleri, `--dev` parametresi ile otomatik geliştirici konsolu (DevTools) açma yeteneği ve komut satırından dosya/argüman yönlendirme kalkanı eklendi.

### Değiştirilenler / Düzeltilenler
- Taban sürüm numaralandırması `24.0.0` (`v24.0`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) ve açılış perdesi sürüm bilgisi `v24.0` olarak senkronize edildi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`, `package.json`) `NeptuneMusicV24.0.exe` çıktısı verecek şekilde yapılandırıldı.

---

## v23.1 (23.1.0) — 2026-10-23

### Eklenenler
- **Kaynak Koddan Komutla Başlatma Altyapısı (CLI & Shell Launchers):** Projenin hem çalışma kökünden hem de kaynak dizininden tek bir komutla (`neptune`, `start`, `npm start`, `npm run dev`, `node start`) açılabilmesi için `scripts/start.js`, `bin/neptune.js`, `start.cmd`, `start.bat`, `start.ps1`, `neptune.cmd`, `neptune.bat` ve `neptune.ps1` başlatıcıları entegre edildi. Windows PowerShell script kısıtlamalarını aşan doğrudan yürütme köprüleri, `--dev` parametresi ile otomatik geliştirici konsolu (DevTools) açma yeteneği ve komut satırından dosya/argüman yönlendirme kalkanı eklendi.
- **Yasal Sorumluluk Reddi Kurulum ve Açılış İptal Güvenliği:** Hem Windows kurulum sihirbazına (`build/license.txt`, NSIS `licensePage` ve `MUI_LICENSEPAGE_CHECKBOX`) hem de ilk açılış ekranına (`startup-splash`) açık "Reddet ve Kurulumu İptal Et" (`startup-decline-btn`) mekanizması entegre edildi. Kullanıcı yasal uyarıyı kabul etmediğinde veya pas geçmek istediğinde kurulum ve uygulama başlatma süreci derhal iptal edilerek program güvenle sonlandırılır (`app.quit()`), kütüphaneye veya arka plan tepsisine erişim engellenir.
- **Çok Dilli İptal Butonu Desteği:** Yasal uyarı reddetme butonu için `tr`, `en`, `hu` (Macarca) ve `ru` (Rusça) dillerinde %100 eşitlikle yerelleştirilmiş sözlük anahtarları (`legal.declineBtn`) eklendi.
- **Ses Görselleştirici ve Mini Ekolayzırda Akıcı Sönümleme (Smooth Decay):** Müzik duraklatıldığında veya sonlandığında ses dalgası çubuklarının (`#audio-visualizer-canvas`) ve mini ekolayzır çubuklarının (`.mini-equalizer`) anında pat diye kaybolması engellendi; çubukların mevcut genliklerinden tabana doğru yumuşak ve akıcı bir hızla (~0.75s) süzülerek sönümlenmesi sağlandı.
- **Bölüm Çökme Kurtarma Kalkanı (Automatic Crash Recovery):** Ana pencere arayüzü (`mainWindow`), Mini Oynatıcı (`miniPlayerWindow`) veya şarkı sözleri katmanı beklenmedik biçimde çöktüğünde (`render-process-gone`), uygulamanın beyaz ekranda donup kalması engellenerek çöken bölümün 400ms içinde otomatik olarak yeniden başlatılması sağlandı; Web Audio DSP motoru ve alt süreçler için kesintisiz otomatik toparlanma entegre edildi.

### Değiştirilenler / Düzeltilenler
- **Audio FX Normal Mod Hız Sıfırlama ve Senkronizasyon Koruması:** 'Slowed + Reverb' (0.85x) veya 'Nightcore' (1.25x) gibi değiştirilmiş tempo modlarından 'Normal' ses moduna geçiş yapıldığında, önceki özel hız önbelleğinin devrede kalarak oynatma hızının 0.85x seviyesinde takılı kalması sorunu giderildi; normal moda geçişte hedef hız 1.00x'e eşitlenerek pitch koruması açıldı, parça bazlı ve genel oynatıcı hız ayarları eşzamanlı olarak kalıcı biçimde 1.00x'e sıfırlandı.
- **Hata Bildirimi Sonrası Sekme Görünürlük Kurtarması:** Hata Bildirimi sekmesine tıklandıktan sonra diğer sekmelere (Ana Sayfa, Kütüphane, Çalma Listeleri, Ayarlar vb.) geçiş yapıldığında sayfaların gizli kalması sorunu giderildi; sekme geçişlerinde `display: none` inline kısıtlamaları otomatik olarak kaldırılarak pürüzsüz görünürlük sağlandı.
- **Ayarlar Arama Çubuğu Metin ve Büyüteç Çakışması Giderildi:** Ayarlar sayfasındaki arama kutusunda (`#settings-search-input`) genel stil ezilmesi nedeniyle metnin büyüteç simgesi içine girmesi sorunu giderildi; sol tarafa 46px güvenli nefes payı ve öncelikli ID seçici kuralları uygulandı.
- Taban sürüm numaralandırması `23.1.0` (`v23.1`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) ve açılış perdesi sürüm bilgisi `v23.1` olarak güncellendi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`, `package.json`) `NeptuneMusicV23.1.exe` çıktısı verecek şekilde senkronize edildi.

---

## v23.0 (23.0.0) — 2026-10-23

### Eklenenler
- **Yasal Sorumluluk Reddi Ekranı İlk Kurulum Koruması:** Yasal bilgilendirme ve sorumluluk reddi perdesi yalnızca uygulamanın ilk kurulumunda (ilk çalıştırmasında) bir defa gösterilecek şekilde yapılandırıldı; kullanıcı onayı kalıcı olarak `localStorage` ve masaüstü `electron-store` ayarlarıyla senkronize edildi.
- **Sıfır Gecikmeli Başlatma ve Anında Geçiş:** Daha önce sorumluluk reddini kabul etmiş olan kullanıcılar için açılıştaki 1.8 saniyelik yapay bekleme döngüsü tamamen kaldırılarak perdenin DOM seviyesinde doğrudan gizlenmesi ve uygulamanın anında açılması sağlandı.
- **Kişiselleştirilmiş Karanlık Mod Hata Penceresi:** Windows'un klasik işletim sistemi hata diyalogları (`dialog.showMessageBoxSync`, `dialog.showErrorBox`) iptal edilerek, Neptune Music tasarım diline uygun karanlık arka planlı, saydam kenarlıklı, kopyalanabilir teknik hata paneli ve arayüz içi bildirimler entegre edildi.
- **Şarkı Sözleri Paneline Doğrudan AI Altyazı Butonu:** Şarkı sözü bulunamayan durumlarda otomatik AI aramasının CPU/GPU tüketmemesi için arama varsayılanda kullanıcının kontrolüne verildi; sözler paneline "AI ile Altyazıları Al" eylem butonu eklendi.
- **Arama Önerilerinden Kütüphane Şarkısına Doğrudan Geçiş:** Arama kutusu açılır listesindeki yerel parçalara tıklandığında kütüphane sekmesine geçiş, ilgili şarkının ekranda bulunarak vurgulanması ve otomatik oynatılması sağlandı.
- **Çalan Şarkı Kartı ve Oynat/Duraklat Butonunda Dinamik Canlı Renk Geçişleri:** Şarkı kartı üzerindeki eski gri rozet kutusu kaldırılarak kart oynatma butonu kalıcı görünür kılındı; şarkı çalarken hafif hareketli grafit-kömür siyahına, duraklatıldığında ise Satürn sarısı ile turuncu arasında yumuşakça hareket eden bir gradyana dönüştürüldü. Alt oynatıcı barındaki ana oynat/duraklat butonu (`#play-btn`) şarkı çalarken hafif hareketli Neptune mavisi ve kan kırmızısı karmasına, durdurulduğunda ise Satürn sarısı ve turuncu tonlarına bürünerek canlı görsel geri bildirim kazandı.

### Değiştirilenler / Düzeltilenler
- **AI ve Çeviri Bellek Sızıntısı Koruması:** Whisper transkripsiyonu ve NLLB çeviri modellerinde q8 kuantizasyon uygulanarak, ONNX bellek havuzunun iş bitiminde boşaltılması ve bellek kullanımının 12 GB RAM sınırına taşması engellendi.
- **Şarkı Sözü Eşleştirme ve Sanatçı Filtresi:** YouTube müzik videoları ve plak şirketi kanallarındaki başlık formatları akıllıca ayrıştırılarak yabancı veya alakasız şarkı sözlerinin yanlış atanması önlendi.
- Taban sürüm numaralandırması `23.0.0` (`v23.0`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) ve açılış perdesi sürüm bilgisi `v23.0` olarak güncellendi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`) `NeptuneMusicV23.0.exe` çıktısı verecek şekilde senkronize edildi.

---

## v22.2 (22.2.0) — 2026-10-22

### Eklenenler
- **Sıradaki (Kuyruk) Panelinin Baştan Aşağı Yenilenmesi:** Eski düz liste ve HTML seçim kutusu kaldırılarak; her şarkı için 36x36 mini albüm kapağı, canlı mini ekolayzer dalgası veya sıra rozeti, şarkı süresi, zarif SVG yukarı/aşağı taşıma ve çıkarma butonları, anlık arama/ekleme çubuğu, toplam kalan dinleme süresi (`X şarkı · Y dk kaldı`), "Kuyruğu Temizle" ve "Çalma Listesi Olarak Kaydet" özellikleriyle modern cam kart tasarımına kavuşturuldu.
- **Ses Dalgasında Canlı Şarkı Sözü Önizlemesi (Lyric-Aware Scrubbing):** Oynatıcı çubuğundaki ses dalgası üzerinde fare gezdirildiğinde, senkronize sözü olan parçalarda tam o saniyede söylenen şarkı sözü dizesini cam efektli önizleme balonunda canlı gösteren akıllı zamanlama balonu entegre edildi.
- **Kütüphane Sıralama Ölçütleri ve Çoklu Seçim (Toplu İşlem Çubuğu):** Kütüphane başlığına Son Eklenenler, En Çok Çalınanlar, Şarkı Adı (A-Z), Sanatçı ve Süreye göre anında sıralama seçicisi eklendi; `Ctrl+Tık` veya "Çoklu Seç" moduyla birden fazla şarkı seçildiğinde ekranın alt kısmında beliren yüzen cam Toplu İşlem Çubuğu (`Sıradaki Çal`, `Kuyruğa Ekle`, `Listeye Ekle`, `Favorilere Al`, `Sil`) getirildi.
- **Uzun Şarkı İsimleri İçin Yumuşak Kayan Yazı (Smooth Fade Marquee):** Alt oynatıcı barında veya kartlarda kutuya sığmayan uzun şarkı başlıklarının kesilmesini önleyen, iki kenarı soluklaşan (`mask-image`) akıcı ve göz yormayan stüdyo kayan yazı animasyonu eklendi.
- **Çok Dilli Sözlük Eşitliği:** Kuyruk, kütüphane sıralaması ve toplu işlem çubuğu metinleri `tr`, `en`, `hu` (Macarca) ve `ru` (Rusça) dillerine %100 eşitlikle el çevirisi yapılarak sözlüklere eklendi.
- **Genişletilmiş Birim ve Entegrasyon Test Paketi (216 Test):** Çekirdek girdi doğrulama, pencere güvenliği, görev havuzu (`TaskPool`), Kütüphane Doktoru disk taraması, bakım ve yeniden bağlama (`relink`), önbellek motorları (`translationCache`, `liveLyricsCache`, `lyricEdits`), akıllı kurallar (`smartRules`), geçmiş ve istatistik motorları, DSP ses efektleri (`effects.js`), İsveç Çakısı araçları (`toolkit.js`), Oyun Modu (`game-mode.js`), Chameleon renk motoru, yasal açılış perdesi ve 4 dilli i18n sözlük simetrisini kapsayan test dosyaları eklendi; toplam test sayısı 216'ya çıkarıldı.
- **Açılış Yükleme Perdesi ve Yasal Sorumluluk Reddi (Startup Splash Disclaimer):** Uygulama başlatılırken ve ses motoru/kütüphane hazırlanırken ekranın ortasında açılan, Neptune Music logosu ve sürüm bilgisiyle birlikte bağımsızlık beyanı, telifli içerik barındırmama ilkesi ve son kullanıcı sorumluluğunu net bir biçimde belirten cam efektli açılış perdesi entegre edildi; ilk açılış için "Kabul Ediyorum ve Başlat" onay butonu ve sonraki açılışlar için akıcı geçiş sağlandı.

### Değiştirilenler / Düzeltilenler
- **Hata Bildirimi Görünürlük Kalkanı:** Oturumda gerçekleşen herhangi bir hata bulunmadığı sürece kenar çubuğundaki "Hata Bildirimi" butonunun ve hata panelinin kesinlikle gizli kalması sağlandı; CSS özgüllük çakışmaları çözülerek hatalar temizlendiğinde butonun anında kaybolması sağlandı.
- **İsveç Çakısı Ayar Koruması:** Kenar çubuğundaki "İsveç Çakısı" araçlar sekmesinin Ayarlar > Sistem menüsünden kullanıcı tarafından etkinleştirilmediği sürece hiçbir şekilde görünmemesi ve açılmaması sağlandı; başlangıç gizliliği, tıklama olay koruması ve kaydedilmiş görünüm güvenlik bariyerleri entegre edildi.
- Taban sürüm numaralandırması `22.2.0` (`v22.2`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) `v22.2` olarak güncellendi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`) `NeptuneMusicV22.2.exe` çıktısı verecek şekilde senkronize edildi.

---

## v22.1 (22.1.0) — 2026-10-20

### Eklenenler
- **Albüm Kapağına Duyarlı Dinamik Renk Motoru (Chameleon Theme):** Çalınan parçanın kapak görselindeki canlı tonları analiz ederek arayüz vurgu rengine ve ambiyans aurasına otomatik yansıtan açılıp kapatılabilir (`chameleonThemeEnabled`) akıllı renk motoru eklendi.
- **Görselleştirici Stüdyosu (Visualizer Studio):** Canlı Web Audio spektrum analizörüne açılıp kapatılabilirlik (`visualizerEnabled`) ve 3 farklı görselleştirme stili (`bars` - spektrum çubukları, `wave` - akışkan dalga, `circular` - dairesel radyal) kazandırıldı.
- **Detaylı Dinleme İstatistikleri ve Özet Kartları (Neptune Wrapped):** Kenar çubuğundaki Kulak Süresi butonundan açılan; toplam dinleme süresi, en çok dinlenen parçalar ve sanatçılar, zaman dilimi dağılımı ve favori ses efektini görsel kartlarla sunan detaylı analiz penceresi eklendi.
- **Gelişmiş Stereo Genişlik ve Kanal Denge Stüdyosu (Stereo Widener & Panning):** Audio FX stüdyosu içerisine Web Audio StereoPannerNode ile sol/sağ kanal dengesi ve Haas efektli stereo sahne genişletme kaydırıcıları eklendi.
- **Yerel AI Vokal ve Enstrüman Ayırıcı (AI Stem Splitter):** Parçaları yerel FFmpeg merkez faz tersleme motoruyla vokal ve karaoke altyapı parçalarına ayıran, açılıp kapatılabilir (`aiStemSplitterEnabled`) stem ayırıcı eklendi.
- **Kütüphane Doktoru (Eksik Dosya ve Kalite Denetleyicisi):** Kütüphanedeki silinmiş, taşınmış veya 0 bayt bozuk dosyaları denetleyen; varsayılan kapalı (`libraryDoctorEnabled: false`), isteğe bağlı haftada 1 otomatik arka plan taraması veya tek tıkla manuel denetim sunan doktor motoru eklendi.
- **Kalıcı AI Şarkı Sözü Çevirisi:** AI ile çevrilen şarkı sözlerinin önbellekte saklanması ve aynı şarkı tekrar dinlenmek istendiğinde çift dilli ayar bağımsız olarak hatırlanıp otomatik ekrana getirilmesi sağlandı.
- **Sol Menü (Sidebar) Minimalist Stüdyo İkonları:** Kenar çubuğundaki tüm sekmelere (Ana Sayfa, Kütüphane, Çalma Listeleri, Ayarlar, Sözler, Şarkı Tanı, Paylaşım Merkezi, İsveç Çakısı) ince hatlı, minimalist SVG stüdyo ikonları ve aktif sekmede parlayan vurgu efektleri eklendi.
- **Aktif Çalan Şarkı Kartı Canlı Geri Bildirimi:** Çalan şarkı kartı düz donuk maviden çıkarılarak derinlikli koyu cam degradeli ve neon çerçeveli hale getirildi; albüm kapağının sağ altına canlı 3 çubuklu hareketli ekolayzer dalga rozeti entegre edildi.
- **Çok Dilli Sözlük Eşitliği:** Eklenen tüm yeni özelliklerin arayüz metinleri `tr`, `en`, `hu` (Macarca) ve `ru` (Rusça) dillerine %100 eşitlikle el çevirisi yapılarak sözlüklere eklendi.

### Değiştirilenler / Düzeltilenler
- **Şarkı Sözü Arama Motoru Tamiri (Unicode & Akıllı Başlık Desteği):** `normalize` fonksiyonundaki ASCII `[^\w\s]` sınırlaması giderilerek Türkçe (`ç, ğ, ı, ö, ş, ü, İ`) ve tüm dünya dillerinin harfleri korundu; `(Official Video)`, `(Clip)` gibi etiketler temizlenerek ve `Sanatçı - Şarkı` başlıkları akıllıca ayrılarak söz bulma başarısı tam kapasiteye çıkarıldı.
- **A-B Loop Aracının Kaldırılması:** Oynatıcı çubuğunda spektrum üzerinde yer alan A-B pinleri ve etiketi kullanıcı talebiyle tamamen kaldırıldı.
- **Şarkı Sözleri Çeviri Seçici Görsel İyileştirmesi:** Şarkı sözleri ekranındaki `Çeviri:` karşısındaki bembeyaz opak açılır menü, arka planla bütünleşen saydam koyu cam temasına (`rgba(255, 255, 255, 0.08)`) ve yumuşak parlamaya kavuşturuldu.
- Taban sürüm numaralandırması küçük güncelleme kuralına uygun olarak `22.1.0` (`v22.1`) yapıldı.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) `v22.1` olarak güncellendi.
- Derleme ve NSIS paketleme motoru (`build/dist.js`) `NeptuneMusicV22.1.exe` çıktısı verecek şekilde senkronize edildi.

---

## v22.0 (22.0.0) — 2026-10-19

### Eklenenler
- **Bozulma ve Sonsuz Bug Kalkanı (`SafeStore`):** Uygulama verilerinin (`settings.json`, `library.json`, `playlists.json`) elektrik kesintisi, sistem kilitlenmesi veya disk yazım hatalarında yarım kalmasını önleyen otomatik yedekli (`.bak`), kendini onaran ve bozuk dosyayı güvenle arşivleyen `safeStore.js` kalkanı eklendi.
- **Sağlam Video Sıkıştırma ve 250 MB Sınırı (`videoCompressor.js`):** İndirilen arka plan videolarını FFmpeg ile H.264 / CRF 26 ile yüksek verimlilikle sıkıştıran, gereksiz ses kanalını kaldırıp performansı artıran ve dosya boyutunu sıkıştırılmış haliyle en fazla 250 MB sınırında tutan video sıkıştırma motoru eklendi; video önbelleği için LRU temizliği getirildi.
- **Web Audio Donanım ve Cihaz Değişim Kalkanı:** Kulaklık/hoparlör takılıp çıkarıldığında (`devicechange`) veya uyku modundan çıkıldığında Web Audio DSP grafiğinin askıda kalmasını önleyen otomatik uyandırma (`resume`) sistemi entegre edildi.

### Değiştirilenler / Düzeltilenler
- **Gereksiz Dosyaların ve QR Kod Modülünün Temizlenmesi:** Mobilden tamamen çekilme kararı doğrultusunda Paylaşım Merkezi altındaki QR kod üretimi, DOM kartı, stiller ve 15 GB'lık eski derleme kalıntıları tamamen temizlendi.
- Taban sürüm numaralandırması büyük güncelleme kuralına uygun olarak `22.0.0` (`v22.0`) olarak güncellendi.
- Kenar çubuğu sürüm rozeti (`#sidebar-app-version`) `v22.0` olarak senkronize edildi.
- Kurulum paketleme motoru (`build/dist.js`) ve NSIS derleyicisi `NeptuneMusicV22.0.exe` çıktısı verecek şekilde senkronize edildi.

---

## v21.1 (21.1.0) — 2026-10-18

### Eklenenler
- **Kenar Çubuğu Saydam Sürüm Göstergesi:** Programın en solunda yer alan kenar çubuğunda (sidebar) Kulak Süresi butonunun hemen altında çok hafif saydam (`opacity: 0.35`) bir şekilde `v21.1` sürüm bilgisini gösteren `#sidebar-app-version` bileşeni eklendi.
- **Dinamik Sürüm IPC Entegrasyonu:** `main.js` içine `app:getVersion` IPC işleyicisi ve `preload.js` içine `window.neptune.getAppVersion()` köprüsü eklenerek uygulamanın çalışma anındaki sürüm bilgisiyle arayüzün her zaman %100 senkronize olması sağlandı.
- **Arka Plan Videolarını Otomatik İndirmeyi Kapatma Seçeneği:** Ayarlar > Görünüm altındaki Şarkı Video Arka Planı paneline parçalar eklenirken veya çalınırken arka planda YouTube'dan video indirilmesini kapatabilen `trackVideoAutoDownload` ayarı eklendi.
- **Videodan Videoya Geçişi Kapatma Seçeneği:** Şarkı değiştikçe arka plandaki videonun sürekli değişmesini kapatarak kullanıcının seçtiği varsayılan döngü arka plan videosu veya resminin sabit kalmasını sağlayan `trackVideoAutoSwitch` ayarı eklendi.
- **Çok Dilli Sözlük Eşitliği:** `tr`, `en`, `hu` (Macarca) ve `ru` (Rusça) dillerine tüm yeni özelliklerin anahtarları el çevirisiyle eksiksiz eklendi.

### Değiştirilenler / Düzeltilenler
- Taban sürüm numaralandırması `21.1.0` (`v21.1`) olarak güncellendi.
- Kurulum paketleme motoru (`build/dist.js`) ve NSIS derleyicisi `NeptuneMusicV21.1.exe` çıktısı verecek şekilde senkronize edildi.

---

### Eklenenler
- **Yeniden Başlatmasız Anında Aktif/Pasif Yaşam Döngüsü:** Eklentiler pasife alındığında enjekte ettikleri tüm stilleri (CSS), dinledikleri olayları ve arayüze ekledikleri DOM öğelerini anında temizleyen; tekrar aktife alındığında ise `listPlugins` üzerinden betik ve stil içeriklerini doğrudan yükleyip çalan şarkıyla anında senkronize olarak uygulamayı yeniden başlatmaya gerek kalmadan çalışan yaşam döngüsü motoru (`dist/renderer/assets/plugin-engine.js`) geliştirildi.
- **Opsiyonel Yapımcı (Author) Desteği:** Eklenti manifestinde (`plugin.json`) `author` alanı tamamen opsiyonel hale getirildi; yalnızca yapımcı belirtilmişse arayüzde gösterilir, belirtilmemişse gizlenir.
- **Eklenti Ayarları Arayüzü ve Modalı (Plugin Settings Modal):** Eklentilerin `plugin.json` içerisinde tanımlayabileceği ayar şemaları (`settings`: `boolean`, `select`, `range`, `text`) için Ayarlar > Ekstra Özellikler ekranında dinamik "Ayarlar" butonu ve koyu cam efektli yapılandırma modalı (`#plugin-settings-modal`) eklendi.
- **Canlı Eklenti Ayar Senkronizasyonu (`context.getSettings` & `context.onSettingsChange`):** Kullanıcı arayüzden eklenti ayarlarını değiştirdiğinde arka plandaki eklentiye anında bildirim gönderilerek yeniden başlatmaya gerek kalmadan canlı ayar güncellemesi sağlandı.
- **Sessizlik Kesici Eklentisi (`silence-trimmer` — Yapımcı: `XaeonN`):** Web Audio API frekans enerjisi (`getByteFrequencyData`) ve tepe genlik (`getByteTimeDomainData`) hibrit algılama mimarisiyle yeniden kodlandı. HTML5 audio arabellekleme gecikmelerine karşı bekleme/kilit (seek cooldown) mekanizması eklenerek şarkıların başındaki ve sonundaki boşlukların hatasız kesilmesi sağlandı; arayüz üzerinden intro atlama, outro kesme, hassasiyet ve süre ayarları seçilebilir hale getirildi.
- **Güvenlik ve Sandbox Sızma Testi Eklentisi (`sandbox-escape-test`):** Varsayılan olarak kapalı gelen; Windows PowerShell, Python alt süreçleri, Node.js (`child_process`, `fs`, `process.binding`), Medya Sandbox ve Paylaşım Merkezi protokollerini zorlayarak uygulamanın güvenlik duvarlarını test eden sızma testi eklentisi eklendi.
- **Güvenlik ve Paylaşım Merkezi Kalkanı (Security Protocols & Share Center Shielding):** Eklentilerin `mediaSandbox`, `preload`, `child_process`, ham dosya erişimi, `__proto__` prototip kirlenmesi ve `window.neptune.shareCenter*` metodlarına müdahale etmesi dondurulmuş nesneler ve `Object.defineProperty` ile kesin olarak engellendi.
- **15 Saniyelik Kırmızı Güvenlik Uyarısı ve Onay/Reddetme Ekranı:** Yüksek riskli bir eklenti aktifleştirilmeye çalışıldığında tüm ekranı kaplayan koyu kırmızı güvenlik uyarısı modalı (`#plugin-security-alert-modal`) devreye girer. "Onayla" butonu 15 saniyelik geri sayım boyunca kilitlidir; "Hemen Reddet ve Engelle" butonu ise 0. saniyeden itibaren her an tıklanabilir.
- **Yenilenen Birim Test Paketi (`tests/plugin-system.test.js`, `tests/audio-output.test.js`):** Eklenti ayarları, dinamik ayar formu, kapatıp açınca anında çalışma, güvenlik kalkanları, Web Audio `setSinkId` donanım yönlendirmesi, crossfade ve tam spektrum görselleştirici testleriyle toplam test sayısı 147'ye ulaştı.

### Değiştirilenler / Düzeltilenler
- **Web Audio Akıllı Crossfade ve Geçiş Düzeltmesi (`smart-audio-engine.js`):** `fadeAudioNode` fonksiyonunun mevcut olmayan `window.__neptuneAudioContext` yerine gerçek Web Audio bağlamı (`window.__neptuneAudioCtx`) ve master kazanç düğümüne (`gainNode` / `preMasterNode`) bağlanması sağlandı; şarkı geçişlerinde pürüzsüz crossfade ve mikro-fade fonksiyonları çalışır duruma getirildi.
- **Sessizlik Kesici ve Çekişme Önleme (Deconfliction):** `smart-audio-engine.js` içerisindeki eski intro ve kuyruk sessizlik atlama döngüsü, `Sessizlik Kesici` (`silence-trimmer`) eklentisi etkinken otomatik olarak devreden çıkarıldı. Böylece iki mekanizmanın aynı anda `audio.currentTime` değerini değiştirmeye çalışması ve seste takılma/titreme oluşturması kesin olarak engellendi.
- **Donanım Ses Çıkış Yönlendirmesi (`audio-output.js`):** Web Audio grafiği (`createMediaElementSource`) üzerinden yürütülen oynatmada yalnızca HTML5 `<audio>` elementine `setSinkId` uygulanması nedeniyle harici kulaklık/hoparlör seçiminin fiziksel olarak değişmemesi sorunu, `window.__neptuneAudioCtx.setSinkId` çağrısı entegre edilerek çözüldü.
- **Canlı Spektrum Görselleştirici Tiz Kesilmesi Düzeltmesi (`audio-visualizer.js`):** Görselleştirici arabellek boyutu 64'ten 128'e (`analyser.frequencyBinCount`) yükseltildi; 36 spektrum çubuğu 0–22 kHz frekans aralığına logaritmik olarak haritalanarak vokallerin üst harmonikleri ve tizlerin kaybolması önlendi.
- `Sessizlik Kesici` eklentisindeki hızlı atlama döngüsü ve ses arabellek senkronizasyon hatası giderildi; şarkının başlangıç vuruşunu kesmeyecek akıllı geri sarma payı eklendi.
- Eklenti ayarlarını arayüzden kaydedip kalıcı hale getiren IPC köprüleri (`plugins:getSettings`, `plugins:setSettings`) kuruldu.
- Bir eklentiyi kapattıktan sonra tekrar açınca uygulamayı yeniden başlatmadan çalışmamasına neden olan `listPlugins()` içerisindeki eksik `scriptContent` / `styleContent` aktarımı ve kapsam (scope) sorunu tamamen düzeltildi.
- Eski başlangıç eklentileri (`bpm-counter` ve `neon-visualizer`) kaldırılarak diskten ve yapılandırmadan otomatik temizlenmesi sağlandı.

---

## v19.8 (19.8.0) — 2026-10-16

### Eklenenler
- **Şarkı Bitimine 8 Saniye Kala Sonraki Şarkı Ön Kontrolü (Fast SSD-Friendly Next Track Verifier):** Bir şarkının bitmesine 8 saniye kala (`duration - currentTime <= 8`) sıradaki sonraki şarkının diskte mevcut olup olmadığını kontrol eden, tamamen asenkron, sıfır gecikmeli ve SSD dostu ön doğrulama altyapısı (`src/lib/fastTrackVerifier.js`) eklendi.
- **RAM Önbellekli (TTL) Hafif Varlık Denetimi:** Her şarkı geçişinde yalnızca tek bir kez çalışan, 30 saniyelik bellek içi önbellek kullanan ve disk I/O yıpranmasını önleyen `F_OK` sistem çağrısı mekanizması geliştirildi.
- **Silinmiş Şarkıları Otomatik Atlama ve Kuyruk Temizleme:** Diskte veya kütüphanede silinmiş parçalar 8 saniye öncesinden tespit edilerek aktif çalma kuyruğundan (`k`) sessizce çıkarılır ve sonraki geçerli parçaya pürüzsüz geçiş sağlanır.
- **Streaming ve Uzak Kaynak Koruma:** YouTube veya web akış URL'leri için disk denetimi tamamen baypas edilerek gereksiz I/O engellendi.
- **Preload ve IPC Ön Doğrulama Köprüleri:** `window.neptune.fastCheckExists`, `window.neptune.verifyNextTrack` ve `window.neptune.notifyDeletedTrack` fonksiyonları `preload.js` ve `main.js` üzerine entegre edildi.
- **Yeni Birim Test Paketi (`tests/fast-track-verifier.test.js`):** RAM önbellek doğrulaması, silinmiş dosya tespiti, önbellek geçersiz kılma, streaming koruması, 8D fallback ve 8 saniye kala tetikleyici entegrasyonunu denetleyen 5 yeni test eklendi (toplam 137 test).

### Değiştirilenler / Düzeltilenler
- Silinen şarkıların çalma kuyruğunda kalarak geçiş anında oynatıcıyı kilitlemesi, hata fırlatması ve arka planda gereksiz disk araması yapması sorunu giderildi.
- `media-playback-recovery.js` içerisine silinmiş/bulunamayan dosya tespit edildiğinde otomatik olarak sıradaki şarkıya geçiş yapma desteği eklendi.
- `smart-audio-engine.js` ve `main-BO-Tg4de.js` motorları 8 saniye kala koordineli kontrol yapacak şekilde senkronize edildi.

---

## v19.7 (19.7.0) — 2026-10-15

### Eklenenler
- **Modüler Eklenti Mimarisi (Neptune Plugin System):** Neptune Music içerisine özel temalar, görselleştiriciler, DSP ses filtreleri ve üçüncü taraf eklentiler kurabilmeyi sağlayan modüler eklenti altyapısı (`src/lib/plugins.js`) eklendi.
- **Güvenli Eklenti Denetimi ve İzolasyon:** Eklenti paketleri kurulurken `plugin.json` manifest doğrulaması, dizin geçişi (path traversal) engellemesi ve çalıştırılabilir zararlı uzantıların (`.exe`, `.bat`, `.cmd`, `.ps1`, `.dll` vb.) taranarak derhal engellenmesi sağlandı.
- **İstemci Eklenti Motoru & SDK (`window.NeptunePluginAPI`):** Eklentilerin oynatıcı olaylarını dinleyebileceği (`track:start`, `track:pause`, `track:timeupdate`, `track:end`), özel CSS stilleri enjekte edebileceği (`addCustomStyle`, `removeCustomStyle`) ve arayüz bildirimleri üretebileceği tam özellikli SDK (`dist/renderer/assets/plugin-engine.js`) eklendi.
- **Hazır Başlangıç Eklentileri (Bundled Plugins):**
  - **Canlı BPM & Ritim Sayacı (`bpm-counter`):** Parçanın temposunu analiz edip oynatıcı çubuğunda anlık vuruş göstergesi sunan araç eklentisi.
  - **Neon Dalga Görselleştiricisi (`neon-visualizer`):** Spektrum ekolayzerine ve tempo dalgalarına parlak siberpunk neon efektleri ekleyen tema eklentisi.
- **Ayarlar Paneli Eklenti Yöneticisi Kartı:** `Ayarlar > Ekstra Özellikler` paneline eklenen arayüz kartı ile kurulu eklentileri tek tıkla açıp kapama, kaldırma, klasörden yeni eklenti yükleme ve eklenti klasörünü doğrudan Windows Gezgini'nde açma imkanı sağlandı.
- **Preload ve IPC Eklenti Köprüsü:** `window.neptune` üzerinden `listPlugins`, `getEnabledPlugins`, `installPlugin`, `uninstallPlugin`, `togglePlugin` ve `openPluginsFolder` güvenli yöntemleri kullanıma açıldı.
- **Yeni Birim Testleri (`tests/plugin-system.test.js`):** Eklenti manifest doğrulaması, zararlı dosya engelleme, kurulum/listeleme/kaldırma yaşam döngüsü ve NeptunePluginAPI olay köprüsünü denetleyen testler eklendi; toplam test sayısı 132'ye çıkarıldı.

### Değiştirilenler / Düzeltilenler
- **Sürüm Tabanı ve Politikası:** Taban sürüm v19.7 (19.7.0) seviyesine yükseltildi; `package.json`, NSIS derleme hedefi (`NeptuneMusicV19.7.exe`), `README.md` rozeti ve API belgeleri güncellendi.
- **Açılışta Eklenti Hazırlığı:** Uygulama açılışında varsayılan eklenti klasörünün otomatik oluşturulması ve başlangıç eklentilerinin hazır edilmesi sağlandı.

---

## v19.6 (19.6.0) — 2026-10-14

### Eklenenler
- **Ayarlanabilir Çapraz Geçiş (Crossfade 0-12s):** Şarkı biterken sonrakine yumuşak ses yükselmesi (fade-in) ve sönümlenmeyle (fade-out) kesintisiz geçiş sağlayan Web Audio tabanlı crossfade motoru eklendi; parça atlamalarında oluşan hoparlör pıtırtılarını önleyen mikro-fade koruması entegre edildi.
- **Akıllı ve Dengeli Karışık Çalma (Smart Balanced Shuffle):** Sanatçı parçalarını akıllı gruplayıp ardışık aynı sanatçı tekrarını önleyen Fisher-Yates tabanlı dengeli karışık çalma algoritması eklendi (`window.__neptuneBalancedShuffle`).
- **Gerçek Boşluksuz Çalma (True Gapless Playback):** Konsept ve canlı konser albümlerinde parçalar arasındaki boşlukları ve sessizlikleri sıfırlayarak tek parça gibi birleştiren gapless oynatma desteği eklendi.
- **Şarkı Sözleri Zaman Kaydırma (Lyrics Offset +/- 0.5s):** Farklı albüm ve klip sürümleri arasındaki senkron kaymalarını parça bazında milisaniye hassasiyetinde düzelten offset yöneticisi (`setTrackLyricsOffset`, `getTrackLyricsOffset`, `applyLyricsOffset`) eklendi.
- **Standart .LRC Dosyası Üretimi ve Dışa Aktarma:** Senkronize şarkı sözlerini standart `[mm:ss.xx]` zaman etiketli `.lrc` dosyası olarak biçimlendirip yerel diske kaydeden dışa aktarma motoru (`formatToLrc`, `exportLrcFile`) eklendi.
- **Evrensel M3U / M3U8 Çalma Listesi İçe ve Dışa Aktarma:** Çalma listelerini diğer müzik çalarlar (VLC, Winamp, Foobar2000 vb.) ile tam uyumlu standart `.m3u8` formatında dışa aktarma (`exportToM3U8`) ve mevcut M3U8 dosyalarını otomatik ayrıştırıp listeye dönüştürme (`parseM3U8Content`, `importFromM3U8`) desteği eklendi.
- **Fiziksel ID3v2 / Vorbis Meta Veri Yazıcı (Tag Editor):** Kütüphanedeki şarkı başlığı, sanatçı ve albüm düzenlemelerini ffmpeg üzerinden ses kalitesinde kayıp olmadan (`-c copy`) doğrudan `.mp3`, `.flac`, `.m4a` ve `.opus` dosyalarının içine kalıcı olarak yazan fiziksel etiket düzenleyici (`writePhysicalMetadata`, `updateTrackTags`) eklendi.
- **İndirme Formatı ve Kalite Seçimi:** Ayarlar paneline ve indirme motoruna `downloadQuality` parametresi (`best`, `320k`, `256k`, `192k`, `128k`, `lossless`) eklendi; kullanıcının yüksek kalite veya depolama tasarrufu tercihlerine uygun kodlama desteği sağlandı.
- **Kapsamlı Birim Testleri (`core-features-v19-6.test.js`):** 4 yeni çekirdek kategoriyi (Crossfade, Balanced Shuffle, Lyrics Offset & LRC Export, M3U8 Import/Export, Tag Editor & Quality Settings) test eden birim testleri dahil edildi; test takımı 128/128 başarıyla tamamlandı.

### Değiştirilenler / Düzeltilenler
- **Sürüm Tabanı ve Politikası:** Sürüm numarası v19.6 (19.6.0) seviyesine yükseltildi; `package.json`, NSIS derleme hedefi (`NeptuneMusicV19.6.exe`), `README.md` rozeti ve API rehberleri senkronize edildi.
- **Preload ve Güvenli IPC Köprüsü Genişletildi:** `window.neptune` üzerinden `setLyricsOffset`, `getLyricsOffset`, `exportLrcFile`, `exportPlaylistM3U8`, `importPlaylistM3U8` ve `writeTrackTags` güvenli çağrıları kullanıma açıldı.

---

## v19.5 (19.5.0) — 2026-10-14

### Eklenenler
- **Sistem Tepsisi & Arka Planda Bellek Tahliyesi (Working Set Trim):** Pencere simge durumuna küçültüldüğünde veya sistem tepsisine gizlendiğinde kullanılmayan Chromium oturum önbelleğini ve V8 çalışma kümesini işletim sistemine iade eden otomatik bellek tahliye mekanizması eklendi.
- **Arka Planda CPU/GPU Animasyon Dondurma (`.app-background-idle`):** Pencere arka plandayken veya simge durumundayken ambient aura, yanıp sönen tempo dalgaları ve canvas görselleştiricilerinin GPU/CPU döngülerini tamamen durduran güç tasarrufu modu eklendi.
- **Adaptif Sessizlik Denetleyici Zamanlayıcısı:** Şarkı gövdesinde CPU uyandırma sıklığını her 150 ms'den 500 ms'ye düşüren, yalnızca şarkı başı ve sonundaki kritik geçiş anlarında 150 ms'ye dönen adaptif zamanlayıcı mimarisi uygulandı (%70 daha az zamanlayıcı uyandırması).
- **Web Audio Context Rölanti Askıya Alma (Suspend on Idle):** Şarkı 20 saniyeden uzun süre duraklatıldığında Web Audio API context'ini askıya alarak Windows ses sürücüsünün derin uyku moduna geçmesini sağlayan ve oynatma anında sıfır gecikmeyle uyanan enerji koruyucusu eklendi.
- **Arama Motoru Token Memoization & Hızlı Eşleştirme:** Kütüphanede arama yaparken binlerce şarkı üzerinde her tuş vuruşunda tekrarlanan metin küçük harf ve Unicode normalizasyonunu tek seferlik önbelleğe alan `fuzzyMatchFast` ve `_searchNormalized` motoru eklendi.
- **Bellek İçi Kütüphane Önbelleği (`cachedTracks`):** `library.getAll()` çağrılarında diske gidip JSON ayrıştırma maliyeti ortadan kaldırılarak kütüphanenin RAM üzerinde anlık okunması sağlandı.
- **Sözler için Sınırlı LRU Önbelleği (Least Recently Used):** Şarkı sözleri önbelleği sınırsız bellek büyümesini önlemek amacıyla 120 parçalık LRU tahliye politikasıyla sınırlandırıldı.
- **Kesintisiz Geçiş İçin Ön Tamponlama Sinyali (`neptune:prebuffer-next`):** Şarkı bitimine 8 saniye kala sıradaki parçanın ses verisini hazır hale getiren ön tamponlama mekanizması eklendi.
- **Kapak Resmi ve DOM Kart İzolasyonu (`content-visibility: auto`):** Ekranda görünmeyen şarkı ve çalma listesi kartlarının DOM çizim ve bellek maliyetini Chromium motoru düzeyinde izole eden CSS optimizasyonu uygulandı.
- **Yeni Birim Testleri:** Bellek tahliyesi, arka plan animasyon dondurma, adaptif zamanlayıcı, LRU önbellek ve ön tamponlama akışını doğrulayan otomatik test paketi dahil edildi; toplam test sayısı 124'e çıkarıldı.

### Değiştirilenler / Düzeltilenler
- **Sürüm Standardı ve Politikası:** v19.5 taban sürümüne geçildi; `package.json`, NSIS derleme hedefi (`NeptuneMusicV19.5.exe`), `README.md` ve API kılavuzları senkronize edildi.
- **IPC Sıfır-Kopya İyileştirmesi (`track-video-background.js`):** Şarkı her değiştiğinde tüm kütüphaneyi IPC üzerinden klonlayan `getLibrary()` ve `getPlaylists()` çağrıları yerine bellekteki mevcut parça referansı (`window.__neptuneCurrentTrack`) önceliklendirilerek gereksiz IPC serileştirme trafiği tamamen engellendi.

---

## v19.4 (19.4.0) — 2026-10-14

### Eklenenler
- **Donanım Destekli Dinamik Ses Dengeleme (Real-Time Loudness Normalization):** Farklı kaynaklardan (YouTube, yerel flac/mp3, eski kayıtlar) gelen şarkılar arasındaki ani ses patlamalarını ve hacim farklarını otomatik olarak dengeleyen `DynamicsCompressorNode` tabanlı gerçek zamanlı ses normalizasyonu eklendi.
- **Tıklamasız Çapraz Geçişli Kompresör Bypass Mimarisi:** Ses dengeleme açılıp kapatılırken `setTargetAtTime` zaman sabitiyle çalışan ve patlama/çıtırtı (click-free) yapmayan yumuşak kazanç geçişi (`compressorMakeupGain` +2.6dB ve `compressorBypassGain`) uygulandı.
- **Çift Gecikmeli Bağımsız Perde Değiştirici (Real-Time Pitch Shifter):** Şarkının hızını (tempo) değiştirmeden perdeyi -12 ile +12 yarım ton (semitone) aralığında bağımsız ayarlayan, Hann pencereli ve çift gecikmeli modülasyon motoru eklendi.
- **Ses Menüsü ve Ayarlar Paneli Entegrasyonu:** Audio FX açılır menüsüne canlı perde kontrolü (stepper butonları, slider, preset butonları) ve ses dengeleme kartı eklendi; ayrıca `Ayarlar > Şarkı Geçişi` paneliyle çift yönlü senkronize çalışan ayar anahtarı sağlandı.
- **Gelişmiş Audio FX API Genişletmesi:** `window.__neptuneAudioFx` nesnesi üzerine `setPitchSemitones`, `getPitchSemitones`, `setLoudnessNormalization`, `getLoudnessNormalization` ve `getCompressorNode` metodları eklendi.
- **Yeni Birim Testleri:** Kompresör düğümleri, perde kaydırıcı algoritmik tamponları, CSS sınıfları ve ayar kalıcılığı için otomatik test senaryoları eklendi; test sayısı 123'e yükseltildi.

### Değiştirilenler / Düzeltilenler
- **Sürüm Standardı ve Politikası:** v19.4 taban sürümüne geçildi; `package.json`, NSIS derleme hedefi (`NeptuneMusicV19.4.exe`), `README.md` ve API kılavuzları senkronize edildi.
- **Audio FX Sıfırlama Davranışı:** "FX Ayarlarını Sıfırla" butonuna basıldığında perde (0 st) ve ses dengelemenin de fabrika varsayılanlarına güvenle dönmesi sağlandı.
- **Ayarlar Deposu Genişletmesi (`src/lib/settings.js`):** `audioFxCustom.pitchSemitones` varsayılan değeri (0) ve `loudnessNormalization` anahtarı kalıcı mağazaya kaydedilip okunan alanlar arasına eklendi.

---

## v19.3 (19.3.0) — 2026-10-12

### Eklenenler
- **Sürüm Standardı ve Politikası:** v19.3 taban sürümüne geçildi; büyük güncellemeler için `+v1`, küçük güncellemeler için `+v0.1` artış kuralı belirlendi.
- **Otomatik Bootstrap ve Doğrulama Mekanizması (`scripts/bootstrap.js`):** npm 11 lifecycle script engellemelerini (`--ignore-scripts`) aşarak Electron, ffmpeg ve yt-dlp ikili dosyalarını ve py/pip ortamını SHA-256 bütünlüğüyle denetleyip hazırlayan mekanizma eklendi (`npm run bootstrap` ve `postinstall`).
- **OBS ve Harici Yayıncı Uç Noktaları (`/api/overlay/state`, `/api/overlay/now-playing`):** OBS Studio canlı yayın katmanı için yalnızca yayında görünen genel alanları (şarkı adı, sanatçı, süre, kapak resmi) döndüren, yerel dosya yolu ve hassas sistem bilgilerini dışarıya sızdırmayan iki güvenli uç nokta eklendi.
- **Yerelleştirilmiş Piksel Fontu (`dist/renderer/assets/fonts/PressStart2P-Regular.ttf`):** CSP `style-src 'self'` kuralına takılan uzak Google Fonts `@import` bağımlılığı kaldırılarak OFL 1.1 lisanslı 22 KB'lık piksel font yerel depoya dahil edildi.
- **Tam Hukuki Sorumluluk Reddi ve Muafiyet Sözleşmesi (`DISCLAIMER.md`):** Uygulama arayüzü, README ve yasal belgelere geliştiriciyi telif hakkı, üçüncü taraf platform hizmet şartları (ToS) ve son kullanıcı eylemlerinden 100% muaf tutan kapsamlı tazminat ve sorumluluk reddi şartları eklendi.
- **Bütünlük Koruması (`.gitattributes`):** `vendor/` ve Python araç setinin Windows CRLF satır sonu dönüşümleriyle bozulmasını engelleyen ikili ve LF koruma kuralları eklendi.
- **Kapsamlı Birim Test Paketi (`tests/`):** API port engellerini, güvenli dosya yolu denetimlerini, yetkisiz veri maskelemeyi ve OBS katmanını kapsayan 122 otomatik test doğrulandı.

### Değiştirilenler / Düzeltilenler
- **Varsayılan API Portu Değişikliği (143 -> 1437):** Chromium tabanlı tarayıcılarda güvenlik gereği engellenen (IMAP2 / `net::ERR_UNSAFE_PORT`) 143 portu terk edilerek varsayılan port `1437`'ye çekildi.
- **Yasaklı Port Koruması (`CHROMIUM_RESTRICTED_PORTS`):** Ayarlar ekranında Chromium tarafından engellenen portların seçilmesi engellendi.
- **API Dosya Yolu Güvenlik Kalkanı (`assertSafeOutputPath`):** Derleyici ve dışa aktarma uç noktalarında Windows Başlangıç (`Startup`), `System32`, `C:\Windows`, `Program Files` ve kök dizinlere izinsiz yazma girişimleri HTTP 403 ile engellendi.
- **Yetkisiz İstek Bilgi Gizleme:** Erişim anahtarı gönderilmeyen istemcilerde `/api/now-playing` uç noktasından yerel sistem dosya yolları (`filePath`) temizlenerek sistem bilgi ifşası önlendi.
- **Derleme Çıktı Standardı (`build/dist.js`):** Derleme betiği `package.json` sürümüne bağlanarak `NeptuneMusicV19.3.exe` kurulum paketi üretecek şekilde güncellendi.
- **Veri Göçü Güvencesi (`main.js`):** Sürüm geçişlerindeki kullanıcı veri depoları yedeklemesi dinamik olarak mevcut uygulama sürümüne (`app.getVersion()`) bağlandı.
- **Geliştirici Dokümantasyonu:** `API.md` ve `NEPTUNE_API_VIBE_CODER_GUIDE.txt` dosyalarındaki port, sürüm ve uç nokta referansları v19.3 standardına göre güncellendi.

---

## 1.3.0-beta.40

- Android telefondan PC kütüphanesini ve çalma listelerini Bluetooth ile eşitleme eklendi.
- Seçilen PC şarkıları 32 KB onaylı parçalarla aktarılıyor; dosya aktarım sonunda SHA-256 ile doğrulanıyor.
- Eşitlenmiş PC şarkıları Android kütüphanesinde ve PC çalma listelerinde kullanılabiliyor.
- Eşitlenmiş PC şarkılarının söz tanıma ve çevirisi telefondaki AI modeli yerine bağlı PC'de çalıştırılabiliyor.
- APK sürümü 0.3.0 / versionCode 3 olarak yükseltildi.
- Android eşitleme ekranında yalnızca Bluetooth'un bu sürümde çalıştığı; aynı ağ aktarımının henüz eklenmediği açıkça belirtiliyor.

## 1.3.0-beta.39

- Bluetooth COM bağlantı hataları ham sistem metni yerine Türkçe, düzeltici önerilerle gösteriliyor.

## 1.3.0-beta.38

- Android APK'sına Windows Neptune Music oynatıcısını Bluetooth Classic üzerinden yönetme eklendi.
- Windows masaüstüne SPP giden COM portu seçimi, bağlantı durumu ve şarkı bilgisi penceresi eklendi.
- Bluetooth protokolü yalnızca oynatma/ses komutlarını kabul ediyor; çalma listesi, dosya ve AI işlemlerine erişmiyor.

## 1.3.0-beta.34

- Çalma kuyruğuna sıradaki/sona ekleme, taşıma, çıkarma ve yeniden açınca geri yükleme eklendi.
- Spotify/YouTube listesini farkları görerek eşitleme, isteğe bağlı kaldırma ve eski Spotify listeleriyle uyumluluk eklendi.
- Yerel müzik klasörü izleme ve öneriler için şarkı/sanatçı geri bildirimi eklendi.
- Sabitlenen listeler için çevrimdışı durum, eksik sesleri onarma ve yumuşak depolama sınırı eklendi.
- Ses çıkışı seçimi, codec/bitrate bilgisi ve kaynak-kalite açıklaması eklendi.
- Karaoke kelime zamanlaması taslağı, düzenleme ve kelime vurgulama eklendi.
- Yarıda kesilen indirmeleri geri alma ve tamamlanan ses dosyasını hızlı doğrulama eklendi.

## 1.3.0-beta.33

- Yerel API'ye birleşik arama, depolama bilgisi, indirme kontrolü, şarkı bilgisi düzenleme, liste sıralama, geçmiş ve akıllı liste kuralları eklendi.
- Kütüphane, çalma listesi ve geçmiş sonuçları için isteğe bağlı filtreleme ve sayfalama eklendi.
- Tarayıcı kaynakları ve Host başlıkları sınırlandı; hatalı istekler daha uygun HTTP kodlarıyla yanıtlanıyor.
- Ses akışında son bayt aralığı ve geçersiz `Range` istekleri düzeltildi.

## 1.3.0-beta.32

- Öneri sonuçları ve eşzamanlı aramalar cache edilerek tekrar yüklemeler hızlandırıldı.
- Çalma listesi içe aktarımları iki paralel işe sınırlandı ve özgün şarkı sırası korunuyor.
- YouTube ve medya yardımcı isteklerinde HTTPS sertifika doğrulaması yeniden etkin.
- Arka plan videosu dosya seçimi ana süreci senkron disk taramasıyla bloke etmiyor.
- Klavye odağı ve hareket azaltma erişilebilirliği iyileştirildi.
- Test kapsamı genişletildi.

## 1.3.0-beta.31

- Yedek geri yükleme bütünlüğü, kayıp medya kayıtlarının korunması ve Neptune dosyalarının güvenli silinmesi iyileştirildi.
- Büyük yerel ses dosyalarının eklenmesi asenkron yapıldı.
