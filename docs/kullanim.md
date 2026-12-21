# Clipboard Studio kullanım kılavuzu

[Başlangıç](../README.md) · [Ayarlar](ayarlar.png) · [Kompakt panel](kompakt.png) · [Düzenleyici](duzenleyici.png) · [Renk önizlemesi](renk.png)

**Geçmiş varsayılan olarak bellekte tutulur.** Uygulamadan çıktığınızda sabit kartlar ve adlandırılmış panolar da silinir. Kalıcı geçmiş için **Ayarlar → Diske kaydet** seçeneğini açabilirsiniz. Yerel arşiv ve yedekler şifrelenmez.

## İlk kullanım

Varsayılan panel kısayolu **⌃V (Control + V)**. Windows tuşu Control olarak eşlenmiş bir klavyede **Win + V** ile açılır. Bu kısayolu başka bir uygulamada kullanıyorsanız **Ayarlar → Panel kısayolu** bölümünden değiştirebilirsiniz. **⌘V** olağan yapıştırma işlevini korur.

1. **Clipboard Studio** uygulamasını açın. Uygulama Dock’ta değil, menü çubuğunda durur. Oradaki pano simgesine tıklayarak veya **⌃V** ile paneli açıp kapatabilirsiniz. Simgeye sağ tıklayınca uygulama menüsü açılır.
2. Bir uygulamada **⌘C** ile yeni bir metin kopyalayın. Clipboard Studio açılırken panoda bulunan eski içeriği almaz. Kart görünmezse **Ayarlar → Pano ve yapıştırma → macOS izinleri** üzerinden macOS iznini kontrol edin. Erişim için her seferinde onay isteyen veya erişimi engelleyen ayarlarda arka planda kayıt yapılmaz.
3. İmleci metni yapıştırmak istediğiniz yere koyun. **⌃V** ile geçmişi açıp kartın gövdesine **bir kez tıklayın**. İzinler açıksa panel kapanır ve kart önceki uygulamaya yapıştırılır. Klavyeyle seçim için **← →** ve **↩** kullanın. Yalnızca kopyalamak için **⌘C** kullanın.

### macOS izinleri

Pano okuma ve tek tıkla yapıştırma ayrı izinlerdir. Yalnızca güvendiğiniz derlemelere gerekli erişimi verin. Uygulamanın konumu veya imzası değiştiğinde macOS yeniden onay isteyebilir.

- **Pano geçmişi** için macOS’te diğer uygulamalardan yapıştırmaya her zaman izin verin. İlk programlı okuma isteğinden sonra uygulama sistem ayarlarında görünür.
- **Tek tıkla yapıştır** yeni kurulumlarda açıktır. macOS 27.3’te **Sistem Ayarları → Gizlilik ve Güvenlik → Sistem ve Uygulama Korumasını Geçersiz Kılma** bölümünden **+ → Uygulama Seç** ile kullandığınız `Clipboard Studio.app` paketini seçin. Yalnızca kullanacağınız hedeflere izin verebilirsiniz. Tüm uygulamaları seçmek Mac’teki verilere erişim ve denetim için geniş yetki verir. [Apple’ın macOS 27.3 açıklaması](https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes)
- Eski macOS sürümlerinde yetki **Erişilebilirlik** altında bulunur. İzin verildikten sonra düğme hâlâ **Kopyala** gösteriyorsa Clipboard Studio’yu yeniden açmak gerekebilir. Çıkmadan önce bellekteki önemli kayıtları saklayın.
- Uygulama kartı panoya yazar. Hedef uygulama hâlâ ön plandaysa, izin geçerliyse ve pano değişmediyse yalnızca o uygulamaya **⌘V** gönderir. İzin yoksa seçim panoda kalır. Yeni verilen izin, eski seçimi kendiliğinden yapıştırmaz.

## Kartlarla çalışma

