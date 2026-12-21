# Katkı kılavuzu

Hata bildiriminde macOS sürümünü, işlemciyi, Clipboard Studio sürümünü ve uydurma verilerle tekrarlama adımlarını belirtin. Türkçe veya İngilizce yazabilirsiniz. Güvenlik konularında [özel bildirim yolunu](SECURITY.md) kullanın.

## Değişiklik yaparken

- [Geliştirme kılavuzundaki](docs/gelistirme.md) paket sınırlarını koruyun. İş kurallarını arayüzden bağımsız test edin. Gerekli yerel sistem çağrılarını ilgili macOS katmanında tutun.
- Yeni davranışı test edin. Hata düzeltmelerine, sorun yeniden oluştuğunda başarısız olacak bir test ekleyin. Geçmiş biçimi değişirse eski kayıtların okunabildiğini doğrulayın.
- Üretim kodunda `unwrap()` ve `expect()` kullanmayın; testlerde serbesttir. Zorunlu `unsafe` bloklarında güvenlik koşullarını `// SAFETY:` açıklamasında belirtin.
- Performans iddialarında aynı derleme profili ve iş yüküyle ölçülen önceki ve yeni sonuçları verin.
- Pull request içinde kapsamı, gözlenen sonucu ve hangi testleri çalıştırdığınızı yazın. Kişisel pano kayıtları ve imza dosyaları paylaşmayın.

## Yerel denetim

Kararlı Rust araç zincirini kullanın. Aşağıdaki komutları depo kökünden çalıştırın.

```sh
rustup component add rustfmt clippy
cargo fmt --all --check
cargo fetch --locked
cargo check --workspace --all-targets --locked
cargo lint-studio
cargo test --workspace --all-targets --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo pack-studio
```

Masaüstünde AppKit denetimleri için örnek kartları ve özel panoyu kullanın.

```sh
app="dist/adhoc/Clipboard Studio.app/Contents/MacOS/clipboard-studio"
"$app" --check-ui
"$app" --check-capture
```

Ekran görüntüleri `target/ui` dizinine yazılır. Paylaşmadan önce her görseli yerel dosya yolları ve özel bilgiler açısından inceleyin. Genel pano üzerinde yapılan bir testi otomatik denetimlere eklemeyin.
