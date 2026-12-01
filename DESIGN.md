# BitmapFontCraft — tasarım dokümanı

> Webfont'tan bitmap font üreten tek amaçlı bir araç. Kurulu ya da eklenen bir fontu seçiyorsun, stilini ayarlıyorsun, BMFont olarak paketliyorsun. Uygulamanın içinde render için PixiJS kullanılıyor (efektler ve önizleme). Çıktı ise motordan bağımsız BMFont, hiçbir motora ya da şirket kütüphanesine bağlı değil. StudioCraft ekosisteminde Spine Studio ile aynı modelde çalışan, yerel kaynaklı (`source: "local"`) bir Craft editörü.
>
> Durum: 0.2 kodda · 2026-12-01 · id: `bitmapfontcraft` · belge: `.bfcraft`
>
> 0.2'de iki şey değişti. Arayüz, masaüstü yaratıcı uygulamaların (Photoshop) düzenine geçti. Stil modeli de Aperion Fonts'un "lettering" tarifine uyacak şekilde çok katmanlı hale geldi: katmanlar, `Intl` ile karakter seti, bake ölçeği ve extrude, XML çıktısı, geri al / yinele.

---

## 1. Kapsam

```
font listesi ──▶ font seç ──▶ katmanları biçimlendir ──▶ efektler ──▶ önizleme ──▶ ZIP (.xml/.fnt + PNG)
 (kurulu + eklenen)            (dolgu, kontur, ofset,     (Pixi       (Pixi'nin kendi
                                gölge, opaklık, karışım)   filtreleri)  BMFont parser'ı)
```

| Var | Yok (bilerek) |
| --- | --- |
| Kurulu fontlar (StudioCraft köprüsü ya da Local Font Access) ve eklenen dosyalar, kendi yüzleriyle | Webfont önizleme ekranı, glif tarayıcı |
| Çok katmanlı tarif: en fazla 24 katman, her biri dolgu (yok / renk+alfa / gradyan), kontur (dış / orta / iç), ofset, gölge, opaklık, karışım modu, renklendirme | Oyuna özel çıktılar: AssetPack etiketleri, `lettering.ts` |
| Karakter: boyut, yatay ve dikey ölçek, izleme, satır aralığı, gradyan alanı (satır / glif) | Oyundan içe aktarma (`fontbake/<face>/`), `frame.json` |
| **Karakter stilleri:** seçili karakterlere başka bir yazı tipi (ana fontta olmayanlar için de), kendi katmanları, boyut çarpanı, X/taban kaydırma ve ilerleme | |
| Efektler (Pixi): Eğim ve Kabartma, Dış Işıma, Gölge Düşür | PSD / textstyle-editor tarif içe aktarma (açık karar, §8) |
| Karakter seti: hazır setler, aralıklar, rakamlar, ayırıcılar ve dil rakamları (`Intl`), A–Z, para birimleri (yok / tümü / liste) ve para birimi raporu | |
| Bake: ölçek, supersampling, padding, extrude, kerning, sayfa boyutu, 2'nin kuvveti, çok sayfa, XML ya da metin | |
| Geri al / yinele ve Geçmiş paneli | |
| `.bfcraft` proje belgesi, lisans uyarısı (`fsType`) | |

**Tasarım ilkesi: tarafsız çıktı.** PixiJS yalnız uygulamanın içinde çalışıyor (efekt filtreleri, önizleme sahnesi). Dışa aktarılan dosyalar düz BMFont, Pixi'ye özel hiçbir şey yazılmıyor.

**Aperion Fonts ile ilişki:** Stil modeli Aperion Fonts'un tarif şemasına (`studio-next/src/shared/project.ts`) ve `fontbake`'in çizim kurallarına göre kuruldu. Farklar §4.2'de.

---

## 2. Ekosisteme nasıl oturuyor

BitmapFontCraft, Spine Studio gibi launcher'ın içine gömülen yerel bir web paketi. Aynı build'den bağımsız bir `BitmapFontCraft.app` de çıkıyor.

```
BitmapFontCraft/ (bu repo)                studiocraft-launcher/app
┌──────────────────────────┐   build.mjs   ┌───────────────────────────────────────────────┐
│ src/  (React 19, Pixi 8) │ ────────────▶ │ target/craft-apps/bitmapfontcraft-web-0.2.0/   │
│ build.mjs  (esbuild)     │               │   index.html, bitmapfontcraft.js, .css         │
│ Info.plist (sürüm)       │               └───────────────┬───────────────────────────────┘
└──────────────────────────┘                               │ package-macos.sh kopyalar
                                                           ▼
             StudioCraft.app/Contents/Resources/CraftApps/bitmapfontcraft-web-0.2.0/
                                                           │
                    AssetServer (tiny_http, 127.0.0.1:48377, yalnız GET/HEAD)
                                                           │
                                 WKWebView sekmesi  ◀──────┘
```

