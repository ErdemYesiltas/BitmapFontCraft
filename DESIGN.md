# FontCraft — tasarım dokümanı

> Genel amaçlı bir **webfont görüntüleyici** ve **bitmap font üreticisi**. Herhangi bir motora, framework'e ya da şirket kütüphanesine bağlı değil. StudioCraft ekosisteminde Spine Studio ile aynı modelde çalışan, yerel kaynaklı (`source: "local"`) bir Craft editörü.
>
> Durum: 0.1 iskeleti kodda (önizleme, glifler, bitmap → BMFont metin + PNG ZIP, `.fontcraft`) · 2026-12-01 · id: `fontcraft`

---

## 1. Ne yapıyor, kimin için

| İş | Bugün nasıl | FontCraft ile |
| --- | --- | --- |
| Bir TTF/OTF/WOFF/WOFF2'yi incelemek: görünüm, metrikler, özellikler, lisans | Font Book, tarayıcı, online araçlar | StudioCraft sekmesinde, proje klasöründen tek tıkla, çevrimdışı |
| Bir fontun hangi dilleri/karakterleri kapsadığını görmek | Göz kararı | Kapsam raporu: dile göre eksik karakterler |
| Bitmap font üretmek (oyun, gömülü ekran, canvas/WebGL metni) | BMFont (yalnız Windows), Hiero, Glyph Designer, elle | Ayarla → canlı gör → standart biçimlerde dışa aktar |

**Tasarım ilkesi: tarafsız çıktı.** FontCraft hiçbir motor ya da render kütüphanesi içermiyor ve hiçbirine göre şekillenmiyor. Çıktı, yaygın kabul görmüş **BMFont ailesi** ve onun JSON eşdeğeri. Bu biçimler birçok motorda doğrudan ya da küçük bir yükleyiciyle okunuyor. Motorlara özel ayarlar uygulamaya gömülmüyor, kullanıcının kaydettiği **çıktı profilleri** olarak tutuluyor.

Kullanıcılar:
- Oyun geliştiricileri (hangi motor olursa olsun)
- Web geliştiricileri: webfont seçimi, `@font-face`, kapsam kontrolü
- Tasarımcılar: font karşılaştırma, glif inceleme

---

## 2. Ekosisteme nasıl oturuyor

StudioCraft'ta iki tür araç var: web paketi olarak gömülen Craft editörleri ve kendi penceresinde açılan Mac uygulamaları. FontCraft, **Spine Studio gibi**, launcher'ın içine gömülen yerel bir web paketi. Aynı build'den bağımsız bir `FontCraft.app` de çıkıyor.

```
FontCraft/ (bu repo)                     studiocraft-launcher/app
┌──────────────────────────┐   build.mjs   ┌────────────────────────────────────────┐
│ src/  (React 19, Canvas) │ ────────────▶ │ target/craft-apps/fontcraft-web-0.1.0/ │
│ build.mjs  (esbuild)     │               │   index.html, fontcraft.js, .css       │
│ Info.plist (sürüm)       │               └───────────────┬────────────────────────┘
└──────────────────────────┘                               │ package-macos.sh kopyalar
                                                           ▼
                         StudioCraft.app/Contents/Resources/CraftApps/fontcraft-web-0.1.0/
                                                           │
                    AssetServer (tiny_http, 127.0.0.1:48377, yalnız GET/HEAD)
                                                           │
                                 WKWebView sekmesi  ◀──────┘
                                 (çalışma alanına özel data store)
```

### 2.1 Launcher ile sözleşme (kodda okuduklarım)

