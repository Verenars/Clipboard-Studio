# Performans ölçümleri

[Başlangıç](../README.md) · [Test komutları](gelistirme.md) · [Saniyelik örnekler](benchmarks/samples.csv)

Bu karşılaştırma 1.2.3 ile 1.2.4 geliştirme derlemelerinin yayın profiline aittir. Kaynakların paylaşımı için eklenen ad hoc paketleme ve kısayol metni değişikliklerinden önce alındı. Ölçüm ortamı Apple M5 Ultra, macOS 27.3 ve Rust 1.100.1 idi. Farklı Mac’lerde, izinlerle ve geçmiş içerikleriyle sonuçlar değişebilir.

## Aynı koşullarda boşta tüketim

**Dört turun tamamında RSS ve fiziksel bellek azaldı.** Medyan farklar sırasıyla 584 KiB ve 368 KiB oldu. CPU kullanımı iki turda düştü, iki turda yükseldi. Her sürüm için toplam 120 saniyelik ölçümde 1.2.4 işlemciyi 3,05 ms daha az kullandı. CPU farkı küçük ve turlar arası değişkenlik yüksek.

| Ölçüm | 1.2.3 | 1.2.4 | Değişim |
|---|---:|---:|---:|
| RSS | 34,867 MiB | 34,297 MiB | −%1,64 |
| Fiziksel ayak izi | 14,501 MiB | 14,141 MiB | −%2,48 |
| CPU · tek çekirdek yüzdesi | %0,03707 | %0,02570 | −%30,66 |
| Toplam CPU süresi | 43,49 ms | 40,44 ms | −%7,01 |
| Kesme kaynaklı uyanma | 484 | 481 | −%0,62 |
| Disk yazımı | 0 bayt | 0 bayt | Aynı |

| Tur | 1.2.3 → 1.2.4 RSS (MiB) | Fiziksel bellek (MiB) | CPU |
|---|---:|---:|---:|
| 1 | 35,125 → 34,172 | 14,813 → 13,985 | %0,01611 → %0,01839 |
| 2 | 34,953 → 34,594 | 14,595 → 14,360 | %0,05469 → %0,02538 |
| 3 | 34,781 → 31,875 | 14,407 → 14,298 | %0,03562 → %0,02602 |
| 4 | 34,438 → 34,422 | 14,001 → 13,985 | %0,03852 → %0,06498 |

[İki sürüm de](benchmarks/published.csv) kendi Apple Development imzalı paketinden, sırayla çalıştı. İlk ve üçüncü turda 1.2.3, ikinci ve dördüncü turda 1.2.4 önce başlatıldı. Her çalıştırmada 6 saniye ısınma ve 30 saniye ölçüm yapıldı. Menü simgesi görünür, geçmiş boş, panel kapalı ve kayıt açıktı. Aynı normal 1.2.4 oturumu tüm turlar boyunca arka planda kaldı. [Özel deneme panosu](../crates/app/idle_workload.rs) kullanıldı. Deneme süreçleri disk geçmişi açmadı ve genel kısayolu almadı.

[Ölçüm aracı](../crates/tools/idle.rs) saniyede bir süreç sayaçlarını kaydetti. Bellek için tur başına 31 örneğin medyanı, ardından dört turun medyanı alındı. CPU her turdaki kullanıcı ve sistem süresi toplamının geçen zamana oranıdır. Tabloda tur yüzdelerinin medyanı verilir. %100 bir çekirdek, 1 MiB 1.048.576 bayttır. Süreçler ayrı zamanlarda çalıştığı için macOS’un arka plan etkinliği birebir eşitlenemedi. Küçük farkları kalıcı kazanç garantisi olarak değerlendirmeyin.

RSS paylaşılan ve yeniden yüklenebilen sayfaları da içerebilir. Fiziksel ayak izi macOS’un sürece yüklediği bellek maliyetidir. İki ölçü toplanmamalıdır.

## Geçmişte ilk arama

Önceden Unicode içeren her kart için arama metni önce tamamen kopyalanıp dönüştürülüyor, aynıysa geçici kopya bırakılıyordu. [Yeni arama kodu](../crates/core/history/search.rs) ilk değişen karakteri bulana kadar kopya ayırmıyor. Tamamı aynı kalacaksa kartın kendi metnini kullanıyor. Dönüşüm gerekiyorsa değişmeyen ön eki doğrudan alıyor. ASCII metinlerde büyük harf denetimini 32 baytlık bloklarla yapıyor. Asıl pano içeriği değişmiyor.

| Geçmiş motoru | 1.2.3 | 1.2.4 | Fark |
|---|---:|---:|---:|
| 500 kart · tepe RSS | 26,883 MiB | 26,695 MiB | −%0,70 |
| 500 kart · tepe fiziksel bellek | 25,899 MiB | 25,711 MiB | −%0,72 |
| 500 kart · CPU süresi | 24,560 ms | 19,292 ms | −%21,45 |
| 500 kart · ilk arama | 14,173 ms | 9,091 ms | −%35,85 |
| Tek büyük kart · tepe RSS | 18,641 MiB | 10,688 MiB | −%42,67 |
| Tek büyük kart · tepe fiziksel bellek | 17,625 MiB | 9,672 MiB | −%45,12 |
| Tek büyük kart · CPU süresi | 12,739 ms | 10,000 ms | −%21,50 |
| Tek büyük kart · ilk arama | 7,267 ms | 5,019 ms | −%30,93 |

[İki Rust testi](../crates/core/history/tests/index_workload.rs) her iki sürümde de aynı veriyle çalıştı. Bir kart 8.320.000 bayt, 500 kart toplam yaklaşık 16,2 MiB. Metinler Türkçe arama kuralları uygulanınca aynı kalan ASCII ve Unicode karakterlerinden oluşuyor. Büyük harf, aksan veya ayrışma gerektiren metinlerde dönüştürülmüş dizin gerekebilir. Testler sonuç sayısını, dizinin veriyi paylaşmasını ve ikinci aramayı denetliyor.

Her iş yükü ve sürüm için bir ısınma çifti dışarıda bırakıldı. [Tepe değerleri ve ilk arama](benchmarks/index.csv) için 12 çift ayrı yayın süreci `/usr/bin/time -l` ile ölçüldü. Aynı seride işlemci çevrimleri 500 kartta %20,72, büyük kartta %15,35 düştü. Komutun saniye çözünürlüğü kısa CPU sürelerine yetmediğinden [ikinci 12 çiftte](benchmarks/cpu-index.csv) `wait4` ile doğrudan alt sürecin kullanıcı ve sistem süreleri alındı. Sıra dönüşümlü, sonuçlar medyan. CPU süresi test sürecinin tamamını kapsar. İlk arama süresi ise yalnızca sorgunun duvar saatidir. Bu testlerde AppKit yüklenmiyor.

İlk arama ile tekrar arama farklı iş yükleridir. Önceden hazırlanmış dizinde yapılan 200 aramada 2,950 ms ve 2,957 ms ölçüldü. Bu küçük fark, ilk aramadaki kazancın sonraki her aramada beklenmemesi gerektiğini gösteriyor.
