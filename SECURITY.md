# Güvenlik ve gizlilik

## Özel bildirim

Güvenlik veya gizlilik sorununu herkese açık bir issue, yorum veya pull request içinde anlatmayın. Depoda etkinse **Security → Advisories → Report a vulnerability** yolunu kullanın. Seçenek yoksa yalnızca özel bildirim kanalının açılmasını isteyin. [GitHub’ın özel bildirim kılavuzu](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately)

Sürümü, macOS sürümünü, gözlediğiniz etkiyi ve uydurma verilerle tekrarlama adımlarını paylaşın. Gerçek pano geçmişini, dosya yollarını, hesap bilgilerini, sertifikaları veya yedekleri eklemeyin. Ekran görüntüleri için [demo kipini](README.md) kullanın.

## Veri davranışı

- Uygulama, başlatıldıktan sonraki kopyaları izler. Kopyalama kaynağı etkin uygulamadan tahmin edilir. Hariç tutma ve gizli veri filtreleri yanılabilir.
- Disk kaydı varsayılan olarak kapalıdır. Ayarlar yerel diskte kalır. İsteğe bağlı arşiv ve yedekler şifrelenmez. Uygulama içindeki pano kilidi bunları şifrelemez.
- Tek tıkla yapıştırma için yalnızca güvendiğiniz bir derlemeye gerekli denetim izinlerini verin. Uygulama, seçim anında hedefi ve izinleri kontrol eder. Sistem panosu uygulamadan çıkınca da son içeriği tutabilir.
- Kullanıcı arşivleri, yedekler ve yerel imza dosyaları depoya eklenmemelidir. `crates/core/history/tests/v111` yalnızca sürüm geçiş testleri için hazırlanmış örnek veriler içerir.

## Private reports in English

Use **Security → Advisories → Report a vulnerability** when available. If disabled, ask the maintainer to enable private reporting without disclosing the issue. Use synthetic clips. Never attach real clipboard data, personal paths, signing material or backups.
