# Geliştirme kılavuzu

[Başlangıç](../README.md) · [Katkı](../CONTRIBUTING.md) · [Ölçümler](performans.md)

## Proje yapısı

Kök [Cargo.toml](../Cargo.toml) sekiz paketlik bir Cargo çalışma alanını tanımlar. Uygulama [crates/app/main.rs](../crates/app/main.rs) dosyasından başlar. [Çekirdek](../crates/core/lib.rs), [sunum kuralları](../crates/presentation/lib.rs) ve [depolama](../crates/storage/lib.rs) tek başına test edilebilir. [macOS hizmetleri](../crates/macos/lib.rs), [görsel işleme](../crates/imaging/lib.rs) ve [AppKit arayüzü](../crates/ui/lib.rs) yerel sistem işlevlerini sağlar. [Geliştirme araçları](../crates/tools/Cargo.toml) uygulamanın dışında derlenir.

Arayüz ile macOS hizmetlerini uygulama denetleyicisi birleştirir. İki paket ayrı ayrı derlenebilir. Arayüz, kısayolun kayıt numarasını ve oturum açıldığında başlatma durumunu denetleyiciden alır.

## Derleme ve yerel paketleme

Apple Silicon bir Mac, macOS 26 veya üstü, macOS 26 SDK veya yenisini içeren Xcode ve en az Rust 1.100 gerekir. Çalışma alanı Rust 2024 kullanır. [Rustup](https://rustup.rs/) kuruluysa depo kökünden çalıştırın.

```sh
rustup update stable
rustup component add rustfmt clippy
cargo fetch --locked
cargo pack-studio
open -n "dist/adhoc/Clipboard Studio.app" --args --demo
```

Varsayılan komut ile `cargo pack-studio --ad-hoc` aynı yerel paketi üretir. Paketleyici `Info.plist` alanlarını, ARM64 mimarisini ve imzayı doğrular. Bu modda sertifika seçilmez ve Uygulamalar klasörüne yazılmaz. Derlediğiniz Mac’te denemek içindir. Kendi deneme kopyanızı kapattıktan sonra normal kip için `open "dist/adhoc/Clipboard Studio.app"` çalıştırın. Aynı anda tek bir kopya genel kısayolu alabilir.

### İsteğe bağlı yerel geliştirme imzası

Kendi geliştirme sertifikanızı kullanmak için aşağıdaki komutlardan birini seçin. İlk komut `dist/Clipboard Studio.app` oluşturur. İkincisi ayrıca `/Applications/Clipboard Studio.app` konumunu günceller. Kurulumdan önce önemli geçici kartları saklayıp açık kopyayı kapatın.

```sh
cargo pack-studio --development
cargo pack-studio --development --install
```

Kimlik gerekirse `CODE_SIGN_IDENTITY` değerini yalnızca yerel ortamınızda ayarlayın. Geliştirme kipinde kimlik bulunamazsa komut durur. `CI` veya `GITHUB_ACTIONS` tanımlı olduğunda yalnızca ad hoc paketlemeye izin verilir. Bu iki paketleme biçimi de yerel kullanım içindir. Proje Developer ID ile imzalanmış ve noter onayı almış bir ikili dağıtmıyor.

### Doğrulama ve deneme

[Cargo kısayolları](../.cargo/config.toml) proje kökünden çalışır. `cargo studio` uygulamayı geliştirme kipinde açar. Kurulu kopya çalışırken test için `cargo studio -- --check-ui` kullanın. `cargo lint-studio` bütün hedeflerde Clippy uyarılarını hata sayar. Değişen tek paketi sınamak için örneğin `cargo test --locked -p clipboard-presentation` yeterlidir.

```sh
cargo fmt --all -- --check
cargo lint-studio
cargo test --locked --workspace --release --all-targets
cargo test --locked --workspace --release --all-targets -- --ignored --test-threads=1
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo studio -- --check-ui
"dist/adhoc/Clipboard Studio.app/Contents/MacOS/clipboard-studio" --check-ui
open -n "dist/adhoc/Clipboard Studio.app" --args --demo
```

`--check-ui` açık bir macOS masaüstü oturumunda gerçek AppKit pencerelerini sınar, ekran görüntülerini `target/ui` altına yazar ve çıkar. `--demo` etkileşimli deneme panelini açar. Her iki modda da kartlar ayrı bir AppKit panosunda işlenir. Metin alanlarındaki standart kesme ve kopyalama işlemleri macOS panosunu kullanabilir. Deneme sürümü sistem genelinde kısayol kaydetmez.

### Arka planda çalışma

Panel kapalıyken kayıt açıksa ana kuyruktaki tek bir macOS zamanlayıcısı pano değişim sayacını 250 ms aralıkla kontrol eder. macOS yakın zamanlı işleri birleştirebilsin diye tolerans 40 ms’dir. Panel açıldığında sayaç ayrıca kontrol edilir. Sayaç değişmemişse normal durumda pano içeriği okunmaz. Sağlayıcının yazımı bitmemişse bir kez daha denenir. İki kontrolün arasında birden fazla kopyalama gerçekleşirse yalnızca sonuncusu görülebilir.

Kayıt duraklatıldığında pano yoklanmaz. Uygulama bekleyen işlem, süreli mola, geri alma veya bakım zamanı varsa ona göre uyanır. Panel kapalıyken bekleyen işlem, süresi dolabilecek kart veya temizlenecek geçici tablo yoksa süresiz molada zamanlayıcı durur. Herhangi bir paneli açmak veya **⌘T** ile kayda devam etmek için beklemek gerekmez.

### Performans ölçümü

İlk komut 12 örneği, kilitli bir kartın tekrar kopyalanmasını ve kayıt molalarını özel bir panoyla sınar. Son komut için uygulamayı normal çalıştırın. `cs-idle` yalnızca işlem sayaçlarını okur. Saniyelik değerleri CSV’ye yazar, RSS ve fiziksel bellek medyanlarıyla tek çekirdek üzerinden CPU yüzdesini terminalde gösterir.

```sh
"dist/adhoc/Clipboard Studio.app/Contents/MacOS/clipboard-studio" --check-capture
cargo build --locked -p clipboard-tools --bin cs-idle
pid=$(pgrep -f '^/Applications/Clipboard Studio.app/Contents/MacOS/clipboard-studio$')
target/debug/cs-idle "$pid" 120 > target/idle-samples.csv
```

```sh
cargo test --release --locked -p clipboard-core --lib index_workload -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p clipboard-presentation --lib workload::history_workload -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p clipboard-imaging rotation_6k -- --ignored --nocapture
cargo build --locked -p clipboard-tools --bin cs-compare
```

Aynı [deneme yükünü](../crates/presentation/workload.rs) kullanan iki yayın testi ve iki uygulama ile `target/debug/cs-compare ESKİ_TEST YENİ_TEST ESKİ_UYGULAMA YENİ_UYGULAMA` çalıştırılabilir. Dört yol da çalıştırılabilir dosya olmalıdır. Araç ilk turu dışarıda bırakır, çalışma sırasını değiştirir ve nanosaniye değerlerini CSV biçiminde standart çıktıya yazar. Arayüz testleri kendi AppKit panolarını kullanır.

Daha uzun bellek testi için `target/debug/cs-compare --history ESKİ_TEST YENİ_TEST` 101 çift ölçüm yapar. `target/debug/cs-compare --queue ESKİ_TEST YENİ_TEST` ayrı kuyruk ölçümünü 51 kez tekrarlar. Her iki test yürütülebilir dosyası da aynı güncel `crates/presentation/workload.rs` ile derlenmelidir.

### İki uygulamayla canlı yapıştırma denemesi

Deneme, ana uygulamanın imzalı kurulu kopyasını ve ayrı bir AppKit metin alanını kullanır. Normal çalışan kopyadan çıkmadan önce önemli kartları saklayın. Kısayol aynı anda tek süreçte kullanılabilir, bu nedenle `--wait-shortcut` ile denerken başka bir kopya açık olmamalıdır. Alıcı yalnızca özel panoyu kabul eder. Testi Launch Services üzerinden başlatın.

```sh
cargo build --locked --release -p clipboard-studio --example paste_receiver
receiver="$PWD/target/paste-test/Studio Paste Receiver.app"
mkdir -p "$receiver/Contents/MacOS"
cp crates/app/examples/Receiver-Info.plist "$receiver/Contents/Info.plist"
cp target/release/examples/paste_receiver "$receiver/Contents/MacOS/paste_receiver"
codesign --force --sign - "$receiver"
logs=$(mktemp -d /tmp/clipboard-studio.XXXXXXXX)
open -n --stdout "$logs/sender.log" "/Applications/Clipboard Studio.app" --args --test-click --wait-shortcut
sleep 1
board=$(sed -n 's/^BOARD=//p' "$logs/sender.log" | tail -1)
open -n --stdout "$logs/receiver.log" "$receiver" --args --board "$board"
```

Alıcı öndeyken **⌃V** ile paneli açın ve örnek karta bir kez tıklayın. Alıcı **Başarılı • ⌘V sayısı 1** göstermelidir. Gönderici ve alıcı günlükleri `$logs` dizinindedir. `--wait-shortcut` kullanılmazsa alıcı öne gelince test paneli kendiliğinden açılır.

Odağın sistem pencerelerinden sonra geri döndüğünü de sınayın. Karta tıklamadan önce kart menüsünden **Dosya olarak kaydet…** penceresini açıp vazgeçin. Sonuç değişmemelidir. Denemeden sonra alıcıyı ve test sürecini kapatıp uygulamayı normal başlatın.

## Rust ve macOS

Uygulama, simge üreticisi ve paketleyicinin kaynak kodu Rust ile yazılmıştır. [Derleme yapılandırması](../.cargo/config.toml) yerel işlemci için `target-cpu=native` kullanır. Her Mac için kaynak koddan derleyin. [Yayın profili](../Cargo.toml) tam bağlantı zamanı optimizasyonu ve tek kod üretim birimi kullanır.

macOS panosu, menü çubuğu ve pencere yönetimi için AppKit’e, dosya önizlemeleri için Quick Look’a, metin tanıma için Vision’a, kimlik doğrulaması için LocalAuthentication’a Rust bağlayıcıları üzerinden erişilir. Sistem genelindeki kısayollar için [küçük bir Carbon arabirimi](../crates/macos/shortcut/carbon.rs) kullanılır. Bu işletim sistemi çağrıları FFI gerektirir. Uygulama harici bir web çalışma ortamı veya arka plan sunucusu gerektirmez.

Arama, geçmiş, kuyruk, depolama, görsel işleme ve ana uygulama hız için `opt-level = 3` kullanır. AppKit arayüzünde ve macOS bağlayıcılarında kod boyutu için `opt-level = "s"` seçilmiştir. İkonu yeniden üretmek için `cargo run --release --locked -p clipboard-tools --bin cs-icon` kullanın. Araç, Xcode ile gelen `pngcrush` üzerinden PNG verilerini sıkıştırır ve sonuçları pikseller düzeyinde karşılaştırır. Normal paketleme, doğrulanmış ICNS dosyasını doğrudan kullanır.

## GitHub Actions performans testleri

CI, normal testlerden sonra beş performans testini yayın profilinde tek tek çalıştırır. Aynı ölçümü Apple Silicon üzerinde başlatmak için depo kökünden `bash .github/scripts/performance.sh` çalıştırın.

- İlk arama, geçmiş ve kuyruk denemelerinde 0. tur ısınmadır. 1–11. turları karşılaştırın. `indexed` tek sorgu süresini, `measure` ilgili işlem grubunun toplamını nanosaniye cinsinden verir.
- 6K döndürme testi üç ayrı süreçte çalışır. Her süreçte iki yöntem için birer ısınma ve dokuzar süre ölçümü yapılır. Süreler mikrosaniyedir. Her iki çıktı aynı olmalıdır.
- `/usr/bin/time -l` her test sürecinin tepe RSS ve fiziksel bellek değerlerini bayt cinsinden verir. Test verisini oluşturma ve doğrulama bu değerlere dahildir. Bunlar uygulamanın boşta tüketimini göstermez.
- CI testin gerçekten çalıştığını ve doğrulamalarının geçtiğini denetler. Paylaşımlı çalıştırıcıdaki süreler için sabit bir hız eşiği yoktur.

### Aynı makinede iki sürümü karşılaştırma

Önceki sürümü ayrı bir kaynak klasörüne çıkarın ve o klasörün yolunu tek argüman olarak verin. Örneğin, son iki commit aynı beş testi içeriyorsa aşağıdaki komutları kullanabilirsiniz.

```sh
previous=$(mktemp -d)
git archive HEAD^ | tar -x -C "$previous"
bash .github/scripts/performance.sh "$previous"
```

Her iki kaynak ağacının kendi `target` klasörünü kullanabilmesi için `CARGO_TARGET_DIR` tanımlı olmamalıdır. Sadece güvendiğiniz sürümleri çalıştırın. İki sürüm de ölçümden önce derlenir. `VARIANT previous` önceki, `VARIANT current` güncel sürümü gösterir. Tek turlarda önce eski, çift turlarda önce yeni sürüm çalışır. Karşılaştırırken test girdilerinin ve tekrar sayılarının aynı olduğunu kontrol edin.

Ana dala tek commit gönderildiğinde CI, gönderimden önceki commit doğrudan üst sürümse ve performans betiğini içeriyorsa bu karşılaştırmayı aynı çalıştırıcıda yapar. Pull request ve elle başlatılan işler yalnızca seçilen sürümü çalıştırır. Farklı makinelerdeki süreleri doğrudan sürüm farkı olarak yorumlamayın.
