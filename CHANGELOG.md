# Sürüm notları

## Yayıma hazırlık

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