| Konu | Launcher ne yapıyor | FontCraft'ın uyması gereken |
| --- | --- | --- |
| **Paket konumu** | `craft_apps::installed()` → `CraftApps/<id>-web-<version>/index.html` | Build çıktısı `fontcraft-web-<version>/` klasörüne, kökte `index.html` |
| **Sunucu** | `AssetServer`, yalnız GET/HEAD, COOP/COEP başlığı yok (`craft_apps.rs:92`) | `SharedArrayBuffer` yok → threaded wasm yok. Tek iş parçacıklı wasm ya da saf JS |
| **Port / origin** | Uygulamaya göre sabit port (`main.rs:88-96`), sonraki boş: **48377** | Port sabit olmalı, yoksa origin değişir ve IndexedDB boş gelir |
| **Dosya teslimi** | Proje dosyası base64 okunur, ilk `<canvas>`'a (yoksa `body`) sahte `drop` olayı atılır, `clientX/Y = -1` (`studio_web.m:325-360`) | Native `window.addEventListener('drop')` **şart**. React `onDrop` hazır bayrağını (`studioCraftDropReady`) kurmaz. Konuma göre yönlendirme yapılamaz |
| **Boyut sınırı** | Teslim edilen dosya ≤ **32 MB** | Büyük CJK fontlar takılabilir → net hata mesajı |
| **Kaynak yolu** | Sayfaya yalnız `File` (ad + bayt) gelir, yol gelmez | Belge, fontu yol ile değil, **gömülü bayt** ile tutar (bkz. §5) |
| **Kaydetme** | `<a download>` → `NSSavePanel` (proje klasöründe açılır), aynı anda tek sayfa; sayfa açıkken gelen ikinci indirme iptal | Çok dosyalı çıktı (tanım + sayfalar) v1'de **tek ZIP** |
| **Dosya seçme** | `<input type=file>` → `NSOpenPanel`, proje klasöründen başlar | Font, belge ve metin kaynağı seçimi buradan |
| **Kalıcılık** | Çalışma alanı başına data store; `STUDIOCRAFT_STATE_PATH` varsa kalıcı değil | IndexedDB sadece kolaylık (son açılanlar, profiller). Kalıcı her şey belgede |
| **Bağımsız pencere** | `editor_window::run` + `STUDIOCRAFT_PROJECT_ROOT` env | Aynı web paketi, ek kod yok |

Spine Studio bunları zaten çözmüş. `main.tsx:56-75`'te `window` üzerinde `drop` dinleyicisi var, `document.ts:91` ise blob + `<a download>` ile kaydediyor. FontCraft aynı kalıbı kullanacak.

### 2.2 Launcher'da değişecek yerler

FontCraft'ı eklemek bu repoda değil, `studiocraft-launcher`'da birkaç dokunuş istiyor. Bazıları bugün Spine Studio için sabit yazılmış, onları genelleştirmek iyi olur.

- [ ] `app/craft-apps.json`: `{"id":"fontcraft","title":"FontCraft","version":"0.1.0","source":"local"}`
- [ ] ⚠️ Sürüm iki yerde yaşıyor. `installed()` klasör adını launcher'ın `craft-apps.json`'undan kuruyor, `package-macos.sh` ise FontCraft'ın `Info.plist`'inden. İkisi eşit olmalı, yoksa sekme "web dosyaları bulunamadı" der
- [ ] `app/package-macos.sh`: `FONTCRAFT_PATH` ile `node "$FONTCRAFT_DIR/build.mjs" target/craft-apps/fontcraft-web-$VERSION` (Spine bloğunun kopyası)
- [ ] `src/main.rs:94`: `"fontcraft" => 48377`
- [ ] `src/main.rs:1000`: exe adı kontrolü sadece `spine-studio` için yazılmış. `source: "local"` olan her id'ye genelleştir (`fontcraft` binary adı → `editor_window::run("fontcraft", …)`)
- [ ] "Spine Studio" başlık eşleşmeleri: `src/main.rs:222`, `src/main.rs:272`, `src/project_view.rs:205`, `src/suite.rs:106`. Hepsini tek bir yerel id ↔ başlık tablosuna çevir. `project_view.rs:205` atlanırsa bağımsız `FontCraft.app` font dosyalarının açıcısı olarak görünmez
- [ ] `src/catalog_view.rs:66` civarı: kategori, açıklama, ikon (öneri: "Fotoğraf ve tasarım", "Webfont'ları incele, bitmap font üret.")
- [ ] `src/model.rs:50`: araç açıklaması
- [ ] `src/project_view.rs:168`: uzantı yönlendirmesi `"ttf" | "otf" | "woff" | "woff2" | "fontcraft" => "fontcraft"`. `fnt` ancak inceleme özelliği gelince eklenecek (§5.3)
- [ ] `src/craft_apps.rs:104`: MIME listesine `woff` (şu an yalnız `woff2` var). Örnek font paketlersek gerekir
- [ ] `studiocraft-superapp/app/craft-apps.json`: aynı katalog orada da var. Superapp da FontCraft'ı gösterecekse aynı kayıt oraya da eklenmeli