**Tek tıkla yapıştır** kapalıyken bir karta tıklayarak seçin, çift tıklayarak kopyalayın. Fare tekerleğiyle veya izleme dörtgeniyle kartlar arasında ilerleyin. Sağ tık, **⌃** ile tıklama veya **…** düğmesi kart işlemlerini açar. Destekleyen bir uygulamaya tek bir kartı sürükleyebilirsiniz. Sürükleme sistem panosunu değiştirmez.

Kart menüsündeki **Dosya olarak kaydet…** komutu metni `.txt`, görseli kopyalandığı PNG veya TIFF biçiminde seçtiğiniz konuma yazar. Kart geçmişte kalır. Dosya şifrelenmez.

Panelin üst kenarını aşağı sürükleyerek kompakt görünüme geçin. Yukarı sürükleyerek normal boyuta dönün.

**⌃V** sistem genelinde çalışır. Aşağıdaki kısayollar panel açıkken ve odak kartlardayken geçerlidir. Bir metin alanında standart metin düzenleme komutları önceliklidir.

| Tuş veya hareket | İşlev |
| --- | --- |
| ← → veya ↑ ↓ | Önceki veya sonraki kartı seçer. |
| ⌘↑ ve ⌘↓ | İlk veya son karta gider. |
| Page Up ve Page Down | Bir ekranlık kart grubu kadar ilerler veya geri gider. |
| ⌘← ve ⌘→ | Geçmiş, sabitler ve içerik türleri arasında geçiş yapar. |
| ⇧← ve ⇧→ veya ⇧ ile tıklama | Seçimi aralık halinde genişletir. |
| ⌘ ile tıklama veya ⌘A | Tek tek kart seçer veya listedeki tüm sonuçları seçer. Tekerlek veya izleme dörtgeniyle kaydırırken seçim korunur. |
| Boşluk | Önizlemeyi açar veya kapatır. Uygun tekil dosyalar macOS Hızlı Bakış ile gösterilir. |
| ↩ veya ⇧↩ | Seçimi kayıtlı biçiminde veya düz metin olarak kullanır. |
| ⌘1 … ⌘9 | Üzerinde ilgili numara görünen kartı kullanır. ⇧ ekleyerek düz metni seçebilirsiniz. |
| ⌘C | Arama alanında seçili metni, seçim yoksa kartları kopyalar. Hedef uygulamaya yapıştırmaz. |
| ⌘O | Bağlantıyı uygun uygulamada açar veya dosyaları Finder’da gösterir. |
| ⌘F veya yazmaya başlama | Aramayı başlatır. ⌘F’ye ikinci kez basınca filtreler açılır. Tab ile arama ve kartlar arasında geçiş yapabilirsiniz. |
| ⌘J | Uygulamaya göre önerilen sıralamayla kronolojik sıra arasında geçiş yapar. |
| ⌘N, ⌘E, ⌘R | Yeni metin oluşturur, metni düzenler veya karta ad verir. Düzenleyicide ⌘↩ veya ⌘S ile kaydedin. |
| ⇧⌘E | Seçtiğiniz metinleri, kodları ve bağlantıları seçim sırasıyla yeni bir taslakta birleştirir. |
| ⇧⌘↩ | Düzenleyicideki taslağı kaydetmeden kullanır. Orijinal kart ve yapıştırma sırası korunur. |
| ⌘P veya iğne simgesi | Sabitler veya sabitlemeyi kaldırır. Karma bir seçimde önce tümünü sabitler. Sabitlemeyi kaldırmak kartın pano üyeliğini de siler. Saklama sınırları nedeniyle kartlar hemen silinecekse önce onay ister. |
| ⇧⌘N | Seçimi mevcut veya yeni bir panoya sabitler. |
| ⌥⌘S | Yeni kopyaları sıraya eklemeye başlar veya eklemeyi bitirir. |
| ⇧⌘C | Arama alanındayken de seçilen kartları geçici yapıştırma sırasına ekler. |
| ⌫ veya Delete | Geçmişte seçili kartları siler. Çoklu silme için onay ister. Sıra görünümünde seçimi yalnızca sıradan çıkarır. |
| ⌘Z | Arama alanında yazdığınızı geri alır, ⇧⌘Z yineler. Geri alınacak yazı yoksa geçmişten silinen son seçimi 10 saniye içinde geri getirir. Kartlar, açıkça boşaltmadığınız sürece yapıştırma sırasına da döner. Süre ve kapasite sınırları geçerlidir. |
| ⌘T | Kaydı duraklatır veya sürdürür. Duraklatma sırasında kopyalanan son öğe atlanır. |
| Esc | Her basışta sırasıyla alt ekrandan döner, aramayı temizler, sıra veya pano görünümünden çıkar ve paneli kapatır. |
| ⌘, · ⌘W · ⌘Q | Sırasıyla ayarları açar, paneli kapatır veya uygulamadan çıkar. Türkçe klavyede ⌘Ö de ayarları açar. |

