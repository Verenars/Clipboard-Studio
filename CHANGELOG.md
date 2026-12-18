# Sürüm notları

## Yayıma hazırlık

- Varsayılan `cargo pack-studio` komutu, kişisel sertifika gerektirmeden `dist/adhoc` altında yerel bir paket üretir. Geliştirme imzası için `--development`, yerel kurulum için `--development --install` gerekir. CI her iki işlemi de reddeder.
- Kısayol açıklamaları macOS’un Control tuşunu esas alır. Windows tuşu Control olarak eşlenen klavyelerde Win + V çalışmaya devam eder.
- Demo, uygulama kaynaklarını çalışma anında bulur. Derleme makinesindeki proje yolu demo için uygulamaya gömülmez.
- Türkçe ve İngilizce başlangıç belgeleri, katkı kılavuzu, otomatik macOS denetimleri ve MIT lisansı eklendi.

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