### 2.1 Launcher ile sözleşme (kodda okuduklarım)

| Konu | Launcher ne yapıyor | Uygulamanın uyması gereken |
| --- | --- | --- |
| **Paket konumu** | `craft_apps::installed()` → `CraftApps/<id>-web-<version>/index.html` | Build çıktısı `bitmapfontcraft-web-<version>/`, kökte `index.html` |
| **Sunucu** | `AssetServer`, yalnız GET/HEAD, COOP/COEP yok (`craft_apps.rs:92`) | `SharedArrayBuffer` yok → threaded wasm yok |
| **Port / origin** | Uygulamaya göre sabit port (`main.rs:88-96`), sonraki boş: **48377** | Sabit port, yoksa origin ve tarayıcı depolaması değişir |
| **Dosya teslimi** | Proje dosyası base64 okunur, ilk `<canvas>`'a (yoksa `body`) sahte `drop` atılır (`studio_web.m:325-360`) | `window` üzerinde native `drop` dinleyicisi şart (`App.tsx`) |
| **Boyut sınırı** | Teslim edilen dosya ≤ **32 MB** | 24 MB üstü belgede uyarı |
| **Kaynak yolu** | Sayfaya yalnız `File` (ad + bayt) gelir | `.bfcraft` font baytlarını gömer |
| **Kaydetme** | `<a download>` → `NSSavePanel` (proje klasöründe), aynı anda tek panel | Çok dosyalı çıktı tek ZIP |
| **Kalıcılık** | Çalışma alanı başına data store, `STUDIOCRAFT_STATE_PATH` varsa kalıcı değil | `localStorage` sadece tema/dil. Kalıcı her şey belgede |

### 2.2 Launcher kaydı (yapıldı, 2026-12-01)

Spine'a özel sabitler `craft_apps.rs` içinde tek bir `LOCAL_EDITORS` tablosuna (id, Mac uygulaması başlığı, port) toplandı. BitmapFontCraft bu tabloya eklendi.

- [x] `app/craft-apps.json`: `{"id":"bitmapfontcraft","title":"BitmapFontCraft","version":"0.2.0","source":"local"}`
- [x] `src/craft_apps.rs`: `LOCAL_EDITORS`, `local_editor(id)`, `local_editor_titled(title)` ve iki test. Testlerden biri tablodaki her editörün `craft-apps.json`'da `source: "local"` olarak kayıtlı olduğunu kontrol ediyor
- [x] `src/main.rs`: port tablodan geliyor (BitmapFontCraft 48377). Bağımsız uygulamanın exe adı kontrolü ve "Spine Studio" başlık eşleşmeleri tabloya bağlandı
- [x] `src/project_view.rs`: `ttf`/`otf`/`woff`/`woff2`/`ttc`/`otc`/`bfcraft` → `bitmapfontcraft`. Açıcı eşleşmesi tabloya bağlandı
- [x] `src/suite.rs`: kurulu yerel editör uygulamaları çalışma alanında görünüyor
- [x] `src/catalog_view.rs`, `src/model.rs`: kategori ("Fotoğraf ve tasarım"), açıklama, ikon
- [x] `app/package-macos.sh`: `BITMAPFONTCRAFT_PATH` (varsayılan `../../FontsCraft`) ile web paketi `target/craft-apps/bitmapfontcraft-web-<sürüm>` klasörüne
- [ ] ⚠️ Sürüm iki yerde yaşıyor. Launcher'ın `craft-apps.json`'u ile bu reponun `Info.plist`'i eşit olmalı
- [ ] `studiocraft-superapp/app/craft-apps.json`: superapp da gösterecekse aynı kayıt

Doğrulama: `cargo build` uyarısız geçiyor, `cargo test` 21/21. `studiocraft --open-editor bitmapfontcraft arial.ttf` ile açılan WKWebView penceresinde font `drop` ile teslim ediliyor ve Pixi sahnesi WebGL ile çiziyor.

### 2.3 Kaydedilmemiş değişiklikler (launcher'da, yapıldı)