---

## 3. Ekranlar

Tek pencere, üç ana mod. Sol tarafta font listesi, sağda modun paneli.

```
┌─ FontCraft ─────────────────────────────────────────────────────────────┐
│ [Aç] [Kaydet]   Önizleme │ Glifler │ Bitmap Font            ☀/☾  TR/EN │
├───────────────┬──────────────────────────────────────────┬───────────────┤
│ Fontlar       │                                          │ Denetçi       │
│ ● Inter Var   │   (moda göre içerik)                     │ (moda göre    │
│ ○ Bebas Neue  │                                          │  ayarlar)     │
│ ○ Noto Sans JP│                                          │               │
│               │                                          │               │
│ + Font bırak  │                                          │               │
└───────────────┴──────────────────────────────────────────┴───────────────┘
```

### 3.1 Önizleme (webfont)

Fontu `FontFace` ile yükleyip tarayıcının kendi motoruyla çiziyoruz. Yani bir web sayfasında göreceğinin aynısı, shaping ve OpenType özellikleri dahil.

| Özellik | Detay |
| --- | --- |
| Şelale | 12 → 96 px arası seçilebilir boyutlar, satır başına bir boyut |
| Serbest metin | Hazır örnekler (pangramlar: TR "Pijamalı hasta yağız şoföre çabucak güvendi.", EN, DE…; rakamlar; noktalama) + kendi metnin |
| Karşılaştırma | 2–4 fontu aynı metinle alt alta göster |
| Metrik katmanı | Baseline, x-height, cap height, ascender/descender, line gap çizgileri |
| OpenType özellikleri | Fontun desteklediği özellikleri listeler (`kern`, `liga`, `tnum`, `lnum`, `smcp`, `ss01–ss20`…), aç/kapat (`font-feature-settings`) |
| Variable eksenler | Fontun eksenleri (`wght`, `wdth`, `slnt`, özel eksenler) için kaydırıcı, adlandırılmış örnekler (named instances) |
| Renk / zemin | Açık, koyu, özel renk |
| Font bilgisi | Aile, stil, sürüm, tasarımcı, lisans metni, **`fsType` gömme izni**, units per em, glif sayısı, tablolar |
| CSS kopyala | `@font-face` (+ `unicode-range`, `font-display`) ve `font-family` snippet'i |

### 3.2 Glifler

- Tüm glifleri ızgarada göster. Unicode bloklarına göre filtrele, ara (karakter, `U+0130`, glif adı).
- **Dil kapsamı raporu**: seçilen dillerde eksik karakterleri listeler. Dil listesi kullanıcı tanımlı, hazır setler Latin, Kiril, Yunan, Arap, İbrani, CJK ve Hint yazıları için.
- Glif seçimini bitmap font karakter setine ekleme.

### 3.3 Bitmap Font

Asıl üretim ekranı. Solda üretilen fontla çizilen önizleme metni, ortada atlas, sağda ayarlar.

```
 ayar değişti ──▶ (debounce 150 ms) ──▶ glifleri çiz ──▶ paketle ──▶ atlas sayfaları + font verisi
                                                                              │
                                              yaz (.fnt / .xml / .json) ◀─────┤
                                                       │                      │
                                  oku (aynı parser) ───┘──▶ Canvas önizleme ◀─┘
```

Önizleme, herhangi bir motoru taklit etmiyor. FontCraft'ın kendi küçük BMFont çizicisi, **dışa aktarılan dosyayı yeniden okuyup** atlastan çiziyor: `xoffset`, `yoffset`, `xadvance`, kerning, `lineHeight`, `base`. Böylece önizlemede gördüğün şey, dosyada gerçekten yazılı olan veri oluyor (round-trip).

