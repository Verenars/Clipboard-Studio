# Sürüm notları

## 1.3.0

### Yenilikler

- Kart menüsündeki **Dosya olarak kaydet…** komutu metni `.txt`, görseli kopyalandığı PNG veya TIFF biçiminde bir dosyaya yazar.
- Kart menüsündeki **“Uygulama” kopyalarını kaydetme** komutu, kartın kaynağını hariç tutulan uygulamalara ekler.
- Okunamayan bir arşiv artık uygulama içinden çözülebilir. **Ayarlar → Yeni arşiv başlat…** eski dosyaları silmeden `Okunamayan arşiv` klasörüne taşır ve kaydı sürdürür.
- Gizli anahtar filtresi 58 belirteç biçimini ve AWS anahtar kimliklerini tanır. Bağlantılara gömülü belirteçler ve elle yazılan metinler de denetlenir.
- **URL temizle** daha çok izleme parametresini, YouTube ve Spotify bağlantılarının paylaşım kimliğini kaldırır.
- Düzenleyicide **⌘S** kaydeder. Arama alanında **⌘Z** yazdığınızı geri alır, **⇧⌘Z** yineler. `son:` filtresi `dakika` ve `hafta` birimlerini de tanır.
- **⌘J** önerileri daha çok uygulamayı tanır ve uygulama adlarını sözcük olarak eşleştirir. “Research” artık Arc sayılmaz.
- Sabitler kayıt sınırını doldurduğunda panel, son kopyanın kaydedilmediğini bildirir. Boş panel ve düzenleyici de asıl nedeni yazar.
- Yalnızca simgeyle gösterilen düğmelerin ve ayar anahtarlarının VoiceOver adı vardır.
- Uygulama zaten açıksa veya başlatılamazsa sessizce kapanmak yerine bir uyarı gösterir.

### Düzeltmeler

- Dosya, onay ve izin pencerelerinden sonra odak önceki uygulamaya döner. Önceki sürümde bu pencerelerden sonra tek tıkla yapıştırma çalışmıyor, uygulama penceresiz olarak önde kalıyordu.
- Bu pencereler açıldığında klavye odağını hemen alır. Yazdıklarınız arkadaki uygulamaya gitmez.
- Elektronik tablo ve kelime işlemcilerden kopyalanan metin, yanında bir resmi olsa da biçimli metin olarak saklanır.
- Kaydedilmemiş metin; menü çubuğundan Ayarlar, Yeni metin veya sıradaki kart seçildiğinde ya da asıl kart silindiğinde kaybolmaz.
- Kayıt duraklatılmışken elle yazılan metin, görselden çıkarılan metin ve içe aktarılan yedek kaydedilebilir.
- Bir kart kilitlendiğinde bellekte bekleyen metin taslağı silinir.
- Düzenleyiciden ayrıldıktan sonra **⌘Z** önceki kartın yazım geçmişini geri almaya çalışmaz.
- `var`, `let` veya `class` gibi sözcüklerle başlayan Türkçe ve İngilizce cümleler kod sayılmaz.
- Bir harf bileşimi tamamlanırken **↩**, **Esc** ve ok tuşları giriş yöntemine bırakılır. İşlev tuşları aramayı açmaz. Ayarlar, Türkçe klavyede menüde görünen **⌘Ö** ile de açılır.
- `WWW.` ile başlayan bağlantılar açılır. Boyutlar ondalık virgülle yazılır. Düzenleyici yazım denetimiyle metni değiştirmez. Etkin olmayan ana düğmenin yazısı okunur.
- Uygulama açıkken macOS açık ve koyu tema arasında geçtiğinde kartların ayraçları, çerçeveleri ve kısayol rozetleri görünür kalır.
- Uygulama açılırken öndeki uygulamanın odağını almaz.

### Paketleme ve belgeler

- Varsayılan `cargo pack-studio` komutu, kişisel sertifika gerektirmeden `dist/adhoc` altında yerel bir paket üretir. Geliştirme imzası için `--development`, yerel kurulum için `--development --install` gerekir. CI her iki işlemi de reddeder.
- Kısayol açıklamaları macOS’un Control tuşunu esas alır. Windows tuşu Control olarak eşlenen klavyelerde Win + V çalışmaya devam eder.
- Demo, uygulama kaynaklarını çalışma anında bulur. Derleme makinesindeki proje yolu demo için uygulamaya gömülmez.
- Türkçe ve İngilizce başlangıç belgeleri, katkı kılavuzu, otomatik macOS denetimleri ve MIT lisansı eklendi.

## 1.2.6

- Paneldeki harf kısayolları etkin klavye düzenini izler. Arama alanında ⇧⌘C kartları sıraya ekler. Kaydırma çoklu seçimi korur.
- Arama, akıllı tırnak içindeki uygulama adlarını filtre değiştirirken korur. Açık paneldeki göreli tarih ve süre filtreleri dakikalık bakımda güncellenir.
- Kaydedilmemiş metin taslakları odak kaybı veya panel kısayolu sonrasında 10 dakika bellekte tutulur. Kilitli pano içerikleri kapsam dışındadır.
- Saklama sınırı yüzünden hemen silinecek sabit kartlar için işlem öncesinde onay istenir.
- Metin tanıma, işlem sırasında başka bir karta geçen kullanıcının seçimini korur. Görsel döndürülürken açık olan kart ve pano düzenleyicileri aynı kartı izler.
- Çok sayıda kartı birlikte silme ve geri alma hızlandırıldı. Geçmişten silinen kartlar geri alındığında yapıştırma sırasındaki yerleri de geri yüklenir.
- İlgisiz kopyalar önizlemede kaydırma konumunu veya seçili metni sıfırlamaz. Ayarlardaki uygulama listesi, diğer ayarlar değiştiğinde yazdığınız metni korur.
- URL temizleme baştaki ve sondaki boşlukları korur. Kart ve pano adları sınırda kesilirken birleşik karakterler ve emojiler bölünmez.

## 1.2.5

- Büyük kartların ilk aramasında, dönüşüm gerektirmeyen UTF-8 blokları tek geçişte taranır. Türkçe harflerin ve aksanların eşleştirme kuralları korunur.
- Sırası değişen uzun kuyruklar geçici bir dizinle doğrulanır. Silinen kartlar ve kilitli panolar filtrelenir.
- Görsel döndürme, ek piksel tamponu ayırmadan 16 satır ve 1.024 sütunluk bloklarla çalışır.
- GitHub Actions, uygun bir önceki sürüm varsa beş performans testini iki sürüm için aynı makinede dönüşümlü çalıştırır.

## 1.2.4

- Boş veya kullanılmayan kartların arayüz bileşenleri gerektiğinde oluşturulur.
- İlk aramada değişmeyecek metinler için ikinci tam metin kopyası ayrılmaz.
- Menü çubuğu simgesi AppKit başlatmayı tamamladığında kurulur. Pano denetim aralığı 250 ms olarak korunur.
- [Bellek, CPU ve arama karşılaştırması](docs/performans.md)