Pencereyi ya da sekmeyi launcher'ın native (egui) penceresi kapattığı için sayfadaki `beforeunload` tetiklenmiyor. Bu yüzden iş, sayfa ile launcher arasında paylaşılıyor.

**Sayfa:**
- Durumunu `window.webkit.messageHandlers.studiocraft.postMessage({ dirty })` ile bildiriyor. Ölçüt, son kayıttan beri geçmişte değişiklik olması.
- Kaydedilmemiş değişiklik varken belge sekmesinde "•" gösteriyor.
- Düz bir tarayıcıda açıldığında `beforeunload` uyarısı veriyor.

**Launcher (WebKit köprüsü):**
- **Mesajlar:** `studio_web.m` mesajı yalnız Craft uygulamasının kendi ana çerçevesinden kabul ediyor (origin ve port kontrolü). Sayfa yeniden yüklenince kirli bayrağı sıfırlanıyor.
- **Pencere kapanırken:** Bağımsız pencerede (`editor_window.rs`) ve StudioCraft'ta (`main.rs`, `guard_unsaved`) kirli bir sekme varsa kapanma durduruluyor (`CancelClose`). İlgili sekme öne getiriliyor ve bir uyarı sayfası (sheet) açılıyor: **Kaydet… / Kaydetme / Vazgeç**. Escape tuşu Vazgeç'e karşılık geliyor.
- **Sekme kapatırken:** `close_tab` önce aynı soruyu soruyor.
- **Kaydet…:** Sayfaya `studiocraft-save` olayını gönderiyor; sayfa her zamanki gibi indirme ve kaydetme paneliyle kaydediyor.
- **İptal edilen kayıt:** Launcher her indirmenin sonucunu (`studiocraft-download`, `{name, saved}`) sayfaya bildiriyor. Sayfa ancak `saved: true` gelince kendini kaydedilmiş sayıyor, böylece iptal edilen bir kaydetme paneli kayıt sayılmıyor.

WebKit'te denenen yollar: Vazgeç, Kaydet… ardından paneli iptal (yeniden sorduğu görüldü) ve Kaydetme (pencere kapandı). StudioCraft içindeki sekme kapatma ve uygulamadan çıkma yolu tıklanarak denenmedi.

### 2.4 Kurulu fontlar köprüsü (launcher'da, yapıldı)

WebKit, Mac'te kurulu fontları JavaScript'e listelemiyor; Local Font Access API'si yalnız Chromium'da var. Bu yüzden kurulu fontları launcher'ın asset sunucusu veriyor.