### Süreli duraklatma

Menü çubuğundaki simgeye sağ tıklayarak **5 dakika**, **15 dakika** veya **1 saat** seçin. Uygulama açıksa süre dolunca kayıt kendiliğinden sürer. Son özel kopya okunmaz. Bir mola sırasında uygulama yeniden başlatılırsa gizliliğiniz için kayıt duraklatılmış kalır. **⌘T** ile istediğiniz zaman devam edebilirsiniz.

Duraklatma yalnızca otomatik kaydı durdurur. Bu sırada da kendi yazdığınız metni kaydedebilir, bir görselden metin çıkarabilir ve yedek içe aktarabilirsiniz.

**Metin ve dosyalar.** Birden çok metin seçtiğinizde içerikler satır sonlarıyla birleştirilir. Dosyalarda düz metin seçeneği dosya yollarını verir. Farklı türleri birlikte yapıştırırken hangi öğelerin kabul edileceğini hedef uygulama belirler. Görseller için düz metin seçeneği yoktur.

Elektronik tablolar ve kelime işlemciler, kopyalanan metnin yanına bir resmini de ekleyebilir. Bu durumda kart resmi değil, biçimli metni saklar.

**Hızlı Bakış.** Tek bir yerel PDF, metin, resim, ses veya video dosyası için Boşluk ile önizlemeyi açın. Yalnızca desteklenen, okunabilen ve 64 MiB veya daha küçük dosyalar görüntülenir. Çoklu dosyalarda ve desteklenmeyen konumlarda yollar gösterilir. Uygulama, dosyayı kendisi çalıştırmaz.

### Metin, renk ve bağlantı araçları

Başka bir uygulamaya geçer, paneli kısayolla gizler, menü çubuğundan **Ayarlar**’ı açar veya sıradaki kartı yapıştırırsanız son metin taslağınız ve imleç konumunuz en fazla 10 dakika bellekte kalır. Geçmişe dönünce kaldığınız yerden devam edebilirsiniz. Asıl kart bu arada silinirse metin yeni bir kart olarak kaydedilir. Taslak diske yazılmaz. Kart adı, kilitli pano içeriği, 8 MiB üzerindeki metinler ve düzenleyicinin geri alma geçmişi saklanmaz. **Esc**, **⌘W** veya **Vazgeç** ile düzenlemeyi sonlandırırsanız taslak atılır.

- Düzenleyicide seçim varsa işlem o bölüme uygulanır. Seçim yoksa metnin tamamı kullanılır. Kırpma, Türkçe büyük ve küçük harf, tek satır, takip parametrelerini temizleme ve yinelenen satırları tekilleştirme seçenekleri bulunur. **⌘Z** ve **⇧⌘Z** ile geri alın ya da yineleyin.
- **Kaydet** metni değiştirdiğinizde düz metin olarak kaydeder. İçerik değişmezse HTML veya RTF biçimi korunur. **⌘R** ile yalnızca kartın adını değiştirebilirsiniz. Kart adı en fazla 120 karakterdir.
- **⇧⌘↩** taslağın düz metnini sistem panosuna yazar. Hedef izni varsa yapıştırır. Geçmişteki özgün metin aynı kalır. **Vazgeç** taslağı atar.
- **URL temizle** yaygın izleme parametrelerini ayıklar. YouTube ve Spotify bağlantılarının paylaşım kimliğini de kaldırır. Başlangıç ve bitişteki boşlukları ve satır sonlarını korur. Bilinen imza parametrelerini içeren bağlantıları değiştirmez. Her bağlantı biçimini tanıyamaz. Kaydetmeden önce sonucu kontrol edin.
- `#3AF` veya `#33AAFF` gibi renk kartlarında **Boşluk** ile büyük renk önizlemesi açılır. Kart menüsünden RGB ya da HEX biçimiyle yeni bir taslak oluşturabilirsiniz.