| Grup | Ayarlar |
| --- | --- |
| **Karakter seti** | Hazır setler: ASCII, Rakamlar, Rakamlar + yaygın para/işaret karakterleri, Latin-1, Latin Extended-A, Türkçe, Kiril, Yunan. Serbest metin. Unicode aralığı (`U+0020-007E`). **Metin dosyalarından topla**: `.txt`/`.json` (ve sonra `.csv`, `.po`, `.xliff`) seç, kullanılan karakterler çıksın |
| **Boyut** | Font boyutu (px), line height, supersampling (1×/2×/4×) |
| **Dolgu** | Düz renk · dikey/yatay gradyan (çok duraklı) |
| **Kontur** | Kalınlık, renk, birleşim (`round`/`miter`/`bevel`) |
| **Gölge** | Ofset X/Y, bulanıklık, renk, opaklık |
| **Parlama** | Dış glow yarıçap + renk |
| **Rakam ayarı** | "Sabit genişlikli rakamlar": font `tnum` desteklemese de rakamları aynı `xadvance`'a zorla |
| **Kerning** | Fonttan al (GPOS/kern) · kapalı. Yalnız setteki çiftler yazılır |
| **Atlas** | Maks. sayfa boyutu (256–4096), 2'nin kuvveti, kare zorla, padding, spacing, çok sayfa izni, premultiplied alpha |
| **Kanal** | RGBA (efektli) · yalnız alfa / beyaz glif (renklendirme motorda yapılacaksa) |
| **Ölçek varyantları** | Aynı ayarlardan birden çok ölçek (ör. 1×, 0.5×, 2×). Dosya adı şablonu kullanıcı tanımlı: `{name}`, `{scale}`, `{page}` (varsayılan `{name}@{scale}x`) |
| **Çıktı biçimi** | BMFont metin `.fnt` · BMFont XML `.fnt/.xml` · JSON (BMFont alanlarının JSON karşılığı) · (sonra) BMFont binary |
| **Çıktı profili** | Yukarıdaki dışa aktarma ayarlarının adlandırılmış kaydı ("Benim WebGL ayarım", "Mobil düşük çözünürlük"…). Uygulamayla motor profili gelmiyor, kullanıcı oluşturuyor |

Atlas görünümü: glif kutularının üzerine gelince karakter, `U+…`, x/y/w/h, xoffset/yoffset/xadvance bilgisi çıkar. Dolu alan yüzdesi ve sayfa sayısı da üstte görünür.

---

## 4. Teknik mimari

### 4.1 Yığın

UI ve build tarafı Spine Studio ile hizalı, böylece launcher'ın build adımı aynen çalışır. Render tarafında hiçbir motor ya da grafik kütüphanesi yok, yalnız Canvas 2D var.

