# Sens Bulucu: tasarım ve plan

## Amaç

Oyuncunun FPS oyunları için en iyi performans verdiği mouse hassasiyetini tahminle değil ölçümle bulmak.
Program küçük bir 3D aim testi yapar, farklı hassasiyetleri kör olarak dener ve sonucu oyun içi sens değeri olarak verir.

Hedef dışı: oyun dosyasına/belleğine dokunmak, flick ve takibi tek puanda birleştirmek, profil/geçmiş kaydı, ADS/scope hassasiyeti, ayar ekranı.

Dürüstlük kuralı: veri net bir tepe göstermiyorsa program bunu söyler, uydurma kesin sayı vermez.

## Yaklaşımlar

1. **Kör test + eğri uydurma (seçilen).** Birkaç hassasiyet karışık sırayla denenir, performansa parabol uydurulur. Ölçüme dayanır; bedeli birkaç dakikalık test.
2. PSA yöntemi (iki sens arasında "hangisi iyi" diye sorma). Basit ama öznel.
3. Formül/pro ortalaması. Test yok ama kişiye özel değil.

Arayüz: `eframe` (egui) tek bağımlılık. Ham mouse sayımı `egui::Event::MouseMoved` ile gelir (Windows'ta WM_INPUT, ivmesiz). 3D sahne egui painter ile elle projeksiyon; oyun motoru gerekmez.

## Akış (arayüz Türkçe)

1. **Kurulum:** oyun seçimi, mevcut sens, DPI. Altında canlı cm/360 ve eDPI. Sonlu ve pozitif olmayan girdide Başla kapalı ve nedeni yazılı.
   - **DPI ölç** düğmesi (DPI alanının yanında): Windows DPI'ı bildirmediği için ölçülür. Ekran talimatı: mouse'u bir banka kartının uzun kenarı (8,56 cm) boyunca düz, yatay kaydır. Sol tuş basılıyken ham yatay sayımlar toplanır, bırakınca DPI = |toplam dx| / (8,56 / 2,54). İmleç bu sırada kilitlidir. Sonuç en yakın 50'ye yuvarlanıp DPI alanına yazılır, elle düzeltilebilir. 100'ün altı veya 32000'in üstü reddedilir ve tekrar denenir. Esc veya odak kaybı iptal eder ve imleci bırakır. Hesap `calc.rs` içinde saf fonksiyon ve testlidir (2696 sayım -> 800).
   - DPI yalnızca cm/360 ve eDPI gösterimini etkiler; önerilen oyun içi sens DPI'dan bağımsızdır. Ekranda kısa bir notla yazılır.
2. **Test:** tam ekran, imleç kilitli/gizli, ortada nişangah. Hedefe bakıp sol tıkla vur. Bloklar arasında "Hazırsan tıkla" ekranı ve ilerleme (3/14). Denenen sens ASLA gösterilmez. Esc testi iptal edip kuruluma döner. Odak kaybolursa mevcut blok baştan başlar (blok arası ekranına dön).
3. **Sonuç:** önerilen sens (seçili oyun için büyük), cm/360, iyi aralık, güven durumu, performans grafiği (noktalar + eğri, painter ile), tüm oyunlardaki karşılıkları, "Yeniden test et" (önerilen değeri mevcut sens olarak doldurur).

## Hesaplar

- derece/sayım = sens * yaw. cm/360 = 360 / (sens * yaw * dpi) * 2.54
- yaw: CS2 0.022, Apex Legends 0.022, Valorant 0.07, Overwatch 2 0.0066, Call of Duty 0.0066, Rainbow Six Siege 0.00572958 (varsayılan çarpan), Fortnite 0.005555 (yüzde değeri)
- Adaylar: mevcut sensin 2^x katı, x = -1, -2/3, -1/3, 0, 1/3, 2/3, 1 (7 aday).
- 2 tur: birinci tur rastgele sıra, ikinci tur onun tersi (öğrenme etkisini dengeler). Toplam 14 blok.
- Blok: 3 ısınma (sayılmaz) + 12 sayılan hedef. Hedefler sırayla uzak (15-35°) ve yakın (3-10°) yer değiştirir; yaw ±30°, pitch ±12° içinde kalır. Hedef açısal çapı 1.6°.
- Mesafe D, hedef çıktığı andaki nişan yönü ile hedef arasındaki açıdır. Zorluk ID = log2(D/W + 1). Süre = hedefin çıkışından vuruşa kadar + ıska başına 0.25 sn.
- Isınma dahil hiçbir hedef ıskayla kaybolmaz; vurulana kadar kalır.
- Blok skoru = toplam ID / toplam süre (bit/sn). Skorlar tur ortalamasına bölünür.
- 14 noktaya en küçük kareler ile y = a x² + b x + c. Tepe x* = -b / 2a.
- 1000 bootstrap: artıkları yerine koyarak yeniden örnekle, her seferinde tepeyi bul. İçbükey (a<0) çıkanların tepelerini [-1, 1] aralığına kırp; %10-%90 aralığı "iyi aralık".
- Anlamlılık (permütasyon testi): skorlar her turun kendi içinde 1000 kez karıştırılır ve parabol yeniden uydurulur. Karışık verinin artık kareler toplamı gerçek verininkinden küçük veya ona eşitse sayılır; p = (sayı + 1) / 1001. p > 0.05 ise sonuç doğrudan `Flat`. Amaç: gerçek fark yokken yanlış öneri oranını %5 civarında veya altında tutmak.
- Sonuç türü (p <= 0.05 ise):
  - `Peak`: a<0, |x*| < 1 ve bootstrap'lerin en az %90'ı içbükey.
  - `Edge(yön)`: Peak değil ve doğrusal eğim baskın: uydurulan eğri [-1,1] üzerinde en yüksek değerini uçta alıyor ve bootstrap'lerin en az %90'ı aynı uçta. Öneri o uç; "en iyi değer test aralığının dışında olabilir, bununla yeniden test et" denir.
  - `Flat`: diğer hepsi. "Belirgin fark yok, mevcut sensinde kal" denir ve öneri x = 0.
- Peak'te mevcut sens (x=0) iyi aralığın içindeyse "mevcut sensin zaten iyi aralıkta" yazılır.

## Takip testi (ikinci test türü)

Kurulumda test türü seçilir: **Flick** (yukarıdaki test) veya **Takip**. Oyun değişince varsayılan gelir: CS2, Valorant ve Rainbow Six Siege için Flick, diğerleri için Takip; kullanıcı değiştirebilir. Sonuçlar birleştirilmez, sonuç ekranı hangi test olduğunu yazar. "Yeniden test et" test türünü korur.

Aday sıralaması, 14 blok, kör deneme, blok arası ekran, Esc, odak kaybı, normalizasyon, eğri, bootstrap ve permütasyon testi aynıdır. Farklar:

- Blok: "Hazırsan tıkla" tıklamasıyla başlar, 2 sn ısınma (sayılmaz) + 10 sn ölçüm, süre dolunca kendiliğinden biter. Blok içindeki tıklamalar yok sayılır.
- Hedef (0, 0) noktasından, nişangahın altından başlar. Çapı yine 1.6°.
- Hareket parçalı sabit hızdır. Her parça 0.4-1.2 sn sürer; yatay hız 10-30°/sn, yön rastgele; dikey hız -6 ile 6°/sn. Hedef yaw ±30°, pitch ±8° kutusunun kenarından seker.
- Konum yalnızca geçen süreye bağlıdır: 30 FPS ile 1000 FPS aynı yolu verir. Bir karede birden çok parça veya sekme geçilebilir.
- Aynı turdaki 7 blok aynı yolu kullanır (tur başına bir tohum), böylece zorluk eşit olur. Ezberlenmesin diye tek sıralı bloklarda yaw aynalanır. İkinci turun yolu farklıdır. Odak kaybında blok aynı yolla baştan başlar.
- Her karede önce fare olayları işlenir, sonra hedef o ana ilerletilir. Hata = nişan yönü ile hedef arasındaki açı, en fazla 10° sayılır. Ortalama hata, ölçüm süresi üzerinden zaman ağırlıklıdır; ısınma ve ölçüm sınırını aşan karelerin yalnızca ölçüme düşen kısmı sayılır.
- Blok skoru = 1 / (ortalama hata + 0.8). 0.8° hedef yarıçapıdır; hata sıfıra yaklaşınca skorun patlamasını önler.
- Kurulum ekranındaki açıklama seçilen teste göre değişir. Blok arası ekranda takip için "Nişangahı hedefin üstünde tut, tıklama" yazar.

Testler: yol sınırlar içinde kalır ve hızlar aralıktadır; büyük ve küçük zaman adımları aynı konumu verir; aynalama doğrudur; aynı turdaki bloklar aynı yolu, iki tur farklı yolu kullanır; ısınmadaki hata skora girmez; mükemmel takip 1 / 0.8 verir; sabit hata beklenen skoru verir; kare hızı skoru belirgin değiştirmez; tıklama takip bloğunu etkilemez; odak kaybı ve Esc çalışır; 14 blok Done döner.

## Kamera ve projeksiyon

- yaw += dx * derece/sayım, pitch -= dy * derece/sayım; pitch ±89° ile sınırlı.
- Dikey FOV sabit 70.5° (16:9'da yatay 103°, Valorant ile aynı).
- Vuruş kontrolü açısal: nişan yönü ile hedef yönü arasındaki açı <= W/2. Ekran pikseli kullanılmaz.
- Yön hissi için uzak duvar/zemin ızgarası çizilir; kameranın arkasındaki noktalar kırpılır.
- Aynı karedeki hareket ve tıklama olayları geliş sırasıyla işlenir.
- vsync kapalı, sürekli yeniden çizim.
- İmleç kilidi: Locked desteklenmezse Confined'a düş. Hareket ham sayımdan geldiği için ikisi de doğru çalışır.

## Dosyalar

- `Cargo.toml`: paket `sens-bulucu`, MIT, tek bağımlılık eframe (güncel sürüm).
- `src/calc.rs`: oyun tablosu, dönüşümler, blok sırası, eğri, bootstrap, sonuç türü. GUI'den bağımsız, saf. Küçük splitmix64 RNG burada; `rand` ekleme.
- `src/main.rs`: ekranlar, test döngüsü, çizim. Sürüm derlemesinde konsol penceresi açılmaz.
- `README.md` (Türkçe): ne yapar, derleme/çalıştırma, yöntem, sınırlar. `LICENSE`: MIT. `.gitignore`: /target. `Cargo.lock` kalır.

## Testler (calc.rs içinde)

- CS2 sens 1, 800 DPI = 51.95 cm/360 (±0.01); CS2 1.0 -> Valorant ≈ 0.3143.
- Blok sırası: her aday tam 2 kez, ikinci tur birincinin tersi.
- Tepesi 0.3'te olan gürültüsüz veri -> Peak, 0.3 ± 0.01. Hafif gürültüyle ±0.15.
- Tekdüze artan ve azalan veri -> doğru yönde Edge. Sabit veri ve eğilimsiz gürültü -> Flat; NaN/panik yok.
- Hedef üretimi: 10 000 hedef sınırlar içinde ve istenen mesafe bandında, sonsuz döngü yok.

## Bitti ölçütü

`cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` temiz.