**Görseller.** Kart menüsündeki **Görseldeki metni çıkar** komutu Apple Vision ile bu Mac’te çalışır ve tanınan metni geçmişe ekler. Görsel metni ancak bu işlemden sonra aranabilir. **90° sağa döndür** karttaki görseli döndürülmüş PNG ile değiştirir. Bu işlemler tek kareli PNG ve TIFF görsellerinde, en fazla 24 milyon piksel ve kenar başına 16.384 piksel sınırıyla çalışır. Yüksek bit derinliğinde 96 MiB işleme tamponunu aşacak görseller reddedilir.

## Arama

Arama kutusunun sağındaki filtre menüsü son 10 kaynak uygulamayı, zaman seçeneklerini ve içerik türlerini gösterir. Aynı gruptan başka bir filtre seçtiğinizde mevcut koşul güncellenir. Arama, metni, dosya yolunu, kart adını ve kaynak uygulamayı tarar. `isik` yazarak `Işık` ifadesini bulabilirsiniz. Her olumlu terimin eşleşmesi gerekir. Bir terimin başına eksi eklemek o koşulla eşleşen kartları hariç tutar. `-42` ve `--help` aynen aranabilir. Sözcük grubunu birlikte aramak için çift tırnak kullanın.

| Örnek | Sonuç |
| --- | --- |
| `app:Safari tür:bağlantı son:7g` | Safari’den son yedi günde kopyalanan bağlantılar |
| `pano:"İş planı" ad:rapor` | İş planı panosunda adında rapor geçen kartlar |
| `tür:kod "fn main"` | Kod olarak sınıflandırılmış kartlarda tam ifade |
| `son:30dk`, `son:2sa`, `son:1hf` | Son yarım saat, iki saat veya bir hafta |
| `tasarım -app:Safari -"eski sürüm"` | Safari ve belirtilen ifadeyi dışarıda bırakan arama |
| `tür:renk`, `renk:#abc` | Renk kartları veya belirli rengin kısa ve uzun HEX yazımları |
| `tür:biçimli` | HTML veya RTF biçimi de bulunan metinler |
| `uzantı:pdf`, `uzantı:tar.gz` | Tek dosya veya gruptaki dosyalardan birinin uzantısı |
| `içerik:"gün sonu"` | Yalnızca içerikte veya dosya adresinde arama |
| `tarih:bugün`, `tarih:dün`, `tarih:2026-12-18` | Mac’in yerel saat dilimine göre gün eşleşmesi |

Tür filtresi `metin`, `bağlantı`, `kod`, `görsel`, `dosya`, `biçimli`, `renk` ve `sabit` değerlerini tanır. Bağlantılar ve kodlar da metin sonuçlarında yer alır. Tarih yerine geçen süreyi kullanmak için `son` filtresini seçin. Birimi `dk`, `sa`, `g` ve `hf` veya `dakika`, `saat`, `gün` ve `hafta` olarak yazabilirsiniz.

**⌘J ile öneriler.** Paneli Finder’dan açarsanız dosyalar, Terminal’den açarsanız kod kartları öne çıkar. Tarayıcılarda bağlantılar, görsel düzenleyicilerde görseller önceliklidir. Sıralama önceki uygulamanın adını, kartın türünü, kaynağını ve sabitlenme durumunu kullanır. Bu işlem Mac’te çalışır ve ekran kaydı almaz.

