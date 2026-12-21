# Clipboard Studio

**macOS için Türkçe pano yöneticisi** · Apple Silicon · macOS 26+ · Rust 2024 · [MIT](LICENSE) · [English](README.en.md)

Bir metni, bağlantıyı, görseli veya Finder seçimini kopyalayın. **⌃V** ile geçmişi açın ve önceki uygulamaya yapıştırmak için karta bir kez tıklayın. Panel, işaretçinin bulunduğu ekranın alt kenarında açılır.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pano-koyu.png">
  <img src="docs/pano.png" alt="Örnek kod, bağlantı, dosya, görsel ve metin kartlarıyla Clipboard Studio paneli">
</picture>

[Kullanım kılavuzu](docs/kullanim.md) · [Geliştirme](docs/gelistirme.md) · [Performans ölçümleri](docs/performans.md) · [Sürüm notları](CHANGELOG.md)

## Neler yapabilirsiniz?

- **Geçmişi arayın.** `isik` ile “Işık” metnini bulun. `app:Safari tür:bağlantı son:7g` ile son bir haftada Safari’den kopyaladığınız bağlantıları süzün.
- **Kartları düzenleyin.** Sık kullandığınız öğeleri panolara sabitleyin. Birden fazla metni taslakta birleştirin, URL’lerden takip parametrelerini kaldırın veya renkleri HEX ve RGB arasında dönüştürün.
- **Sırayla yapıştırın.** Seçili kartları **⇧⌘C** ile sıraya ekleyin. Hedef uygulamada **⌃⌥⌘V** ile sıradaki kartı kullanın.
- **Dosyaları ve görselleri inceleyin.** Boşluk tuşuyla Hızlı Bakış’ı açın. Görsellerden Apple Vision ile Mac’inizde metin çıkarın. Metin ve görsel kartlarını dosya olarak kaydedin.

[Kompakt görünüm](docs/kompakt.png) · [Metin düzenleyici](docs/duzenleyici.png) · [Renk önizlemesi](docs/renk.png) · [Ayarlar](docs/ayarlar.png)

## Kendi Mac’inizde deneyin

Apple Silicon, macOS 26 veya üstü, güncel Xcode ve [Rustup](https://rustup.rs/) gerekir. Kaynak kodu indirin ve proje klasöründe çalıştırın.

```sh
rustup update stable
cargo pack-studio
open -n "dist/adhoc/Clipboard Studio.app" --args --demo
```

Demo, örnek kartlarla ayrı bir pano kullanır. Kişisel imza sertifikası gerekmez. Normal kullanıma geçmek için demodan **⌘Q** ile çıkıp uygulamayı yeniden açın.

```sh
open "dist/adhoc/Clipboard Studio.app"
```

Bu paket yerel kullanım için derlenir. Depoda hazır uygulama, dağıtım sertifikası veya noter onaylı indirme bulunmaz. [Paketleme seçenekleri ve testler](docs/gelistirme.md)

## İlk kullanım

1. Uygulamayı açtıktan sonra yeni bir metin kopyalayın. Geçmiş için pano erişimini **Ayarlar → Pano ve yapıştırma → macOS izinleri** bölümünden kontrol edin.
2. Yazmak istediğiniz alana dönün. **Control + V (⌃V)** ile paneli açın. Windows tuşunuz Control olarak eşlenmişse **Win + V** kullanın. Panel kısayolunu ayarlardan değiştirebilirsiniz.
3. Karta tıklayın. Tek tıkla yapıştırmak için macOS’te hedef uygulamayı denetleme izni gerekir. İzin yoksa seçim panoda kalır ve **⌘V** ile yapıştırabilirsiniz. **⌘C** yalnızca kopyalar.

## Gizlilik

Varsayılan olarak geçmiş, sabitler ve panolar yalnızca bellekte tutulur ve uygulamadan çıkınca silinir. Ayarlar yerel diske yazılır. **İsteğe bağlı disk arşivi ve yedekler şifrelenmez.** Pano kilidi uygulama içindeki görünürlüğü sınırlar.

Hassas bir veriyi kopyalamadan önce panelde **⌘T** ile kaydı duraklatın. Uygulama hariç tutma ve gizli anahtar filtreleri her özel veriyi tanıyamaz. [Veri sınırları ve yedekleme](docs/kullanim.md) · [Güvenlik bildirimi](SECURITY.md)

## Katkı ve lisans

Sekiz Rust paketi [crates](crates) altında yer alır. Arayüz AppKit kullanır. Geçmiş, arama ve depolama katmanları arayüzden bağımsız test edilebilir. [Katkı kılavuzu](CONTRIBUTING.md) ve [MIT lisansı](LICENSE).