| Katman | Seçim | Neden |
| --- | --- | --- |
| UI | React 19.3 + lucide-react | Spine Studio ile aynı |
| Çizim | Canvas 2D (`Path2D`), harici kütüphane yok | Tarafsız, bağımlılıksız, WebKit'te yerleşik |
| Font ayrıştırma | **fontkit** (spike) | TTF/OTF/WOFF/WOFF2, variable font, GPOS kerning, glif path'leri, name/OS2 tabloları |
| Paketleme | **maxrects-packer** (spike) | Hızlı, padding/POT/çok sayfa destekli |
| ZIP | **fflate** | Küçük, senkron/asenkron, bağımlılıksız |
| Şema | zod 4 | Belge doğrulama (Spine Studio'daki `packed` şeması gibi) |
| Build | esbuild 0.28, `target: safari17`, IIFE | Spine Studio `build.mjs` kalıbı. Paketlenen her bağımlılığın lisansı `licenses/` altına kopyalanır |

fontkit 2.0.4 ve maxrects-packer 2.7.4, 0.1 iskeletinde TTF, TTC (7 yüz) ve WOFF2 ile Chromium tabanlı önizlemede çalıştı. WebKit (StudioCraft sekmesi) üzerinde henüz denenmedi. Paket boyutu yaklaşık 1,1 MB, bunun büyük kısmı fontkit'in Unicode verisi.

### 4.2 Glif çizimi: iki yol, iki iş

| | Webfont önizleme | Bitmap üretimi |
| --- | --- | --- |
| Nasıl | `FontFace` + CSS | fontkit glif path'i → `Path2D` → Canvas 2D |
| Neden | Tarayıcının gerçek çizimi, shaping dahil | Deterministik, sıkı bbox (paketleme için kritik), kontur ve gölge path üzerinde temiz uygulanır, unicode'u olmayan glifler de çizilebilir |

Bitmap tarafında `fillText` kullanmıyoruz, çünkü o zaman gerçek bounding box'ı pikselden ölçmek gerekir. Path'ten gelen bbox kesin. Supersampling ile hinting eksikliği tipik bitmap font boyutlarında fark edilmez.

### 4.3 Ara model ve dışa aktarıcılar

Üretim hattı tek bir tarafsız veri modeli üretiyor (`src/bitmap/model.ts`). Her çıktı biçimi, bu modeli yazan ve geri okuyan küçük bir dışa aktarıcı. Yeni biçim eklemek, hattın geri kalanına dokunmadan bir dosya eklemek demek. Sayfa görselleri modelde değil, üretim sonucunda (`Generated.pages`, canvas) duruyor.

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
  write(data: BitmapFontData): string;      // binary biçim gelince Uint8Array'e genişleyecek
  read(source: string): BitmapFontData;     // önizleme bunu kullanıyor (round-trip)
}
```

0.1'de yalnız `bmfontText` var. XML ve JSON 0.2'de, binary 0.3'te.

### 4.4 Modüller

0.1'deki durum (`*` = henüz yok, plan):

```
src/
  main.tsx                React kökü
  App.tsx                 kabuk, sekmeler, window drop/dragover dinleyicileri, aç/kaydet, tema, dil
  i18n.ts, locales/       en.json + tr.json
  styles.css              tema token'ları (açık/koyu)
  ui/fields.tsx           form alanları
  document.ts             .fontcraft aç/kaydet, ZIP dışa aktarma, download()
  fonts/
    load.ts               File → fontkit (TTC yüzleri dahil) + FontFace kaydı
    info.ts               name/OS2/fsType/metrikler
    coverage.ts *         dil setleri, eksik karakter raporu
  preview/
    PreviewView.tsx       şelale, metrik katmanı
    FontInfo.tsx          bilgi, lisans, metrikler, OT özellikleri, eksenler
  glyphs/GlyphGrid.tsx    ızgara, arama, glif ayrıntısı
  bitmap/
    settings.ts           zod şeması + varsayılanlar
    charset.ts            hazır setler, Unicode aralıkları
    rasterize.ts          path → canvas: dolgu, kontur, gölge, supersampling
    kerning.ts            set içi çiftler (çift başına önbellek)
    generate.ts           karakter seti → çizim → maxrects paketleme → sayfalar + BitmapFontData
    model.ts              BitmapFontData, Exporter
    exporters/bmfontText.ts   BMFont metin yaz/oku (xml, json *)
    render.ts             BitmapFontData + sayfalar → Canvas metin çizici
    BitmapView.tsx        üretim hook'u, metin önizleme, atlas görünümü
    BitmapInspector.tsx   ayar paneli, dışa aktarma
  profiles.ts *           çıktı profilleri