## Sırayla yapıştırma

Yeni içerikleri kopyalama sırasında toplamak için menü çubuğu simgesine sağ tıklayıp **Yeni kopyaları sıraya al** seçin veya panelde **⌥⌘S** tuşlarına basın. Ardından her zamanki gibi **⌘C** ile kopyalayın. Aynı kart sıraya bir kez eklenir. Menü çubuğundaki simge üst üste kartlara dönüşür. İlk sıradan kullanma işlemi, kaydı duraklatma veya **Sıraya kaydı bitir** komutu bu modu kapatır.

Mevcut kartlarla bir form doldururken önce gerekli kartları istediğiniz sırada seçin ve **⇧⌘C** ile ekleyin. **Sıra** düğmesiyle listeyi açın. Bir kartı öne veya geriye taşımak için **⌘[** ve **⌘]** ya da kart menüsündeki **Sırada öne taşı** ve **Sırada geri taşı** komutlarını kullanın.

- **↩** seçimi kullanıp sıradan çıkarır. **⌘C** kartı sırada bırakır.
- Hedef uygulamada **⌃⌥⌘V** ile sıradaki kartı alın. Bu sistem kısayolu yalnızca sırada kart varken etkinleşir. Başka bir uygulamayla çakışırsa menü çubuğu simgesine sağ tıklayıp **Sıradakini kullan** seçeneğini kullanın.
- Tek tıkla yapıştırma kapalıysa kartı aldıktan sonra hedef alanda **⌘V** tuşlarına basın.
- Kart menüsünden **Tüm sırayı kullan** veya **Sırayı boşalt** seçilebilir. Sıra panel kapanınca korunur, uygulamadan çıkınca silinir.

## Panolar ve kilit

**⇧⌘N** ile seçili kartlara bir pano adı verin veya mevcut bir panoyu seçin. Bir kart aynı anda bir panoya ait olabilir. Pano adı en fazla 32 karakterdir. Son kart ayrılınca pano listeden kalkar.

Bir panoyu **Panolar** listesinden açın. Kart menüsünden **Panoyu kilitle** seçeneğini seçip açılan pencerede onaylayın. Pano adı listede görünür. İçerik genel geçmişte, genel aramada ve sırada görünmez. Panoyu yeniden seçtiğinizde macOS kimlik doğrulaması ister. Panel kapanınca veya odağını kaybedince erişim sona erer.

**Kilit yalnızca uygulama içindeki görünürlüğü sınırlar.** Arşivi şifrelemez. Kopyalanan içerik macOS panosunda kalabilir. Kilitli kartları silmek, taşımak, sıraya almak veya görsel üzerinde işlem yapmak için önce kimliğinizi doğrulayıp kart menüsünden **Pano kilidini kaldır** seçeneğini onaylayın. Toplu temizleme kilitli kartları korur.

## Ayarlar ve veri sınırları

