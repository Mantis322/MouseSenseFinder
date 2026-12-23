<p align="center">
  <img src="./assets/readme/hero.svg" width="100%" alt="Sens Bulucu: FPS oyunları için mouse hassasiyetini ölçerek bulan program">
</p>

Sens Bulucu, FPS oyunlarında size en uygun mouse hassasiyetini kısa bir aim testiyle bulur. Yedi farklı hassasiyeti hangisi olduğunu söylemeden denetir, ne kadar iyi nişan aldığınızı ölçer, sonucu doğrudan oyuna yazabileceğiniz sens değeri olarak verir.

Oyun dosyalarına veya belleğine dokunmaz.

<p align="center">
  <img src="./assets/readme/curve.svg" width="100%" alt="Örnek sonuç: 14 blok skoruna uydurulan eğri, tepesinde önerilen sens ve çevresinde iyi aralık">
</p>

## İki test

- **Flick:** Hedefler sırayla belirir, nişan alıp tıklarsınız. Hızınızı ve isabetinizi ölçer. CS2, Valorant ve Rainbow Six Siege'de seçili gelir.
- **Takip:** Hedef sürekli yön değiştirir, nişangahı üstünde tutarsınız. Hedeften ortalama ne kadar uzaklaştığınızı ölçer. Diğer oyunlarda seçili gelir.

İki testin sonucu farklı çıkabilir. En çok oynadığınız oyuna uyanı esas alın.

## Kurulum

Windows ve [Rust](https://rustup.rs) gerekir. Depoyu indirin, klasöründe şu komutu çalıştırın:

```powershell
cargo run --release
```

Derlenen `target/release/sens-bulucu.exe` tek başına çalışır, istediğiniz yere kopyalayabilirsiniz.

## Kullanım

1. Oyununuzu ve test türünü seçin, mevcut sensinizi ve mouse DPI'ınızı girin.
2. **Başla**'ya basın ve ekrandaki hedefi izleyin. Test 14 kısa bloktan oluşur, blok aralarında dinlenebilirsiniz.
3. Önerilen sensi, cm/360 değerini, iyi aralığı ve diğer oyunlardaki karşılıklarını görün.

`Esc` testi iptal eder. Pencereden çıkarsanız yalnızca o anki blok baştan başlar.

**DPI'ınızı bilmiyor musunuz?** **DPI ölç**'e basın, sol tuşu basılı tutarak mouse'u bir banka kartının uzun kenarı (8,56 cm) boyunca düz kaydırın. DPI yalnızca cm/360 ve eDPI gösterimini etkiler, önerilen sensi değiştirmez.

## Desteklenen oyunlar

- CS2
- Valorant
- Apex Legends
- Overwatch 2
- Call of Duty
- Rainbow Six Siege (varsayılan sens çarpanıyla)
- Fortnite (yüzde değeriyle)

## Sonuç ne anlama geliyor?

| Sonuç | Ne yapmalı? |
| --- | --- |
| Net bir tepe bulundu | Önerilen sensi birkaç gün deneyin. |
| En iyi değer aralığın dışında olabilir | Önerilen değerle testi tekrarlayın. |
| Belirgin fark yok | Mevcut sensinizde kalın. |

Sonuç bir ölçümdür, kesin doğru değildir. Yorgunluk ve şans etkiler. Rastgele veriyle yapılan 500 denemede program, gerçek bir fark yokken 10 kez yine de öneri verdi. Sensinizi değiştirmeden önce testi başka bir gün tekrarlayın.

<details>
<summary><b>Nasıl hesaplıyor?</b></summary>

- Mevcut sensin 0,5 ile 2 katı arasında 7 aday denenir. İlk tur rastgele sırayla, ikinci tur onun tersiyle yapılır. Böylece öğrenme etkisi dengelenir.
- Flick testinde her blokta 3 ısınma ve 12 sayılan hedef vardır. Skor Fitts yasasına dayanır: toplam zorluk, log2(mesafe / genişlik + 1), bölü toplam süre. Her ıska süreye 0,25 saniye ekler.
- Takip testinde her blok 2 saniye ısınma ve 10 saniye ölçümdür. Skor 1 / (ortalama açı hatası + 0,8°) ile bulunur. Bir turdaki bütün hassasiyetler aynı hedef yoluyla ölçülür, yol bazı bloklarda sağdan sola çevrilir.
- Skorlar tur ortalamasına bölünür.
- 14 skora bir parabol uydurulur. Tepesi önerilen senstir, 1000 bootstrap örneğinin %10 ile %90 arası iyi aralıktır.
- Permütasyon testi, eğrinin şans eseri çıkıp çıkmadığına bakar. p değeri 0,05'i aşarsa sonuç "belirgin fark yok" olur.

</details>

## Sınırlar

- ADS ve dürbün hassasiyeti ölçülmez.
- Oyunların hareket, geri tepme ve görüş alanı farkları hesaba katılmaz.
- Grafik tablet, uzak masaüstü ve sanal makinelerde doğru ölçmeyebilir.
- Geçmiş sonuçlar kaydedilmez.

## Lisans

[MIT](LICENSE)