| Uç nokta | Yanıt |
| --- | --- |
| `HEAD /__system-fonts/index.json` | 200 → sayfa köprüyü kullanır, listeyi hemen çeker. 404 → köprü yok |
| `GET /__system-fonts/index.json` | `[{ "id": "<sha256(path)[:16]>-<yüz>", "family", "style", "postscriptName" }]`, TTC'de yüz başına bir kayıt |
| `GET /__system-fonts/<id>` | Font dosyasının baytları (TTC'nin tamamı; sayfa yüzü PostScript adıyla seçer) |

- **Listeleme:** `src/system_fonts.m` CoreText ile yapıyor (`CTFontManagerCopyAvailableFontURLs` + `CTFontManagerCreateFontDescriptorsFromURL`). Yeni crate eklenmedi.
- **Filtre:** Adı nokta ile başlayan (sistemin gizli) aileler ve 64 MB'tan büyük dosyalar atlanıyor.
- **Güvenlik:** Sunucu yalnız kendi tablosundaki dosyaları veriyor, istekteki yolu dosya olarak açmıyor.
- **Kimler erişebilir:** Yalnız `LOCAL_EDITORS`'ta `system_fonts: true` olan editör. Şu an bu yalnız BitmapFontCraft, diğerleri 404 alıyor.
- **Test:** `craft_apps::system_font_tests`.
- 📊 Bu makinede 515 yüz (178 aile) 56 ms'de listeleniyor.

---

## 3. Ekran

Masaüstü yaratıcı uygulama düzeni: koyu gri arayüz, 12 px kontroller, mavi vurgu, sağda açılıp kapanan paneller. Açık ve sistem temaları da var.

```
┌ B BitmapFontCraft   Dosya  Düzen  Görünüm ────────────────────────────────────────────────┐  menü
├ ✋ │ Metin [Hello World 0123…] [Örnekler ▾] │ Zemin [Koyu ▾] │ Yüz · X 0 · Y 0 ──────────────┤  seçenek çubuğu
├────┬─────────────────────────────────────────────────────────┬────────────────────────────┤
│ ✥  │ Arial Black Regular  @ 61% · font.xml                   │ ▾ Yazı Tipleri        📂   │
│ ✋ │                                                         │   🔍 Font ara              │
│ 🔍 │   Hello World 0123456789          (Pixi BitmapText)     │   EKLENEN FONTLAR / KURULU │
│ ── │                                                         │ ▾ Karakter                 │
│ ⛶  │   font.png 1024×512                                     │ ▾ Katmanlar        + ⧉ 🗑   │
│ ⛶  │   ┌─────────────── atlas ───────────────┐               │   👁 [A] Yüz               │
│    │   └─────────────────────────────────────┘               │   👁 [A] Kenar             │
│    │                                                         │     ┃ opaklık, dolgu, kontur… │
│    │                                                         │ ▾ Efektler                 │
│    │                                                         │ ▾ Karakter Seti            │
│    │                                                         │ ▾ Dışa Aktar               │
├────┴─────────────────────────────────────────────────────────┤ ▾ Geçmiş                   │
│ 61%  1024×512 · 1 sayfa · 96 glif · 271 kerning · %37   F U+0046 · 549,302 · 80×78 … │
└──────────────────────────────────────────────────────────────┴────────────────────────────┘
```

| Bölge | İçerik |
| --- | --- |
| Menü | Dosya (Aç ⌘O, Kaydet ⌘S, ZIP olarak dışa aktar ⌘E) · Düzen (Geri al ⌘Z, Yinele ⇧⌘Z; adımın adıyla) · Görünüm (Ekrana sığdır ⌘0, Gerçek boyut ⌘1, Yakınlaştır ⌘+, Uzaklaştır ⌘-, Tema, Dil) |
| Araçlar | Taşı (V): seçili katmanın ofsetini sürükleyerek ya da oklarla değiştirir, Shift ile 10 px. El (H, ya da Boşluk'u basılı tut); El aracıyla atlastaki bir glife tıklamak onu seçili karakter stiline ekler ya da çıkarır. Yakınlaştır (Z, Alt ile uzaklaştırır). Ekrana sığdır (çerçeve ikonu) ve gerçek boyut ("1:1") |
| Belge | Sekmede font adı, zoom ve çıktı dosyası. Pixi sahnesinde önizleme metni ve atlas sayfaları. Tekerlek imlecin olduğu yeri yakınlaştırır, atlasta glifin üzerine gelince kutusu çizilir |
| Durum çubuğu | Zoom, atlas boyutu, sayfa, glif, kerning, doluluk, eksik karakter sayısı, üretim süresi ya da üzerine gelinen glifin bilgisi |
| Paneller | Yazı Tipleri · Karakter · Karakter Stilleri · Katmanlar · Efektler · Karakter Seti · Dışa Aktar · Geçmiş. Hepsi açılıp kapanıyor ve durumları hatırlanıyor |

Kontroller:
- **Sayı alanları:** Etiketi yana sürükleyerek değer değiştirilebilir (Shift ×10). Yazılan değer aralık içindeyse hemen uygulanır, odak çıkınca aralığa sıkıştırılır.
- **Opaklık:** Kaydırıcı ve yüzde kutusu.
- **Katmanlar paneli:** Göz ikonu, küçük önizleme, ad (çift tıkla yeniden adlandır), opaklık ve karışım rozetleri, sürükleyerek sıralama, yeni katman / çoğalt / sil. Seçili katmanın özellikleri (opaklık, karışım, renklendirme, dolgu, kontur, ofset, gölge) satırın hemen altında açılıyor; seçili satıra tekrar tıklamak onları katlıyor.
- **Katman adları:** Verilmemişse referanstaki sezgiyle bulunuyor: en üstteki Yüz, dolgusuz konturlu katman Kenar, uzaklığı 0 gölgeli katman Işıma, ofsetli katman İkiz, kalanlar Katman N.
- **Gradyan editörü:** Çubuğa tıklayınca durak eklenir, duraklar sürüklenebilir. Seçili durağın rengi ve opaklığı ayarlanır, en az 2 durak kalır. Açı kısayolları 90 / 0 / 45 / −45.

---

## 4. Teknik mimari

### 4.1 Yığın

| Katman | Seçim | Not |
| --- | --- | --- |
| UI | React 19.3 + lucide-react | Spine Studio ile aynı |
| Vektör çizim | Canvas 2D (`Path2D`) | Dolgu + kontur, nonzero kuralıyla kesin |
| Efektler + önizleme | pixi.js 8.23 + pixi-filters 6.1 | `BevelFilter`, `GlowFilter`, `DropShadowFilter`; önizleme `BitmapFont` + `BitmapText` |
| Font ayrıştırma | fontkit 2.0.4 | TTF/OTF(CFF)/WOFF/WOFF2/TTC, GPOS kerning, glif path'leri |
| Paketleme | maxrects-packer 2.7.4 | |
| ZIP | fflate 0.8.3 | |
| Şema | zod 4 | `.bfcraft` ve ayar doğrulama |
| Build | esbuild 0.28, `target: safari17`, IIFE | Paketlenen her bağımlılığın lisansı `licenses/` altına kopyalanır |

Paket boyutu yaklaşık 1,75 MB (Pixi + filtreler ~0,65 MB, fontkit'in Unicode verisi ~1 MB).

### 4.2 Glif çizimi ve efektler

```
fontkit path ─▶ katmanlar (Canvas 2D, supersampled, alttan üste) ─▶ küçült ─▶ mürekkebe kırp ─▶ efekt payı
             ─▶ maxrects (padding + extrude) ─▶ sayfa ─▶ Pixi filtreleri (sayfa başına tek geçiş) ─▶ extrude ─▶ PNG
```

**Katman çizimi** (`rasterize.ts`, kurallar `fontbake/render.mjs`'ten):

- **Sıra:** Katmanlar dizideki sırayla, alttan üste çiziliyor. Yalnız görünür (`visible`) katmanlar çiziliyor.
- **Kontur hizası:** Her durumda `lineJoin` ve `lineCap` yuvarlak.
  - `center`: genişlik `w`, kontur dolgunun altında; dışarıda `w/2` görünür.
  - `outside`: genişlik `2w`, kontur dolgunun altında; dışarıda tam `w` görünür.
  - `inside`: önce dolgu çizilir, sonra glife kırpılmış `2w` kontur üstüne çizilir; içeride tam `w` görünür.
- **Gradyan:** Kutunun merkezinden geçiyor. Açı 90 yukarıdan aşağı, 0 soldan sağa. İki kutu seçeneği var:
  - `line`: x ekseninde font boyutu, y ekseninde ascender ile descender arası. Her glifte aynı bant çıkar.
  - `glyph`: glifin kendi kutusu.
- **Ölçek ve ofset:** `scaleX` / `scaleY` her şeyi esnetiyor: kontur, ofset ve gölge dahil. `letterSpacing` advance'a ölçekten sonra ekleniyor.
- **Katman ayarları:**
  - Gölge: açı derece cinsinden (90 aşağı), canvas `shadowBlur` = `blur`.
  - Opaklık ve karışım: katman birleştirilirken `globalAlpha` ve `globalCompositeOperation` ile uygulanıyor; `add` için `lighter` kullanılıyor.
  - Renklendirme (tint): katmanın renkleri tint rengiyle çarpılıyor, alfa korunuyor.
- **Kenar payı:** Katman başına kontur payı + ofset + gölge (`distance + 1.5 × blur`), en büyük katmanın payı + 2 px.
- **Küçültme ve kırpma:** Supersampled görüntü küçültülüp alfası > 1 olan mürekkebe kırpılıyor. Ardından etrafına efektlerin ulaşabileceği kadar saydam pay ekleniyor.
- **Bake ölçeği:** Boyutu, izlemeyi, ofsetleri, konturları, gölgeleri ve efektleri çarpıyor (`scaleRecipe` / `scaleEffects`).

**fontbake'ten bilinçli farklar:**
- **Katman ayarları bake'e giriyor.** Referansta `opacity`, `blend` ve `tint` yalnız canlı önizlemede uygulanıyor, bake'te yok sayılıyordu. Burada çizilen her şey bake'e de giriyor.
- **Photoshop efektleri:** Referanstaki katman başına PS efektleri (iç gölge, kaplama, bevel) yerine bütün glife uygulanan Pixi filtreleri var: Eğim ve Kabartma, Dış Işıma, Gölge Düşür. Bunlar katmanlardan sonra, sayfa başına tek geçişte çalışıyor.
- **Pakleme:** Raf (shelf) paketleyici yerine maxrects kullanılıyor. Çok sayfa ve 4096'ya kadar sayfa boyutu destekleniyor.

**Karakter stilleri** (`settings.overrides`, en fazla 32):
- **Kapsam:** Her stilin karakterleri karakter setine eklenir. Bir karakter birden çok stildeyse sonuncusu geçerlidir.
- **Yazı tipi:** Stilin yazı tipi (font anahtarı) yüklü değilse ana yazı tipi kullanılır. Glif, ana yazı tipinin taban çizgisine (`base`) göre yerleşir, böylece farklı yazı tiplerinden gelen karakterler aynı satırda durur.
- **Katmanlar ve ayarlar:** `layers` null ise ana katmanlar kullanılır. `scale` font boyutunu çarpar. `offset` ve `advance`, bake ölçeğiyle birlikte xoffset/yoffset/xadvance'a eklenir.
- **Kerning:** Yalnız ana yazı tipinin çizdiği karakter çiftleri için yazılır.
- **Hedefleme:** Bir stil seçiliyken Yazı Tipleri panelindeki seçim o stile, Katmanlar paneli de (stilin kendi katmanları varsa) o stile gider. Stilin ayarları satırının hemen altında açılır.

**Vektör kısım neden Canvas 2D'de:** Pixi 8.23'ün `Graphics` dolgusu delikleri sezgisel buluyor. Canvas 2D `Path2D` ise nonzero kuralını kesin uyguluyor.

**Efektler (Pixi):**
- Her glif, efektin ulaşabileceği kadar pay ayırıyor (`effectMargins`). Bu yüzden bir glifin efekti komşusuna taşmıyor.
- Efekt kapalıysa Pixi geçişi hiç çalışmıyor.
- Extrude en son, efektli sayfada uygulanıyor.

### 4.3 Ara model ve dışa aktarıcılar

```ts
interface BitmapFontData {
  info: { face: string; size: number; bold: boolean; italic: boolean; padding: [number, number, number, number]; spacing: [number, number] };
  common: { lineHeight: number; base: number; scaleW: number; scaleH: number };
  pages: { id: number; file: string }[];
  chars: { id: number; x: number; y: number; width: number; height: number; xoffset: number; yoffset: number; xadvance: number; page: number }[];
  kernings: { first: number; second: number; amount: number }[];
}

interface Exporter {
  id: string;
  extension: string;
  write(data: BitmapFontData): string;
}
```

İki dışa aktarıcı var: `bmfontXml` (varsayılan) ve `bmfontText`.

**Önizleme (Pixi sahnesi, `PixiStage.tsx`):** Dışa aktarılacak dosya seçili biçimde yazılıyor, sonra Pixi'nin kendi parser'ı ile okunuyor (`bitmapFontXMLStringParser` ya da `bitmapFontTextParser`). Ardından sayfa canvas'larından `BitmapFont` kuruluyor ve `BitmapText` ile çiziliyor. Yani önizleme hem dosyanın kendisini hem de gerçek bir BMFont tüketicisini gösteriyor. Sahne isteğe bağlı render ediyor (ticker yok). Tekerlek imleç etrafında zoom yapıyor, sürükleme kaydırıyor, atlas üzerine gelince glif kutusu ve bilgisi çıkıyor. 'Sığdır' ve '%100' düğmeleri var.

### 4.4 Modüller

```
src/
  main.tsx, App.tsx       kabuk: menü, seçenek çubuğu, araçlar, belge, durum, panel yuvası, kısayollar, drop
  history.ts              geri al / yinele: etiketli adımlar, aynı türden ardışık düzenlemeler 600 ms içinde birleşir, en fazla 100 adım
  i18n.ts, locales/       en + tr (karışım modları, hizalar dahil)
  styles.css              tema token'ları (koyu / açık / sistem)
  ui/fields.tsx           Panel, sürüklenebilir etiketli NumberField, PercentField, ColorField, StyleRow…
  panels/
    FontsPanel.tsx        eklenen ve kurulu fontlar, kendi yüzleriyle
    LayersPanel.tsx       katman yığını; seçili katmanın özellikleri satırın altında
    CharStylesPanel.tsx   karakter stilleri; seçili stilin ayarları satırın altında
    PaintEditor.tsx       yok / renk+alfa / gradyan editörü
    StylePanels.tsx       Karakter, Efektler, Karakter Seti, Dışa Aktar, Geçmiş
  document.ts             .bfcraft aç/kaydet, ZIP
  fonts/
    load.ts               bayt → fontkit (TTC yüzü index ya da PostScript adıyla), liste önizleme yüzleri
    system.ts             kurulu fontlar: StudioCraft köprüsü ya da Local Font Access
    embedding.ts          OS/2 fsType → lisans uyarısı
  bitmap/
    settings.ts           zod şemaları: tarif, katman, boya, karakter seti, bake, efektler; scaleRecipe
    charset.ts            hazır setler, aralıklar, Intl ile dil rakamları ve para birimi sembolleri, para birimi raporu
    rasterize.ts          katmanlı glif çizimi
    effects.ts            Pixi filtre geçişi + kenar payları
    kerning.ts            çift başına önbellekli kerning
    generate.ts           çizim → maxrects → sayfalar → efektler → extrude → BitmapFontData
    exporters/            bmfontXml.ts, bmfontText.ts
    PixiStage.tsx         sahne: BitmapText, atlas, Taşı / El / Yakınlaştır araçları, hover
    useGenerated.ts       async üretim hook'u (150 ms debounce)
```

### 4.5 Performans

- Üretim async (Pixi geçişi yüzünden), 150 ms debounce ile.
- 📊 Ölçümler (Arial Black 64 px, ASCII + rakamlar + 32 dilin ayırıcıları, 2 katman):
  - Yeniden üretim 130–250 ms (Chromium ve WKWebView).
  - Bütün para birimlerinin ilk çözümlemesi (yaklaşık 300 para birimi × 32 dil) daha uzun sürüyor. Sonuç önbelleğe alındığı için sonraki düzenlemelerde tekrarlanmıyor.
- Kerning çift başına önbellekte, sınır 320 karakter. 319 karakterde ilk kerning hesabı ana thread'i ~1,2 sn durdurdu.
- Sonra: üretimi parçalara bölmek ya da worker + `OffscreenCanvas`.

---

## 5. Dosyalar

### 5.1 `.bfcraft` belgesi

```jsonc
{
  "formatVersion": 2,
  "files": [{ "name": "arialblack.ttf", "sha256": "…", "data": "<base64>" }, { "name": "stix.ttf", "sha256": "…", "data": "<base64>" }],
  "fonts": [{ "key": "main", "file": 0, "face": 0 }, { "key": "added:…", "file": 1, "face": 0 }],
  "settings": {
    "name": "title-font",
    "overrides": [{ "id": "…", "chars": "₺€0123456789", "font": "added:…", "layers": null, "scale": 1.2, "offset": { "x": 0, "y": 0 }, "advance": 0 }],
    "recipe": {
      "font": { "size": 64, "scaleX": 1, "scaleY": 1, "letterSpacing": 0, "lineSpacing": 1 },
      "layers": [
        { "visible": true, "fill": null, "stroke": { "width": 10, "paint": "#000000", "align": "outside" },
          "offset": { "x": 0, "y": 0 }, "shadow": null, "opacity": 1, "blend": "normal", "tint": null },
        { "name": "Yüz", "visible": true, "fill": { "angle": 90, "stops": [[0, "#ffffff"], [1, "#808080"]] }, "stroke": null,
          "offset": { "x": 0, "y": 0 }, "shadow": { "color": "#000000", "alpha": 0.8, "angle": 90, "distance": 6, "blur": 4 },
          "opacity": 1, "blend": "normal", "tint": null }
      ],
      "gradientBox": "line"
    },
    "charset": { "presets": ["ascii"], "ranges": "", "chars": "", "digits": true, "separators": true, "isoLetters": false,
                 "currencies": "all", "currencyList": "EUR, USD", "locales": "bg, cs, …, zh" },
    "bake": { "scale": 1, "supersample": 2, "padding": 2, "extrude": 1, "kerning": true, "maxSize": 2048, "pot": true, "multiPage": false, "format": "xml" },
    "effects": { "bevel": { "enabled": false, … }, "glow": { "enabled": false, … }, "shadow": { "enabled": false, … } }
  },
  "previewText": "Hello World 0123456789"
}
```

Her font dosyası bir kez gömülür. Ana yazı tipinin anahtarı `main`, stillerin kullandıkları kendi anahtarlarıyla kaydedilir; belge açılınca bu anahtarlar yeni yüklenen fontlara yeniden eşlenir. Renkler `#rrggbb` ya da `#rrggbbaa` biçiminde. Sınırlar referansla aynı: en fazla 24 katman, gradyan başına en fazla 16 durak, boyut en fazla 1000.

### 5.2 Dışa aktarma (ZIP)

```
title-font.zip
├── title-font.xml     BMFont XML (varsayılan; her glif satırında karakter yorum olarak) ya da .fnt metin
└── title-font.png     (çok sayfada title-font_0.png, _1.png…)
```

- **`info` ve `common`:** `size` bake edilmiş boyut, `spacing` padding değeri. `redChnl`/`greenChnl`/`blueChnl` 4, `alphaChnl` 0 (fontbake ile aynı).
- **Metrikler:**
  - `base = round(ascent × ölçek × scaleY)`
  - `lineHeight = round((ascent − descent + lineGap) × ölçek × scaleY × satır aralığı)`
- **Kerning:** `|amount| ≥ 0.5` olan çiftler yazılıyor, değerler yuvarlanıyor.

## 6. Uyumluluk testi

Çıktının gerçekten standart olduğunu kanıtlamak için ayrı bir `compat/` klasöründe aynı ZIP'i birkaç bağımsız BMFont yükleyicisiyle açıp BitmapFontCraft önizlemesiyle karşılaştıracağız. Örnek tüketiciler: PixiJS, Phaser, Godot, libGDX. Bu yalnız bir test listesi, uygulamada bu motorlara bağımlılık yok. Hangi tüketicinin hangi biçimi okuduğu testte doğrulanacak.

---

## 7. Sürüm planı

| Sürüm | Kapsam | Durum |
| --- | --- | --- |
| **0.1** | Tek font, düz/gradyan dolgu, kontur, Pixi efektleri, maxrects, BMFont metin, Pixi önizleme, `.bfcraft` | yapıldı |
| **0.2** | Photoshop düzeni, çok katmanlı tarif, karakter setinde `Intl`, para birimi raporu, bake ölçeği ve extrude, XML, geri al / yinele, araçlar, kurulu fontlar köprüsü, launcher kaydı | kodda |
| **0.3** | Aperion Fonts'tan kalanlar (§8 kararlarına göre), çıktı profilleri, worker'da üretim, MSDF | |

---

## 8. Açık kararlar

Aperion Fonts'ta olup henüz gelmeyenler (envanter: `studio-next` Fonts paneli + `fontbake`):

| # | Özellik | Önerim |
| --- | --- | --- |
| 1 | **Birden çok stil bir projede** (referansta proje başına en fazla 64 stil) | Belge sekmeleri olarak: her stil bir sekme, `.bfcraft` stil listesi tutar |
| 2 | **`keep` / `keepGlyphs`:** var olan bir BMFont'un çizilmiş gliflerini koruyup yalnız eksikleri bake etmek, yerleşimi ortak gliflerden hizalamak | Genel bir özellik olarak ekle ("var olan bitmap fonttan glif koru") |
| 3 | **Tarif içe aktarma:** JSON tarif, textstyle-editor `.ts`, PSD (`ag-psd`) | JSON'u hemen ekle; PSD'yi ayrı bir iş olarak ele al |
| 4 | **Canlı / bake karşılaştırması** (Pixi `Text` katmanları ile) ve "node seçenekleri" (kutuya sığdırma, yay) | Bunlar oyun içi canlı metin için. Genel araçta gerekmiyor, alma |
| 5 | **`frame.json`**, oyundan içe aktarma, `lettering.ts` üretimi, AssetPack çıktı yolları | Aperion'a özel, genel araca alma |
| 6 | Karakter başına ölçek (`charScale`), grup gölgeleri | 2 ile ya da PSD içe aktarmayla birlikte |
| 7 | Projeye doğrudan yazma (Kaydet paneli olmadan) | Launcher'a ayrı bir köprü gerekiyor |

---

## 9. Riskler

| Risk | Önlem |
| --- | --- |
| WKWebView'da kısmen test edildi | Dosya teslimi, kurulu fontlar köprüsü, katmanlı üretim ve Pixi sahnesi WebKit'te çalışıyor. Efekt geçişi (ikinci WebGL bağlamı), indirmenin kaydetme paneline gitmesi ve `.bfcraft` kaydetme WebKit'te henüz denenmedi |
| Pixi filtre görünümü GPU'ya göre çok az değişebilir | Aynı belge farklı makinede piksel piksel aynı olmayabilir. Efektsiz çıktı deterministik |
| 32 MB teslim sınırı + base64 şişmesi | 24 MB üstünde uyarı. Ayrıca belge yalnız seçili fontu tutuyor |
| Köprü yokken `HEAD` sondası konsola bir 404 yazıyor | Zararsız. Köprü gelince kaybolur |
| BMFont tüketicileri arasında `yoffset`/`base`/padding yorum farkı | §6 uyumluluk testi, farklar çıktı profilleriyle çözülür |
| Font lisansı | Kısıtlı `fsType`'ta dışa aktarma panelinde uyarı |