build.mjs                 esbuild + lisans kopyalama, --serve ile dev sunucu (5177)
Info.plist, package-macos.sh, README.md
```

### 4.5 Performans

- Üretim şimdilik ana thread'de ve tek parça, 150 ms debounce ile.
- 📊 Ölçüm (Chromium, Arial): 319 karakter (yaklaşık 100 bin kerning çifti) ilk üretimde ana thread'i ~1,2 sn durdurdu. Bu yüzden kerning sınırı 320 karakter. Kerning çift başına önbelleğe alınıyor, yani boyut, renk ya da karakter eklemek yalnız yeni çiftleri hesaplatıyor.
- Sonraki adım: üretimi parçalara bölmek ya da worker + `OffscreenCanvas` (WebKit'te **spike**).

---

## 5. Dosyalar

### 5.1 `.fontcraft` belgesi

Launcher sayfaya dosya yolu vermediği için belge fontun yolunu tutamaz. Fontun baytlarını içine gömer. Spine Studio'nun `.spinepack`'i de aynı mantıkla çalışıyor.

```jsonc
{
  "formatVersion": 1,
  "files": [{ "name": "Inter.var.woff2", "sha256": "…", "data": "<base64>" }],
  "fonts": [{ "file": 0, "face": 0 }],
  "selected": 0,
  "bitmap": {
    "name": "title-font",
    "charset": { "presets": ["ascii", "latin-ext-a"], "ranges": "U+20AC", "extra": "" },
    "size": 48, "lineSpacing": 1, "supersample": 2,
    "fill": { "color": "#ffffff" },
    "stroke": { "width": 3, "color": "#1A1F3A", "join": "round" },
    "shadow": { "enabled": true, "x": 0, "y": 3, "blur": 4, "color": "#000000", "alpha": 0.5 },
    "kerning": true,
    "atlas": { "maxSize": 1024, "pot": true, "padding": 1, "spacing": 1, "multiPage": false }
  },
  "preview": { "text": "The quick brown fox", "bitmapText": "Hello World 0123456789" }
}
```

- Ayarlarla font aynı belgede durduğu için yeniden üretim deterministik: aynı belge her zaman aynı atlası verir.
- Boyut: gömülü font base64 ile yaklaşık %33 büyür. 24 MB üstü fontta uyarı veriyoruz, çünkü launcher'ın 32 MB teslim sınırı var. Kalıcı çözüm alt kümeleme (§7).

### 5.2 Dışa aktarma (ZIP)

```
title-font.zip
├── title-font.fnt          (veya .xml / .json)
├── title-font.png          (çok sayfada title-font_0.png, _1.png…)
├── title-font@0.5x.fnt     (ölçek varyantı seçildiyse)
└── title-font@0.5x.png
```

- Tanım dosyasındaki `page file=` adları ZIP'teki PNG adlarıyla birebir eşleşir ve **görece**. ZIP herhangi bir klasöre açılabilir.
- Ölçek varyantlarında metrikler o ölçeğe göre yeniden hesaplanır (yalnız PNG küçültülmez, glifler o boyutta yeniden çizilir).

### 5.3 Açılabilen dosyalar

| Uzantı | Davranış |
| --- | --- |
| `.ttf .otf .woff .woff2` | Font listesine ekle, Önizleme moduna geç |
| `.fontcraft` | Belgeyi aç, Bitmap Font moduna geç |
| `.fnt .xml .json` + PNG | (0.3) Var olan bitmap fontu incele: atlası ve metni önizle. Launcher her açılışta tek dosya teslim ettiği için tanım ile PNG'leri birlikte **dosya seçiciden** seçmek gerekiyor. Bu yüzden `fnt` uzantısı launcher yönlendirmesine ancak bu özellik gelince eklenecek |
| `.txt .json` | Bitmap modunda "karakterleri topla" girdisi |

---

## 6. Uyumluluk testi

Uygulama hiçbir motora bağımlı değil, ama çıktının gerçekten "standart" olduğunu kanıtlamak gerekiyor. Bunun için ayrı bir test klasöründe (`compat/`, uygulama paketine girmiyor) aynı ZIP'i birkaç bağımsız tüketicinin yükleyicisiyle açıp ekran görüntüsünü FontCraft önizlemesiyle karşılaştırıyoruz.

| Örnek tüketici | Biçim |
| --- | --- |
| Web: PixiJS, Phaser, three.js tabanlı bir BMFont yükleyicisi | metin / XML / JSON |
| Masaüstü/mobil motorlar: Godot, libGDX, Cocos | metin |
| AngelCode BMFont referans tanımı | metin / XML / binary |

Liste bağlayıcı değil, örnek. Hangi tüketicinin hangi biçimi okuduğu her biri için testte doğrulanacak, burada varsayılmıyor.

---

## 7. Sürüm planı

| Sürüm | Kapsam | Bitti sayılır, eğer… |
| --- | --- | --- |
| **0.1 MVP** | Font aç (drop + dosya seç), Önizleme (şelale, serbest metin, metrikler, bilgi), Glif ızgarası, Bitmap: hazır setler + serbest metin + aralık, düz dolgu, kontur, gölge, maxrects, POT, tek sayfa, BMFont metin + PNG ZIP, round-trip Canvas önizleme, `.fontcraft` aç/kaydet, launcher kaydı ve uzantı yönlendirmesi | StudioCraft'ta proje klasöründen bir `.ttf` tıklanınca sekmede açılıyor. Üretilen ZIP en az **iki bağımsız** tüketicide (§6) FontCraft önizlemesiyle aynı görünüyor |
| **0.2** | Karşılaştırma, OT özellikleri, variable eksenler, dil kapsamı raporu, metin dosyalarından karakter toplama, gradyan + glow, XML + JSON biçimleri, çok sayfa, ölçek varyantları, sabit genişlikli rakamlar, çıktı profilleri, CSS snippet | Çok dilli bir metin kümesinden tek bitmap font çıkıyor ve hiçbir dilde eksik glif kalmıyor |
| **0.3** | Bitmap font inceleme, BMFont binary, MSDF/SDF, webfont dışa aktarma (alt küme + WOFF2), worker'da üretim | — |

---

## 8. Açık kararlar (varsayılan önerimle)

| # | Soru | Önerim |
| --- | --- | --- |
| 1 | **Görsel glifler**: elle çizilmiş PNG karakterlerden (`0.png … 9.png`, `A.png`…) bitmap font üretmek kapsama girsin mi? | Evet, **0.2'de** ayrı bir glif kaynağı olarak. Paketleyici ve dışa aktarıcılar aynı kalıyor, sadece rasterize adımı değişiyor |
| 2 | Motora özel biçimler (Unity TextMeshPro asset, Godot `.tres`, vb.) | Uygulamaya gömülmesin. Dışa aktarıcı arayüzü (§4.3) sayesinde ileride eklenti gibi eklenebilir |
| 3 | MSDF/SDF (ölçeklenebilir keskin metin) | 0.3. Tek iş parçacıklı msdfgen wasm gerekiyor (COOP/COEP yok). Önce spike |
| 4 | Projeye doğrudan yazma (Kaydet paneli olmadan) | Launcher'a bir `WKScriptMessageHandler` köprüsü eklemek gerekiyor, FontCraft tek başına yapamaz. MVP'de ZIP + Kaydet paneli yeterli. Köprü ayrı bir launcher işi |
| 5 | Online font kataloğu (Google Fonts vb.) | Hayır. Çevrimdışı ve gizlilik dostu kalsın, font kullanıcının dosyasından gelsin |
| 6 | Bağımsız `FontCraft.app` | Evet. `editor_window` zaten var, sadece §2.2'deki genelleştirme gerekiyor |

---

## 9. Riskler

| Risk | Etki | Önlem |
| --- | --- | --- |
| fontkit'in WOFF2 çözümü WebKit'te yavaş/şişkin | Açılış gecikmesi, paket boyutu | Spike. Gerekirse WOFF2'yi `FontFace` ile yükleyip çizim için `opentype.js` ve brotli kombinasyonu |
| 32 MB teslim sınırı + base64 şişmesi | Büyük CJK fontlar açılmaz veya belge kaydedilemez | Erken uyarı, 0.3'te alt küme gömme |
| Path tabanlı çizim ile tarayıcı çizimi arasında küçük farklar | Webfont önizlemesi ile bitmap birebir aynı görünmeyebilir | Bitmap modunun önizlemesi üretilen atlastan çiziliyor. Kullanıcı gerçek çıktıyı görüyor |
| BMFont biçimlerinin tüketiciler arasında küçük yorum farkları (`yoffset`, `base`, padding) | Bir motorda kayma | §6 uyumluluk testi. Farklar profillerle (padding, ofset) çözülür, uygulamaya motor özel kod girmez |
| Font lisansı (`fsType` kısıtlı) | Dağıtılamayan font ürüne girer | Bilgi panelinde ve dışa aktarmada uyarı |
| Launcher'daki Spine'a özel sabitler | FontCraft eklemek her yerde özel durum yaratır | §2.2'de genelleştirme, iki yerel uygulamayla birlikte test |