- Kısayol başka bir uygulamayla çakışırsa **Panel kısayolu** menüsünden **⌃V**, **⇧⌘V**, **⌃⇧V** veya **⌃⌥V** seçin. Yeni kısayol kullanımdaysa mevcut kısayol korunur. **Kompakt kartlar** paneli küçültür. **Oturum açınca başlat** macOS oturum açma öğesini yönetir.
- **Görselleri kaydet** seçeneği başlangıçta açıktır. Görsellerin geçmişte yer kaplamasını istemiyorsanız kapatın. Bu ayar mevcut kartları silmez.
- **Hariç tutulan uygulamalar** alanına uygulama adlarını veya paket kimliklerini virgülle ayırarak girin ve **Kaydet** seçeneğini kullanın. Kaynak uygulama çoğunlukla ön plandaki uygulamadan tahmin edilir. Hızlı uygulama değişikliklerinde tahmin yanılabilir. Bir kartın menüsündeki **“Uygulama” kopyalarını kaydetme** komutu, o kartın kaynağını bu listeye ekler. Mevcut kartlar silinmez.
- **Gizli anahtarları atla** GitHub, GitLab, Slack, Stripe ve AWS gibi hizmetlerin yayımladığı anahtar ve belirteç biçimlerini süzer. Bağlantılara gömülü belirteçler de tanınır. Filtre, kendi yazdığınız metinler için de geçerlidir. Uygulama ayrıca pano sağlayıcısının gizli veya geçici olarak işaretlediği öğeleri atlar. Bu önlemler her parolayı tanıyamaz. Hassas içerik kopyalamadan önce kaydı duraklatın.
- **Kayıt sınırı** başlangıçta 500 karttır. 100 ile 5.000 arasındaki hazır değerlerden birini seçebilirsiniz. **Saklama süresi** başlangıçta 7 gündür. Süresiz saklama da seçilebilir. Sabitler zamana bağlı silinmez, ancak kapasitede yer kaplar. Yer kalmadığında en eski sabitlenmemiş kartlar çıkarılır. Sabitler kapasiteyi doldurursa yeni kayıt alınamaz ve panelin alt satırı kaydedilmeyen kopyayı bildirir. Yer açmak için kart silin, bir sabitlemeyi kaldırın veya sınırı yükseltin.

| İçerik | Sınır |
| --- | --- |
| Sistem panosundan düz metin veya dosya adresleri | 1 MiB, dosya seçiminde en fazla 256 öğe |
| Metne eşlik eden RTF veya HTML | 2 MiB, sınır aşılırsa yalnızca düz metin saklanabilir |
| Tek kartın ham içeriği | 8 MiB |
| Tüm kartların ham içeriği | 48 MiB |

Arama dizinleri, önizlemeler ve görsel işlemleri tabloda belirtilen ham içeriğe ek olarak bellek kullanır. Uygulama panonun değişim sayacını aralıklarla denetler. İki denetim arasında yapılan çok hızlı kopyalamalarda yalnızca son içerik alınabilir. Aynı içerik yeniden kopyalanırsa kart en üste taşınır. Kilitli kartların yeniden kopyalanması genel geçmişe yeni bir kayıt eklemez.

## Disk arşivi ve yedek

Ayarlar `~/Library/Application Support/Clipboard Studio/history.bin` içinde tutulur. **Diske kaydet** açıkken kart bilgileri de bu dosyada, içerikler yanındaki `history.bin.d` klasöründedir. Dosyalar kullanıcıya özel izinlerle oluşturulur. Kaydı kapatıp onayladığınızda uygulama disk arşivindeki kartları siler. Bellekteki kartlar oturum sonuna kadar kullanılabilir.

- **Ayarlar → Yedekle** yeni bir yerel klasör oluşturur. Eşzamanlanmayan, yalnızca sizin erişebildiğiniz bir konum seçin. Yedek şifrelenmez. Kilitli pano varken dışa aktarma kapalıdır.
- **Ayarlar → İçe aktar** ile güvendiğiniz bir yedek klasörünü seçin. Mevcut kayıtlar ve ayarlar korunur. Yalnızca kalan kapasiteye sığan, kayıt kurallarına uyan yeni kartlar eklenir.
- Dosya kartları adres saklar. Yedek, asıl dosyaları içermez. Taşınan veya silinen dosyaların eski adresleri çalışmayabilir.
- Geçmişi temizlemek sistem panosunu veya daha önce oluşturduğunuz yedekleri silmez. Toplu temizlemede **⌘Z** kullanılamaz.
- Arşiv okunamazsa uygulama mevcut dosyaları korur ve kaydı duraklatır. Sorunu araştırmadan önce uygulamadan çıkıp veri klasörünün tamamını ayrı bir yerel konuma kopyalayın. **Ayarlar → Yeni arşiv başlat…** okunamayan dosyaları silmeden aynı konumdaki `Okunamayan arşiv` klasörüne taşır ve kaydı şu anki ayarlarla sürdürür. **⌘T** ise yeni kopyaları yalnızca bellekte tutar.
